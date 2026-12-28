//! Read-only access to public mod repositories. Setup preloads the default list in the background.
//! Outside setup, only opening Sources or requesting a repair starts a fetch. Each listing pins one commit.

use anyhow::{Context, Result, ensure};
use blackbox_modding::host::manifest::is_valid_id;
use nfsmw_config::modding::catalog::Category;
use semver::{Version, VersionReq};
use serde::Deserialize;
use std::collections::{BTreeMap, BTreeSet};

use crate::{job::Progress, safe_path};

mod alternative;
pub mod batch;
pub(crate) mod net;
mod package;
pub mod repair;
pub mod saved;
pub mod selection;
#[cfg(test)]
mod tests;

pub use alternative::Alternative;
pub use package::{Install, install, origin};

const MIB: u64 = 1024 * 1024;
const MAX_INDEX: u64 = 2 * MIB;
const MAX_ZIP: u64 = 512 * MIB;
const MAX_PICTURE: u64 = 4 * MIB;

#[derive(Debug, Clone)]
pub struct Repo {
    pub slug: String,
}

fn plain(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 150
        && !s.starts_with('.')
        && !s.ends_with('.')
        && !s.contains("..")
        && s.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'.' | b'-'))
}

impl Repo {
    pub fn parse(link: &str) -> Result<Self> {
        let url = link.trim().trim_end_matches('/').to_ascii_lowercase();
        let slug = url.strip_prefix("https://github.com/").context("Use https://github.com/owner/repository")?;
        let slug = slug.strip_suffix(".git").unwrap_or(slug);
        ensure!(
            slug.split('/').count() == 2 && slug.split('/').all(plain),
            "Use the repository link without a branch or file name"
        );
        Ok(Self { slug: slug.to_owned() })
    }
}

#[derive(Debug, Deserialize)]
struct Index {
    format: u32,
    mods: Vec<Entry>,
}

#[derive(Debug, Clone, Deserialize)]
struct Release {
    tag: String,
    asset: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Entry {
    pub id: String,
    pub name: String,
    pub version: String,
    pub category: String,
    pub description: String,
    pub authors: Vec<String>,
    pub license: String,
    pub min_game: Option<String>,
    #[serde(default)]
    pub dependencies: BTreeMap<String, String>,
    #[serde(default)]
    pub conflicts: BTreeMap<String, String>,
    #[serde(default)]
    pub installs: BTreeMap<String, serde_json::Value>,
    #[serde(default)]
    pub requires: BTreeMap<String, serde_json::Value>,
    pub size: u64,
    sha256: String,
    package: Option<String>,
    release: Option<Release>,
    pub preview: Option<String>,
    #[serde(default)]
    pub previews: Vec<String>,
    #[serde(default, alias = "has_code")]
    pub code: bool,
    library: Option<serde_json::Value>,
}

fn relative(value: &str) -> bool {
    value.len() <= 400 && value.split('/').all(plain) && safe_path::relative(value).is_some()
}

pub fn text(value: &str) -> bool {
    !value.trim().is_empty()
        && value.len() <= 1024
        && !value.chars().any(|c| c.is_control() || matches!(c,'\u{202a}'..='\u{202e}'|'\u{2066}'..='\u{2069}'))
}

impl Entry {
    fn check(&self) -> Result<()> {
        ensure!(is_valid_id(&self.id) && safe_path::relative(&self.id).is_some(), "Invalid mod ID");
        ensure!(
            text(&self.name)
                && text(&self.description)
                && text(&self.license)
                && (1..=16).contains(&self.authors.len())
                && self.authors.iter().all(|s| text(s)),
            "Missing or invalid mod information"
        );
        ensure!(Category::parse(&self.category).is_some(), "Unknown category");
        Version::parse(&self.version)?;
        if let Some(v) = &self.min_game {
            Version::parse(v)?;
        }
        for (id, req) in self.dependencies.iter().chain(&self.conflicts) {
            ensure!(is_valid_id(id) && text(req), "Invalid requirement");
            VersionReq::parse(req)?;
        }
        ensure!(self.installs.keys().chain(self.requires.keys()).all(|id| is_valid_id(id)), "Invalid game requirement");
        ensure!(self.sha256.len() == 64 && self.sha256.bytes().all(|b| b.is_ascii_hexdigit()), "Invalid SHA-256");
        ensure!(self.size > 0 && self.size <= MAX_ZIP, "Package exceeds the size limit");
        let valid = match (&self.package, &self.release) {
            (Some(p), None) => relative(p) && p.ends_with(".zip"),
            (None, Some(r)) => plain(&r.tag) && plain(&r.asset) && r.asset.ends_with(".zip"),
            _ => false,
        };
        ensure!(valid, "Expected a relative ZIP path or a release tag and ZIP asset");
        ensure!(self.previews.len() <= 16, "Too many preview pictures");
        for path in self.preview.iter().chain(&self.previews) {
            ensure!(relative(path) && (path.ends_with(".png") || path.ends_with(".jpg")), "Invalid preview path");
        }
        Ok(())
    }

    pub fn first_picture(&self) -> Option<&str> {
        self.preview.as_deref().or_else(|| self.previews.first().map(String::as_str))
    }

    pub fn blocked(&self) -> bool {
        self.code || self.library.is_some()
    }

    pub fn category_name(&self) -> &'static str {
        Category::parse(&self.category).unwrap_or_default().label()
    }

    pub fn comparison(&self, installed: &str) -> Option<std::cmp::Ordering> {
        Some(Version::parse(&self.version).ok()?.cmp_precedence(&Version::parse(installed).ok()?))
    }

    pub fn conflicts_with(&self, id: &str, version: &str) -> bool {
        self.conflicts
            .get(id)
            .and_then(|s| VersionReq::parse(s).ok())
            .is_some_and(|req| Version::parse(version).is_ok_and(|v| req.matches(&v)))
    }
}

#[derive(Debug, Clone)]
pub struct Snapshot {
    pub repo: Repo,
    commit: String,
}

impl Snapshot {
    fn raw(&self, path: &str) -> String {
        format!("https://raw.githubusercontent.com/{}/{}/{path}", self.repo.slug, self.commit)
    }
}

#[derive(Debug)]
pub struct Listing {
    pub snapshot: Snapshot,
    pub mods: Vec<Entry>,
}

fn parse(snapshot: Snapshot, data: &[u8]) -> Result<Listing> {
    ensure!(data.len() as u64 <= MAX_INDEX, "Index exceeds 2 MiB");
    let index: Index = serde_json::from_slice(data).context("Cannot read mods.json")?;
    ensure!(index.format == 1 && index.mods.len() <= 500, "Expected a format 1 index with up to 500 mods");
    let mut ids = BTreeSet::new();
    for (i, item) in index.mods.iter().enumerate() {
        item.check().with_context(|| format!("Invalid mod number {}", i + 1))?;
        ensure!(ids.insert(&item.id), "Duplicate mod ID");
    }
    Ok(Listing { snapshot, mods: index.mods })
}

fn fetch(
    repo: Repo,
    source: &dyn net::Fetch,
    progress: &Progress,
    launcher: Option<&std::path::Path>,
) -> Result<Listing> {
    let commit = net::head(&repo, source, progress)?;
    let snapshot = Snapshot { repo, commit };
    let data = net::bytes(source, &snapshot.raw("mods.json"), MAX_INDEX, progress)?;
    let listing = parse(snapshot, &data)?;
    if let Some(path) = launcher {
        repair::remember(path, &listing.snapshot.repo, &data);
    }
    Ok(listing)
}

pub fn refresh(repo: Repo, launcher: &std::path::Path, progress: &Progress) -> Result<Listing> {
    fetch(repo, &*net::source(), progress, Some(launcher))
}

pub fn picture(snapshot: &Snapshot, path: &str, progress: &Progress) -> Result<eframe::egui::ColorImage> {
    ensure!(!snapshot.commit.is_empty(), "Example only");
    ensure!(relative(path), "Invalid preview path");
    let url = snapshot.raw(path);
    let bytes = net::bytes(&*net::source(), &url, MAX_PICTURE, progress)?;
    let temp = tempfile::NamedTempFile::new()?;
    std::fs::write(temp.path(), bytes)?;
    net::check(progress)?;
    crate::ui::pictures::decode(temp.path()).context("Preview could not be decoded")
}

/// The existing screenshot harness may supply a local index. This never authorizes an install.
#[cfg(any(debug_assertions, test))]
pub fn example(path: &std::path::Path, repo: Repo) -> Result<Listing> {
    ensure!(path.metadata()?.len() <= MAX_INDEX, "Index too large");
    parse(Snapshot { repo, commit: String::new() }, &std::fs::read(path)?)
}
