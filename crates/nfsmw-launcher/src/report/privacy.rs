//! Redact a candidate diagnostic before it enters the report. Folder and name
//! matches are local only. Do not copy config values, file contents or errors.
use super::Private;
use crate::paths::Paths;
use regex::{Captures, Regex, RegexBuilder};
use std::path::Path;
use std::sync::LazyLock;

impl Private {
    pub(super) fn include_profile(&mut self, config: &Path) {
        let Some(root) = config.parent() else { return };
        let career = root.join("career");
        self.add_filenames(&career, true);
        if let Some(other) = std::env::var_os("NFSMW_CAREER_DIR") {
            self.add_filenames(Path::new(&other), true);
        }
        let saves = root.join("saves");
        self.add_filenames(&saves, false);
        for file in ["aliases.toml", "aliases.sav"] {
            if let Some(index) = alias_index(&saves.join(file)) {
                for (name, slot) in index {
                    self.0.push(name.to_lowercase());
                    if let Some(slot) = slot.as_str() {
                        self.0.push(slot.to_lowercase());
                    }
                }
            }
        }
        self.0.retain(|name| !name.trim().is_empty());
        self.0.sort_by_key(|name| std::cmp::Reverse(name.len()));
        self.0.dedup();
    }

    fn add_filenames(&mut self, folder: &Path, career: bool) {
        for entry in std::fs::read_dir(folder).into_iter().flatten().flatten() {
            let path = entry.path();
            let name = match career {
                true => path.file_name(),
                false if path.extension().is_some_and(|ext| ext.eq_ignore_ascii_case("sav")) => path.file_stem(),
                false => None,
            };
            if let Some(name) = name.and_then(|name| name.to_str()) {
                self.0.push(name.to_lowercase());
            }
        }
    }
}

/// Only the alias-to-slot index, never individual saves. The game stores
/// this TOML index either directly or after its 24-byte header (saves.rs).
fn alias_index(path: &Path) -> Option<toml::Table> {
    let meta = path.symlink_metadata().ok()?;
    if !meta.is_file() || meta.len() > 64 * 1024 {
        return None;
    }
    let bytes = std::fs::read(path).ok()?;
    let table = match path.extension()?.to_str()? {
        "sav" if bytes.get(16..20)? == b"Game" => bytes.get(24..)?,
        "toml" => &bytes,
        _ => return None,
    };
    std::str::from_utf8(table).ok()?.parse().ok()
}

#[derive(Default)]
pub(super) struct Filter {
    names: Option<Regex>,
    folders: Vec<(String, &'static str)>,
}

impl Filter {
    pub(super) fn new(private: &Private, paths: &Paths, game: Option<&Path>, mods: &Path) -> Option<Self> {
        let pattern = private
            .0
            .iter()
            .map(|name| {
                let escaped = regex::escape(name);
                match name.chars().count() {
                    0..=2 => format!(r"\b{escaped}\b"),
                    _ => escaped,
                }
            })
            .collect::<Vec<_>>()
            .join("|");
        let mut filter = Self::default();
        if !pattern.is_empty() {
            // Fail closed on an unusually large index instead of skipping its names.
            filter.names = Some(RegexBuilder::new(&pattern).case_insensitive(true).build().ok()?);
        }
        let mut add = |path: &Path, label| {
            let normalized = normalize(&path.to_string_lossy());
            if !normalized.is_empty() {
                filter.folders.push((normalized, label));
            }
        };
        if let Some(dir) = game {
            add(dir, "<game folder>");
        }
        add(mods, "<mods folder>");
        add(&paths.build, "<launcher folder>");
        add(&paths.config.with_file_name("mods"), "<mods folder>");
        if let Some(dir) = paths.config.parent().and_then(Path::parent) {
            add(dir, "<profile folder>");
        }
        for (key, label) in [
            ("USERPROFILE", "<user folder>"),
            ("HOME", "<user folder>"),
            ("TEMP", "<temp folder>"),
            ("TMP", "<temp folder>"),
            ("BLACKBOX_PROFILE_DIR", "<profile folder>"),
            ("NFSMW_CAREER_DIR", "<profile folder>"),
        ] {
            if let Some(dir) = std::env::var_os(key) {
                add(Path::new(&dir), label);
            }
        }
        filter.folders.sort_by_key(|(dir, _)| std::cmp::Reverse(dir.len()));
        Some(filter)
    }

    fn folder(&self, path: &str) -> &'static str {
        let path = normalize(path);
        self.folders
            .iter()
            .find_map(|(dir, label)| {
                path.strip_prefix(dir).filter(|tail| tail.is_empty() || tail.starts_with('/')).map(|_| *label)
            })
            .unwrap_or("<path>")
    }

    /// Keep a Rust file and coordinates, but no build machine directories.
    /// For an unquoted path, spaces and punctuation can be part of the name.
    /// Prefer losing a suffix to leaking part of a path.
    fn paths(&self, mut line: &str) -> String {
        static START: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)(?:[a-z]:|crates|libs|src)?[\\/]").unwrap());
        static SOURCE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)[\\/]([\w.-]+\.rs:\d+(?::\d+)?)").unwrap());
        static END: LazyLock<Regex> =
            LazyLock::new(|| Regex::new(r#"(?i)"|:\s|\s\((?:os error|code|from)\s|\s->\s"#).unwrap());
        let mut result = String::new();
        while let Some(start) = START.find(line) {
            let (before, tail) = line.split_at(start.start());
            result.push_str(before);
            let stop = match before.chars().last() {
                Some('"') => tail.find('"'),
                Some('\'') => tail.rfind('\''),
                _ => END.find(tail).map(|m| m.start()),
            }
            .unwrap_or(tail.len());
            let path = &tail[..stop];
            if let Some(location) = SOURCE.captures(path).and_then(|c| c.get(1)) {
                result.push_str(location.as_str());
                line = &tail[location.end()..];
                continue;
            }
            result.push_str(self.folder(path));
            line = &tail[stop..];
        }
        result.push_str(line);
        result
    }

    pub(super) fn clean(&self, line: &str) -> Option<String> {
        static URL: LazyLock<Regex> =
            LazyLock::new(|| Regex::new(r#"(?i)(?:[a-z][a-z0-9+.-]*://|www\.|[\w.-]+\.[a-z]+\?)[^\s"']+"#).unwrap());
        static EMAIL: LazyLock<Regex> = LazyLock::new(|| Regex::new(r#"[^\s<>"']+@[^\s<>"']+"#).unwrap());
        static FIELD: LazyLock<Regex> = LazyLock::new(|| {
            Regex::new(
                r#"(?ix)
                \b (?: authorization | bearer | password | passwd | secret | cookie | api[_-]?key |
                       (?: access[_-]? | refresh[_-]? )? token | session[_-]?id |
                       (?: player | profile | save | user | computer ) (?: [\x20_-]? name )? |
                       alias | save\s+(?:contents?|data|payload) )
                   ["']? (?: \s*[:=] | \s+["'] ) .*
                | \b (?:bearer|password|token|secret|save\s+(?:contents?|data|payload)) \s+ .*
            "#,
            )
            .unwrap()
        });
        static ADDRESS: LazyLock<Regex> = LazyLock::new(|| {
            Regex::new(
                r"(?ix)
                \[ [a-f0-9:.]* : [a-f0-9:.]+ (?: %[\w.-]+ )? \] (?::\d+)?
                | (?:\d{1,3}\.){3}\d{1,3}(?::\d+)?
                | [a-f0-9:]*:[a-f0-9:]*:[a-f0-9:.]+
            ",
            )
            .unwrap()
        });
        static TOKEN: LazyLock<Regex> = LazyLock::new(|| {
            Regex::new(r"(?i)(?:gh[pousr]_|github_pat_|sk-|akia|eyj)[\w.+-]+|(?:0x)?[0-9a-f]{12,}|[a-z0-9_+=-]{28,}")
                .unwrap()
        });
        if line.len() > 2048 || line.chars().any(|c| (c.is_control() && c != '\t') || c == '\u{fffd}') {
            return None;
        }
        let line = URL.replace_all(line, "<url>");
        let line = EMAIL.replace_all(&line, "<email>");
        let line = self.paths(&line);
        let line = FIELD.replace_all(&line, "<private>");
        let line = ADDRESS.replace_all(&line, |caps: &Captures<'_>| {
            let raw = &caps[0];
            let at = caps.get(0).expect("matched address");
            let part_of_symbol = line[..at.start()].ends_with(char::is_alphanumeric)
                || line[at.end()..].starts_with(char::is_alphanumeric);
            if raw.starts_with('[')
                || raw.matches('.').count() >= 3
                || (!part_of_symbol && raw.trim_end_matches('.').parse::<std::net::Ipv6Addr>().is_ok())
            {
                return "<ip>".to_owned();
            }
            raw.to_owned()
        });
        let line = TOKEN.replace_all(&line, |caps: &Captures<'_>| {
            let word = &caps[0];
            // API error names can be as long as credentials.
            if ["VK_ERROR_", "DXGI_ERROR_", "D3D12_ERROR_"].iter().any(|prefix| word.starts_with(prefix))
                && word.bytes().all(|c| c.is_ascii_uppercase() || c == b'_' || c.is_ascii_digit())
            {
                return word.to_owned();
            }
            "<token>".to_owned()
        });
        match &self.names {
            Some(names) => Some(names.replace_all(&line, "<name>").into_owned()),
            None => Some(line.into_owned()),
        }
    }
}

fn normalize(value: &str) -> String {
    value.replace('\\', "/").trim_start_matches("//?/").trim_end_matches('/').to_lowercase()
}
