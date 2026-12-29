//! Public GitHub reads only. URLs are built from validated components. Never follow a redirect automatically.

use super::Repo;
use crate::job::Progress;
use anyhow::{Context, Result, bail, ensure};
use std::{
    fs::File,
    io::{Cursor, Read},
    path::PathBuf,
    time::Duration,
};
use ureq::{
    Agent,
    tls::{TlsConfig, TlsProvider},
};

pub(crate) trait Fetch {
    fn open(&self, url: &str, release: bool) -> Result<Box<dyn Read>>;
}

pub(crate) struct Github(Agent);

impl Github {
    #[cfg(test)]
    pub(crate) fn test_client() -> Self {
        Self(Agent::new_with_config(
            Agent::config_builder()
                .max_redirects(0)
                .http_status_as_error(false)
                .timeout_global(Some(Duration::from_secs(5)))
                .build(),
        ))
    }
    pub fn new() -> Self {
        Self::within(Duration::from_secs(180))
    }
    /// `total` bounds one whole request. A connection that stops sending still fails after ten seconds.
    pub fn within(total: Duration) -> Self {
        let config = Agent::config_builder()
            .tls_config(TlsConfig::builder().provider(TlsProvider::NativeTls).build())
            .https_only(true)
            .max_redirects(0)
            .http_status_as_error(false)
            .timeout_connect(Some(Duration::from_secs(10)))
            .timeout_recv_response(Some(Duration::from_secs(15)))
            .timeout_per_read(Some(Duration::from_secs(10)))
            .timeout_global(Some(total))
            .user_agent("nfsmw-launcher")
            .build();
        Self(Agent::new_with_config(config))
    }
}

/// Try out a list before publishing it: with this variable set, every repository is read from that local folder.
const LOCAL: &str = "NFSMW_MOD_SOURCE_FOLDER";

pub(super) fn local() -> Option<PathBuf> {
    std::env::var_os(LOCAL).filter(|dir| !dir.is_empty()).map(PathBuf::from)
}

pub(super) fn source() -> Box<dyn Fetch> {
    match local() {
        Some(dir) => Box::new(Folder(dir)),
        None => Box::new(Github::new()),
    }
}

/// A folder with the files of a repository. Releases are not supported, only packages named by a path.
pub(super) struct Folder(pub PathBuf);

impl Fetch for Folder {
    fn open(&self, url: &str, _release: bool) -> Result<Box<dyn Read>> {
        if url.starts_with("https://api.github.com/") {
            return Ok(Box::new(Cursor::new(format!(r#"[{{"sha":"{}"}}]"#, "0".repeat(40)))));
        }
        let path = url
            .strip_prefix("https://raw.githubusercontent.com/")
            .and_then(|rest| rest.splitn(4, '/').nth(3))
            .context("The local list has no releases")?;
        ensure!(super::relative(path), "Invalid file name in the local list");
        Ok(Box::new(File::open(self.0.join(path)).with_context(|| format!("Missing in the local list: {path}"))?))
    }
}

fn status(code: u16) -> Result<()> {
    match code {
        200 => Ok(()),
        403 | 429 => bail!("GitHub rate limit or access restriction. Try again later."),
        404 => bail!("This source or file is private or unavailable."),
        300..=399 => bail!("Unexpected redirect. Use the repository's current address."),
        n => bail!("GitHub returned HTTP {n}."),
    }
}

fn asset(url: &str) -> bool {
    url.starts_with("https://release-assets.githubusercontent.com/")
        && !url.contains(['\\', '#'])
        && !url.contains(char::is_control)
        && !url.contains(char::is_whitespace)
}

impl Github {
    /// A vendor archive may supply a single compressed entry. A server that does
    /// not support precise ranges must use the fully verified archive instead.
    pub(crate) fn range(&self, url: &str, offset: u64, length: u64, total: u64) -> Result<Option<Box<dyn Read>>> {
        self.get(url, true, Some((offset, offset + length - 1, total)))
    }

    fn get(&self, url: &str, release: bool, range: Option<(u64, u64, u64)>) -> Result<Option<Box<dyn Read>>> {
        let request = |url: &str| {
            let mut request = self.0.get(url);
            if let Some((start, end, _)) = range {
                request = request.header("Range", format!("bytes={start}-{end}")).header("Accept-Encoding", "identity");
            }
            request.call().map_err(|_| anyhow::anyhow!("Cannot reach GitHub. Check your connection and try again."))
        };
        let mut response = request(url)?;
        if release && matches!(response.status().as_u16(), 301 | 302 | 303 | 307 | 308) {
            let path =
                response.headers().get("location").and_then(|v| v.to_str().ok()).context("Missing release address")?;
            ensure!(asset(path), "The release points outside GitHub's asset host");
            response = request(path)?;
        }
        let code = response.status().as_u16();
        match range {
            Some((start, end, total)) => {
                if matches!(code, 200 | 416) {
                    return Ok(None);
                }
                ensure!(code == 206, "Range not available");
                let value = response.headers().get("content-range").and_then(|v| v.to_str().ok());
                ensure!(value == Some(format!("bytes {start}-{end}/{total}").as_str()), "Wrong download range");
            }
            None => status(code)?,
        }
        Ok(Some(Box::new(response.into_body().into_reader())))
    }
}

impl Fetch for Github {
    fn open(&self, url: &str, release: bool) -> Result<Box<dyn Read>> {
        self.get(url, release, None)?.context("No response")
    }
}

pub(super) fn check(progress: &Progress) -> Result<()> {
    ensure!(!progress.stopped(), "Cancelled");
    Ok(())
}

pub(super) fn bytes(source: &dyn Fetch, url: &str, max: u64, progress: &Progress) -> Result<Vec<u8>> {
    check(progress)?;
    let mut body = source.open(url, false)?.take(max + 1);
    let mut data = Vec::new();
    let mut chunk = [0; 16384];
    loop {
        check(progress)?;
        let n = body.read(&mut chunk)?;
        if n == 0 {
            break;
        }
        data.extend_from_slice(&chunk[..n]);
    }
    ensure!(data.len() as u64 <= max, "File exceeds the size limit");
    Ok(data)
}

pub(super) fn head(repo: &Repo, source: &dyn Fetch, progress: &Progress) -> Result<String> {
    let url = format!("https://api.github.com/repos/{}/commits?per_page=1", repo.slug);
    let data = bytes(source, &url, 1024 * 1024, progress)?;
    let json: serde_json::Value = serde_json::from_slice(&data)?;
    let sha = json[0]["sha"].as_str().context("No commit found")?;
    ensure!(sha.len() == 40 && sha.bytes().all(|b| b.is_ascii_hexdigit()), "Invalid commit");
    Ok(sha.to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_a_single_github_asset_hop_is_permitted() {
        assert!(asset("https://release-assets.githubusercontent.com/github-production-release-asset/a?x=1"));
        for url in [
            "http://release-assets.githubusercontent.com/x",
            "https://github.com/x",
            "https://release-assets.githubusercontent.com@elsewhere.org/file",
            "https://release-assets.githubusercontent.com.evil.example/file",
        ] {
            assert!(!asset(url));
        }
        for code in [301, 302, 307, 308] {
            assert!(status(code).is_err());
        }
        assert!(status(404).unwrap_err().to_string().contains("private"));
        for code in [403, 429] {
            assert!(status(code).unwrap_err().to_string().contains("rate limit"));
        }
    }
}
