//! Whether there is a newer version, and what changed: asked of GitHub's public API, for the repository and branch this build came from.
//!
//! The question holds the repository, the branch and this build's own revision, and a fixed program name. Nothing about the player or the
//! PC is in it. A check only reads metadata. Package downloads need an explicit click.

use crate::i18n::t;
use std::path::{Path, PathBuf};
use std::time::Duration;

use anyhow::{Context, Result, bail, ensure};
use serde_json::Value;
use ureq::Agent;
use ureq::tls::{TlsConfig, TlsProvider};

/// Where this project lives when the build does not say.
pub(crate) const REPOSITORY: &str = "47PADO47/nfs-mw";
const BRANCH: &str = "main";
/// The value of "follow" that means the releases instead of a branch.
pub const RELEASES: &str = "releases";
const MOST_BYTES: u64 = 24 * 1024 * 1024;
const LISTED: u64 = 60;

/// What the build says of itself in `BUILD.json`, beside the program.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Build {
    /// The commit it was built from.
    pub revision: Option<String>,
    pub version: Option<String>,
    pub repository: Option<String>,
    pub follow: Option<String>,
    /// The mods folder that comes with the build, until the player picks one.
    pub mods_dir: Option<PathBuf>,
    /// Allow ray tracing until the player says otherwise.
    pub ray_tracing: bool,
    /// The profile folder that comes with the build, for a set of builds that share one.
    pub profile_dir: Option<PathBuf>,
}

impl Build {
    pub fn read(folder: &Path) -> Self {
        let release = crate::updater::package::Manifest::read(folder).ok();
        let text = std::fs::read_to_string(folder.join("BUILD.json")).unwrap_or_default();
        let json: Value = serde_json::from_str(text.trim_start_matches('\u{feff}')).unwrap_or_default();
        let text = |value: &Value| value.as_str().map(str::to_owned);
        Self {
            revision: release
                .as_ref()
                .map(|m| m.revision.clone())
                .or_else(|| text(&json["revision"]).filter(|revision| is_revision(revision))),
            version: release.map(|m| m.version),
            repository: text(&json["update"]["repository"]),
            follow: text(&json["update"]["follow"]),
            mods_dir: text(&json["launcher"]["mods_dir"]).map(|dir| folder.join(dir)),
            ray_tracing: json["launcher"]["ray_tracing"].as_bool().unwrap_or(false),
            profile_dir: text(&json["launcher"]["profile_dir"])
                .and_then(|dir| std::path::absolute(folder.join(dir)).ok())
                .filter(|dir| dir.is_dir()),
        }
    }

    pub fn label(&self) -> String {
        if let Some(version) = &self.version {
            return t!("build-version", version = version);
        }
        self.short().map_or_else(|| "Most Wanted".to_string(), |short| t!("build-version", version = short))
    }

    /// The first letters of the revision, as people write it.
    pub fn short(&self) -> Option<&str> {
        self.revision.as_deref()?.get(..9)
    }
}

/// Which repository and branch to ask about.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Source {
    pub repository: String,
    pub follow: String,
}

impl Source {
    /// A release always follows the official branch. Keep local history preferences
    /// available to development builds without applying them to packaged copies.
    pub fn of(own: &crate::choices::Own, build: &Build) -> Self {
        if build.version.is_some() {
            return Self { repository: REPOSITORY.into(), follow: BRANCH.into() };
        }
        let first =
            |a: &Option<String>, b: &Option<String>, c: &str| a.clone().or_else(|| b.clone()).unwrap_or(c.into());
        Self {
            repository: first(&own.repository, &build.repository, REPOSITORY),
            follow: first(&own.follow, &build.follow, BRANCH),
        }
    }

    /// The names go into an address, so only what GitHub allows in them is taken.
    fn check(&self) -> Result<()> {
        let plain = |text: &str, more: &str| {
            !text.is_empty()
                && text.chars().all(|c| c.is_ascii_alphanumeric() || more.contains(c))
                && !text.contains("..")
        };
        let parts: Vec<&str> = self.repository.split('/').collect();
        ensure!(
            parts.len() == 2 && parts.iter().all(|part| plain(part, "-_.")),
            "the repository is written owner/name"
        );
        ensure!(plain(&self.follow, "-_./"), "that is not the name of a branch");
        Ok(())
    }
}

/// A change, in a line.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Change {
    pub kind: Kind,
    pub text: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Kind {
    New,
    Fixed,
    Faster,
    Other,
}

impl Kind {
    pub fn label(self) -> String {
        match self {
            Kind::New => t!("updates-kind-new"),
            Kind::Fixed => t!("updates-kind-fixed"),
            Kind::Faster => t!("updates-kind-faster"),
            Kind::Other => t!("updates-kind-other"),
        }
    }
}

/// The answer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Answer {
    /// This build has everything.
    Current,
    /// So many changes are newer than this build. `changes` has the latest of them that matter to a player.
    Newer { count: u64, changes: Vec<Change>, name: String, page: String },
    /// The source does not have this build's revision: it was made from work that is not published there.
    Unknown { page: String },
}

fn is_revision(text: &str) -> bool {
    (7..=40).contains(&text.len()) && text.chars().all(|c| c.is_ascii_hexdigit())
}

/// Ask GitHub.
pub struct News {
    pub answer: Result<Answer, String>,
    pub release: Result<Option<crate::updater::Release>, String>,
}

pub fn check(source: &Source, build: &Build) -> News {
    let agent = agent();
    let answer = branch(source, build, &agent).map_err(|e| e.to_string());
    let release = match (&build.version, source.repository.as_str(), source.follow.as_str()) {
        (Some(current), REPOSITORY, BRANCH) if cfg!(windows) => {
            crate::updater::latest(current, &agent).map_err(|e| e.to_string())
        }
        _ => Ok(None),
    };
    News { answer, release }
}

fn branch(source: &Source, build: &Build, agent: &Agent) -> Result<Answer> {
    source.check()?;
    let revision = build
        .revision
        .as_deref()
        .context("This copy has no version information. Get a complete release to check for changes.")?;
    let api = format!("https://api.github.com/repos/{}", source.repository);
    let site = format!("https://github.com/{}", source.repository);
    let (target, name, page) = match source.follow == RELEASES {
        true => {
            let Some(release) = get(agent, &format!("{api}/releases/latest"))? else {
                bail!("There is no download yet.");
            };
            let tag = release["tag_name"].as_str().with_context(|| t!("updates-release-nameless"))?.to_owned();
            let page = format!("{site}/releases/tag/{tag}");
            (tag.clone(), release["name"].as_str().filter(|name| !name.is_empty()).unwrap_or(&tag).to_owned(), page)
        }
        false => (source.follow.clone(), source.follow.clone(), format!("{site}/tree/{}", source.follow)),
    };
    // The first page of an answer carries every changed file, so the number of changes is asked with an empty second page.
    let compare = |per_page: u64, page: u64| {
        get(agent, &format!("{api}/compare/{revision}...{target}?per_page={per_page}&page={page}"))
    };
    let Some(summary) = compare(1, 2)? else { return Ok(Answer::Unknown { page }) };
    let count = summary["ahead_by"].as_u64().with_context(|| t!("updates-github-unknown"))?;
    if count == 0 {
        return Ok(Answer::Current);
    }
    // The commits come oldest first, so the latest are on the last page.
    let latest = compare(LISTED, count.div_ceil(LISTED))?.unwrap_or_default();
    Ok(Answer::Newer { count, changes: changes(&latest), name, page })
}

fn agent() -> Agent {
    let tls = TlsConfig::builder().provider(TlsProvider::NativeTls).build();
    let config = Agent::config_builder()
        .tls_config(tls)
        .https_only(true)
        .max_redirects(0)
        .http_status_as_error(false)
        .timeout_global(Some(Duration::from_secs(20)))
        .user_agent("nfsmw-launcher")
        .build();
    Agent::new_with_config(config)
}

/// The answer at `url`; `None` when there is nothing there.
pub(crate) fn get(agent: &Agent, url: &str) -> Result<Option<Value>> {
    let request = agent.get(url).header("Accept", "application/vnd.github+json");
    let mut answer = request.call().with_context(|| t!("updates-github-offline"))?;
    match answer.status().as_u16() {
        200 => {}
        404 | 422 => return Ok(None),
        403 | 429 => bail!(t!("updates-github-limit")),
        status => bail!(t!("updates-github-error", status = format!("{status}"))),
    }
    let text = answer
        .body_mut()
        .with_config()
        .limit(MOST_BYTES)
        .read_to_string()
        .with_context(|| t!("updates-github-reading"))?;
    Ok(Some(serde_json::from_str(&text).with_context(|| t!("updates-github-unknown"))?))
}

/// The commits that mean something to a player, the latest first: their titles without the marks the project puts on them.
fn changes(answer: &Value) -> Vec<Change> {
    let commits = answer["commits"].as_array().map(Vec::as_slice).unwrap_or_default();
    let titles = commits.iter().rev().filter_map(|commit| commit["commit"]["message"].as_str()?.lines().next());
    titles.filter_map(change).collect()
}

fn change(title: &str) -> Option<Change> {
    let title = title.trim();
    let (mark, text) = title.split_once(": ").unwrap_or(("", title));
    let kind = match mark.split(['(', '!']).next().unwrap_or_default() {
        "feat" => Kind::New,
        "fix" => Kind::Fixed,
        "perf" => Kind::Faster,
        "docs" | "test" | "chore" | "ci" | "style" | "refactor" | "build" => return None,
        _ if title.starts_with("Merge ") => return None,
        // Not one of the project's marks: the colon is part of the sentence.
        _ => return Some(Change { kind: Kind::Other, text: title.to_owned() }),
    };
    let mut letters = text.chars();
    let text = letters.next().map(|first| first.to_uppercase().chain(letters).collect())?;
    Some(Change { kind, text })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn titles_become_lines_a_player_understands() {
        let commit = |message: &str| serde_json::json!({ "commit": { "message": message } });
        let answer = serde_json::json!({ "commits": [
            commit("feat(render): softer shadows\n\nlong text"),
            commit("docs: a page"),
            commit("Merge branch 'x'"),
            commit("fix!: rain on the windscreen"),
            commit("Tokyo: a new map"),
        ]});
        let found = changes(&answer);
        let lines: Vec<(Kind, &str)> = found.iter().map(|change| (change.kind, change.text.as_str())).collect();
        assert_eq!(
            lines,
            [(Kind::Other, "Tokyo: a new map"), (Kind::Fixed, "Rain on the windscreen"), (Kind::New, "Softer shadows")]
        );
    }

    #[test]
    fn a_source_that_is_no_repository_is_never_asked() {
        let source = |repository: &str, follow: &str| Source { repository: repository.into(), follow: follow.into() };
        assert!(source("some-one/a.b", "feat/new_thing").check().is_ok());
        for (repository, follow) in
            [("a", "main"), ("a/b/c", "main"), ("a/b?x", "main"), ("a/b", "x y"), ("a/..", "m"), ("a/b", "")]
        {
            assert!(source(repository, follow).check().is_err(), "{repository} {follow}");
        }
    }

    #[test]
    fn a_build_says_where_it_came_from() {
        let folder = std::env::temp_dir().join(format!("nfsmw-launcher-build-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        assert_eq!(Build::read(&folder), Build::default());
        let text = r#"{"revision": "0123456789abcdef", "update": {"repository": "a/b", "follow": "dev"},
            "launcher": {"mods_dir": "mods", "ray_tracing": true}}"#;
        std::fs::write(folder.join("BUILD.json"), text).unwrap();
        let build = Build::read(&folder);
        assert_eq!(build.short(), Some("012345678"));
        let own = crate::choices::Own::read(&toml::Table::new(), &build);
        assert!(own.ray_tracing && own.mods_dir == Some(folder.join("mods")));
        let saved = folder.join("launcher.toml");
        own.save(&saved, &build).unwrap();
        assert!(!std::fs::read_to_string(&saved).unwrap().contains("mods_dir"));
        assert_eq!(Source::of(&own, &build), Source { repository: "a/b".into(), follow: "dev".into() });
        assert_eq!(Source::of(&own, &Build::default()).repository, REPOSITORY);
        std::fs::remove_dir_all(folder).unwrap();
    }
}
