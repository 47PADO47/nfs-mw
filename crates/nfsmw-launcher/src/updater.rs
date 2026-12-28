//! Only the official project can provide executable updates. Never use a mod source,
//! a configured fork, an asset URL from a feed, or a token for these requests.
pub mod package;
#[cfg(test)]
mod tests;
pub mod transaction;

use crate::{
    job::Progress,
    sources::net::{Fetch, Github},
    updates::{REPOSITORY, get},
};
use anyhow::{Context, Result, ensure};
use package::{LIMIT, version};
use serde_json::Value;
use std::{
    fs,
    io::{Read, Seek},
    path::Path,
};
use transaction::Prepared;

const ZIP: &str = "nfsmw-windows-x64.zip";

#[derive(Clone, Debug)]
pub struct Release {
    pub version: String,
    pub size: u64,
    sha256: String,
}

pub fn latest(current: &str, agent: &ureq::Agent) -> Result<Option<Release>> {
    let url = format!("https://api.github.com/repos/{REPOSITORY}/releases/latest");
    let Some(value) = get(agent, &url)? else { return Ok(None) };
    offer(current, &value)
}

fn offer(current: &str, release: &Value) -> Result<Option<Release>> {
    if release["draft"] != false || release["prerelease"] != false {
        return Ok(None);
    }
    let Some(tag) = release["tag_name"].as_str().and_then(|v| v.strip_prefix('v')) else { return Ok(None) };
    let Ok(incoming) = version(tag) else { return Ok(None) };
    if incoming <= version(current)? {
        return Ok(None);
    }
    let assets = release["assets"].as_array().context("Incomplete release information.")?;
    let Some(asset) = assets.iter().find(|a| a["name"] == ZIP && a["state"] == "uploaded") else { return Ok(None) };
    let size = asset["size"].as_u64().context("Missing download size.")?;
    ensure!((1..=LIMIT).contains(&size), "Unexpected download size.");
    let sha256 = asset["digest"]
        .as_str()
        .and_then(|v| v.strip_prefix("sha256:"))
        .filter(|s| package::hex(s, 64))
        .context("This download has no valid checksum.")?;
    Ok(Some(Release { version: tag.to_owned(), size, sha256: sha256.into() }))
}

impl Release {
    pub fn download(self, root: &Path, progress: &Progress) -> Result<Prepared> {
        let url = format!("https://github.com/{REPOSITORY}/releases/download/v{}/{ZIP}", self.version);
        let stage = transaction::stage(root)?;
        progress.set_total(self.size);
        let input = Github::new().open(&url, true)?;
        self.receive(root, input, stage, progress)
    }

    fn receive(
        &self,
        root: &Path,
        input: impl Read,
        stage: tempfile::TempDir,
        progress: &Progress,
    ) -> Result<Prepared> {
        let mut file = tempfile::NamedTempFile::new_in(stage.path())?;
        package::copy(input, file.as_file_mut(), self.size, progress)?;
        progress.set_total(0);
        ensure!(package::hash(file.path())? == self.sha256, "The download failed verification.");
        let new = stage.path().join("new");
        fs::create_dir(&new)?;
        file.rewind()?;
        package::unpack(file.reopen()?, &new, &self.version, progress)?;
        drop(file);
        ensure!(!progress.stopped(), "Update cancelled.");
        transaction::prepare(root, stage)
    }
}
