//! Offline names for missing requirements. A hint can never authorize an installation.
//! Always fetch a fresh, reviewed listing when the player asks to install a missing mod.
use super::{Entry, Listing, MAX_INDEX, Repo, Snapshot, net, parse, saved::Saved};
use crate::{config, job::Progress};
use anyhow::{Result, bail};
use semver::{Version, VersionReq};
use sha2::{Digest, Sha256};
use std::path::{Path, PathBuf};

fn cached(launcher: &Path, repo: &Repo) -> PathBuf {
    let key = Sha256::digest(repo.slug.as_bytes());
    launcher.with_file_name(format!("mod-index-{key:x}.json"))
}

pub(super) fn remember(launcher: &Path, repo: &Repo, bytes: &[u8]) {
    if net::local().is_some() {
        return;
    }
    let path = cached(launcher, repo);
    let Some(dir) = path.parent() else { return };
    // Cache failure must never prevent browsing. Replace the file without following a link in its place.
    if let Ok(tmp) = tempfile::NamedTempFile::new_in(dir)
        && std::fs::write(tmp.path(), bytes).is_ok()
    {
        let _ = tmp.persist(path);
    }
}

#[derive(Default, Debug)]
pub struct Hints(Vec<Listing>);

impl Hints {
    pub fn read(launcher: &Path) -> Self {
        let saved = Saved::read(&config::read(launcher).unwrap_or_default());
        let local = net::local();
        let mut lists = Vec::new();
        for link in &saved.links {
            let Ok(repo) = Repo::parse(link) else { continue };
            let path = match &local {
                Some(folder) => folder.join("mods.json"),
                None => cached(launcher, &repo),
            };
            if path.metadata().is_ok_and(|m| m.is_file() && m.len() <= MAX_INDEX)
                && let Ok(data) = std::fs::read(path)
                && let Ok(list) = parse(Snapshot { repo, commit: String::new() }, &data)
            {
                lists.push(list);
            }
            if local.is_some() {
                break;
            }
        }
        Self(lists)
    }

    pub fn title(&self, id: &str, req: &VersionReq) -> Option<&str> {
        self.0.iter().find_map(|list| candidate(list, id, req).map(|e| e.name.as_str()))
    }
}

fn candidate<'a>(list: &'a Listing, id: &str, req: &VersionReq) -> Option<&'a Entry> {
    list.mods.iter().find(|e| e.id == id && !e.blocked() && Version::parse(&e.version).is_ok_and(|v| req.matches(&v)))
}

pub type Needs = Vec<(String, VersionReq)>;

pub fn missing(found: &crate::mod_files::Found, library: &crate::library::Library) -> Needs {
    found
        .manifest
        .dependencies
        .iter()
        .filter(|dep| {
            !library.items.iter().any(|item| {
                item.row.id == dep.id && Version::parse(&item.row.version).is_ok_and(|v| dep.requirement.matches(&v))
            })
        })
        .map(|dep| (dep.id.clone(), dep.requirement.clone()))
        .collect()
}

pub fn find(saved: &Saved, launcher: &Path, needs: &[(String, VersionReq)], progress: &Progress) -> Result<Listing> {
    let mut unavailable = false;
    for link in &saved.links {
        net::check(progress)?;
        let repo = Repo::parse(link)?;
        match super::refresh(repo, launcher, progress) {
            Ok(list) if needs.iter().all(|(id, req)| candidate(&list, id, req).is_some()) => return Ok(list),
            Err(_) => unavailable = true,
            _ => {}
        }
        if net::local().is_some() {
            break;
        }
    }
    if unavailable {
        bail!("Could not find the required mods. Some sources are unavailable.")
    }
    bail!("No saved source offers all the required versions.")
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn local_import_only_requests_missing_or_incompatible_dependencies() {
        use crate::library::tests::{Place, write_mod};
        let place = Place::new("source-local-needs");
        write_mod(&place.mods().join("base"), "base", "");
        let dir = place.0.join("paint");
        write_mod(&dir, "paint", "[dependencies]\nbase='*'\nother='^2'");
        let found = crate::mod_files::look(&dir).unwrap().remove(0);
        let needs = missing(&found, &place.read());
        assert_eq!(needs, [("other".to_string(), VersionReq::parse("^2").unwrap())]);
    }

    #[test]
    fn hints_only_offer_matching_versions_of_content_mods() {
        let repo = Repo::parse("https://github.com/Test/Tools").unwrap();
        let data = json!({"format":1,"mods":[{"id":"sample.shared","version":"1.0.0","name":"Shared Data",
            "authors":["Team"],"category":"cars","license":"CC0","description":"Example",
            "size":1,"sha256":"0".repeat(64),"package":"example.zip"}]})
        .to_string();
        let mut hints = Hints(vec![parse(Snapshot { repo, commit: String::new() }, data.as_bytes()).unwrap()]);
        assert_eq!(hints.title("sample.shared", &VersionReq::STAR), Some("Shared Data"));
        assert_eq!(hints.title("sample.shared", &VersionReq::parse("^2").unwrap()), None);
        hints.0[0].mods[0].code = true;
        assert_eq!(hints.title("sample.shared", &VersionReq::STAR), None);
    }
}
