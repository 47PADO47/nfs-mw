//! Recoverable paired saves. The atomic native-profile replacement is the commit point.
use std::{fs, io::Write, path::Path};

use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use super::ProfileDir;

const JOURNAL: &str = "paired-save.json";

#[derive(Serialize, Deserialize)]
struct Pending {
    version: u8,
    before_native: Option<String>,
    after_native: String,
    // Keep the original single-extension journal readable.
    #[serde(flatten)]
    first: Extension,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    second: Option<Extension>,
}

#[derive(Serialize, Deserialize)]
struct Extension {
    extension: String,
    before: Option<Vec<u8>>,
    after: Vec<u8>,
}

impl Extension {
    fn stage(folder: &Path, (name, bytes): (&str, &[u8])) -> Result<Self> {
        validate_name(name)?;
        Ok(Self { extension: name.into(), before: optional(&folder.join(name))?, after: bytes.to_vec() })
    }
}

impl Pending {
    fn apply(&self, folder: &Path, committed: bool) -> Result<()> {
        for entry in std::iter::once(&self.first).chain(&self.second) {
            let path = folder.join(&entry.extension);
            let wanted = match committed {
                true => Some(entry.after.as_slice()),
                false => entry.before.as_deref(),
            };
            // A failed replace can leave the old file intact and read-only. Rollback must still succeed.
            if optional(&path)?.as_deref() != wanted {
                restore(&path, wanted)?;
            }
        }
        Ok(())
    }
}

fn optional(path: &Path) -> Result<Option<Vec<u8>>> {
    match fs::read(path) {
        Ok(bytes) => Ok(Some(bytes)),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(error).with_context(|| format!("Cannot read {}", path.display())),
    }
}

fn fingerprint(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}

fn replace(path: &Path, bytes: &[u8]) -> Result<()> {
    fs::create_dir_all(path.parent().context("Missing save folder")?)?;
    let temporary = path.with_extension("paired.tmp");
    let mut file = fs::File::create(&temporary)?;
    file.write_all(bytes)?;
    file.sync_all()?;
    drop(file);
    fs::rename(&temporary, path).with_context(|| format!("Cannot replace {}", path.display()))
}

fn restore(path: &Path, bytes: Option<&[u8]>) -> Result<()> {
    if let Some(bytes) = bytes {
        ensure!(!path.metadata().is_ok_and(|m| m.permissions().readonly()), "{} is read-only", path.display());
        return replace(path, bytes);
    }
    match fs::remove_file(path) {
        Ok(()) => Ok(()),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(error) => Err(error).context("Cannot remove an uncommitted save extension"),
    }
}

fn validate_name(name: &str) -> Result<()> {
    ensure!(
        !name.is_empty() && name != JOURNAL && !name.contains(['/', '\\', ':']) && !matches!(name, "." | ".."),
        "Invalid paired save extension name"
    );
    Ok(())
}

pub(super) fn recover(profiles: &ProfileDir, alias: &str) -> Result<()> {
    let folder = profiles.mod_data_dir(alias)?;
    let file = folder.join(JOURNAL);
    let Some(bytes) = optional(&file)? else { return Ok(()) };
    let pending: Pending = serde_json::from_slice(&bytes).context("Invalid paired save journal")?;
    ensure!(matches!((pending.version, &pending.second), (1, None) | (2, Some(_))), "Unsupported paired save journal");
    validate_name(&pending.first.extension)?;
    if let Some(second) = &pending.second {
        validate_name(&second.extension)?;
    }
    let current = optional(&profiles.path(alias))?.as_deref().map(fingerprint);
    let committed = current.as_deref() == Some(pending.after_native.as_str());
    // An external replacement must not inherit an uncommitted extension either.
    if !committed && current != pending.before_native {
        log::warn!("Profile changed outside the pending paired save; restoring its prior extension");
    }
    pending.apply(&folder, committed)?;
    fs::remove_file(file)?;
    Ok(())
}

impl ProfileDir {
    pub(crate) fn recover_extensions(&self, alias: &str) -> Result<()> {
        recover(self, alias)
    }

    pub(crate) fn write_with_extension(&self, alias: &str, native: &[u8], name: &str, extension: &[u8]) -> Result<()> {
        self.write_career(alias, native, Some((name, extension)))
    }

    pub(super) fn write_career(&self, alias: &str, native: &[u8], extra: Option<(&str, &[u8])>) -> Result<()> {
        let folder = self.mod_data_dir(alias)?;
        crate::palmont::progress::save_with(&folder, |progress| self.write_bundle(alias, native, extra, progress))
    }

    /// Stage all extensions before committing cash. A garage purchase can also save a pending Palmont win.
    pub(crate) fn write_bundle(
        &self,
        alias: &str,
        native: &[u8],
        extra: Option<(&str, &[u8])>,
        progress: Option<(&str, &[u8])>,
    ) -> Result<()> {
        recover(self, alias)?;
        let Some(first) = extra.or(progress) else { return self.replace_profile(alias, native) };
        let folder = self.mod_data_dir(alias)?;
        let second = extra.and(progress).map(|entry| Extension::stage(&folder, entry)).transpose()?;
        let pending = Pending {
            version: if second.is_some() { 2 } else { 1 },
            before_native: optional(&self.path(alias))?.as_deref().map(fingerprint),
            after_native: fingerprint(native),
            first: Extension::stage(&folder, first)?,
            second,
        };
        let journal = folder.join(JOURNAL);
        replace(&journal, &serde_json::to_vec(&pending)?)?;
        let commit = pending.apply(&folder, true).and_then(|()| self.replace_profile(alias, native));
        if let Err(error) = commit {
            // Keep the journal when rollback fails. The next read/write must recover it first.
            pending.apply(&folder, false).context("Paired save rollback is pending recovery")?;
            fs::remove_file(&journal)?;
            return Err(error);
        }
        if let Err(error) = fs::remove_file(&journal) {
            // Both files committed. Reporting failure would make the caller roll back paid state.
            log::warn!("Paired save committed; journal cleanup will retry on the next read/write: {error}");
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests;
