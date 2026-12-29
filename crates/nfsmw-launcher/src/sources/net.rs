//! Public GitHub reads only. URLs are built from validated components. Never follow a redirect automatically.

use super::Repo;
use crate::i18n::t;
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
            .with_context(|| t!("source-no-releases"))?;
        ensure!(super::relative(path), "Invalid file name in the local list");
        Ok(Box::new(File::open(self.0.join(path)).with_context(|| format!("Missing in the local list: {path}"))?))
    }
}

fn status(code: u16) -> Result<()> {
    match code {
        200 => Ok(()),
        403 | 429 => bail!(t!("source-rate-limit")),
        404 => bail!(t!("source-private")),
        300..=399 => bail!(t!("source-redirect")),
        n => bail!(t!("source-http", status = n)),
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
            request.call().map_err(|_| anyhow::anyhow!(t!("source-offline")))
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

/// The newest commit. GitHub's API answers an address sixty times an hour without an account; what git itself asks has no
/// such limit, so that is the second way.
pub(super) fn head(repo: &Repo, source: &dyn Fetch, progress: &Progress) -> Result<String> {
    api_head(repo, source, progress).or_else(|error| {
        check(progress)?;
        git_head(repo, source).map_err(|_| error)
    })
}

fn git_head(repo: &Repo, source: &dyn Fetch) -> Result<String> {
    let url = format!("https://github.com/{}/info/refs?service=git-upload-pack", repo.slug);
    let mut start = Vec::new();
    source.open(&url, false)?.take(512).read_to_end(&mut start)?;
    advertised(&start).context("No commit found")
}

/// The first reference of git's list (`gitprotocol-http`): four digits of length, the commit, and the name `HEAD`.
fn advertised(list: &[u8]) -> Option<String> {
    let first = list.strip_prefix(b"001e# service=git-upload-pack\n0000")?.get(4..)?;
    let sha = std::str::from_utf8(first.get(..40)?).ok()?;
    (first.get(40..46)? == b" HEAD\0" && sha.bytes().all(|b| b.is_ascii_hexdigit())).then(|| sha.to_owned())
}

fn api_head(repo: &Repo, source: &dyn Fetch, progress: &Progress) -> Result<String> {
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

    const SHA: &str = "d6839e3e6c5d7d7febde3d6bf38cd7401486c478";

    /// The API is out of requests; git's own list is what the field holds, or not there.
    struct Limited(Option<String>);

    impl Fetch for Limited {
        fn open(&self, url: &str, _release: bool) -> Result<Box<dyn Read>> {
            match &self.0 {
                Some(list) if url == "https://github.com/a/b/info/refs?service=git-upload-pack" => {
                    Ok(Box::new(Cursor::new(list.clone())))
                }
                _ => bail!("rate limit"),
            }
        }
    }

    #[test]
    fn a_spent_api_limit_leaves_gits_own_list() {
        let repo = Repo::parse("https://github.com/a/b").unwrap();
        let ask = |list: Option<String>| head(&repo, &Limited(list), &Progress::default());
        let list = |first: &str| format!("001e# service=git-upload-pack\n00000159{first}multi_ack\n");
        assert_eq!(ask(Some(list(&format!("{SHA} HEAD\0")))).unwrap(), SHA);
        let bad = [list(&format!("{} capabilities^{{}}\0", "0".repeat(40))), list("d6839 HEAD\0"), "<html>".into()];
        for list in bad.into_iter().map(Some).chain([None]) {
            assert_eq!(ask(list).unwrap_err().to_string(), "rate limit", "the first error is the one to tell");
        }
    }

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
