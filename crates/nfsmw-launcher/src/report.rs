//! Build a plain-text report from typed facts. Only the version and the short
//! system summary can be part of the link. Copy and save use the same preview.
use std::fmt::Write as _;
use std::path::Path;

use crate::app::App;
use crate::config;
use crate::updates::{Build, REPOSITORY};
use game_install::GameDir;
use nfsmw_config::settings::{advanced, quality, setting::Setting};
use nfsmw_data::{game::SPEC, languages};
use toml::Table;

mod log;
#[cfg(test)]
mod log_tests;
mod privacy;
#[cfg(test)]
mod tests;
#[cfg(windows)]
mod windows;

pub struct Report {
    version: String,
    summary: String,
    pub text: String,
}

impl Report {
    fn new(version: String, hardware: Hardware, api: &str, details: &str) -> Self {
        let gpu = hardware.gpu.first().map_or("Unknown", String::as_str);
        let summary = format!("{} · GPU: {gpu} · API: {api}", hardware.os);
        let mut text = format!("Game and launcher: {version}\n{summary}\n");
        for other in hardware.gpu.iter().skip(1) {
            let _ = writeln!(text, "Additional GPU: {other}");
        }
        let _ = write!(text, "CPU: {}\nRAM: {}\n{details}", hardware.cpu, hardware.ram);
        Self { version, summary, text }
    }

    pub fn url(&self) -> String {
        let hint = format!("{}\n\nPaste the full report from the launcher here.", self.summary);
        format!(
            "https://github.com/{REPOSITORY}/issues/new?template=bug_report.yml&version={}&diagnostics={}",
            encode(&self.version),
            encode(&hint)
        )
    }
}

fn encode(value: &str) -> String {
    let mut encoded = String::new();
    for byte in value.bytes() {
        if byte.is_ascii_alphanumeric() || b"-_.~".contains(&byte) {
            encoded.push(char::from(byte));
            continue;
        }
        let _ = write!(encoded, "%{byte:02X}");
    }
    encoded
}

fn version(build: &Build) -> String {
    // Build::read accepts stable releases and hexadecimal revisions only.
    let name = build.version.as_deref().unwrap_or("Local build");
    match build.short() {
        Some(revision) => format!("{name} ({revision})"),
        None => name.to_owned(),
    }
}

struct Hardware {
    os: String,
    cpu: String,
    ram: String,
    gpu: Vec<String>,
}

struct Private(Vec<String>);

impl Private {
    fn local(settings: &Table) -> Self {
        let names = ["USERNAME", "COMPUTERNAME", "USER", "HOSTNAME", "NFSMW_NET_NAME"]
            .into_iter()
            .filter_map(|key| std::env::var(key).ok())
            .chain(
                std::env::var_os("USERPROFILE").and_then(|root| Some(Path::new(&root).file_name()?.to_str()?.into())),
            )
            .chain(
                ["net_name", "player", "player_name", "profile_name", "save_name", "alias"]
                    .into_iter()
                    .filter_map(|key| config::text(settings, key).map(str::to_owned)),
            )
            .filter(|s| !s.is_empty())
            .map(|s| s.to_lowercase())
            .collect();
        Self(names)
    }

    fn sensitive(&self, value: &str) -> bool {
        let lower = value.to_lowercase();
        self.0.iter().any(|name| lower.contains(name))
            || [
                "token",
                "bearer",
                "password",
                "ghp_",
                "gho_",
                "ghs_",
                "ghr_",
                "ghu_",
                "github_pat_",
                "secret",
                "api_key",
                "sk-",
                "eyj",
                "akia",
            ]
            .iter()
            .any(|key| lower.contains(key))
            || value.split(|c: char| !c.is_ascii_digit() && c != '.').any(|part| part.matches('.').count() >= 3)
            || value.split(|c: char| !c.is_ascii_alphanumeric()).any(|part| part.len() > 26)
    }

    #[cfg(any(windows, test))]
    fn model(&self, value: &str) -> String {
        let name = value.split(" @ ").next().unwrap_or_default().trim();
        if name.is_empty()
            || name.len() > 90
            || self.sensitive(name)
            || !name.bytes().all(|b| b.is_ascii_alphanumeric() || b" .()+-_".contains(&b))
        {
            return "Unknown".into();
        }
        name.to_owned()
    }

    fn modification(&self, id: &str, version: &str) -> String {
        let safe = id.len() <= 80
            && !id.is_empty()
            && !self.sensitive(id)
            && id.bytes().all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b));
        let label = match safe {
            true => id,
            false => "<mod>",
        };
        // Build metadata and prerelease names are arbitrary strings.
        match semver::Version::parse(version) {
            Ok(v) => format!("{label} {}.{}.{}", v.major, v.minor, v.patch),
            Err(_) => format!("{label} (unknown version)"),
        }
    }
}

fn choice(config: &Table, took: &Table, key: &str) -> String {
    let Some(setting) = Setting::with_key(key) else { return "Unknown".into() };
    let Some(at) = setting.chosen(config) else { return "Unknown".into() };
    advanced::label(setting, &setting.choices[at], took)
}

fn resolution(config: &Table) -> String {
    let raw = Setting::with_key("resolution").and_then(|s| s.read(config)).unwrap_or_default();
    if raw == "native" {
        return "Native".into();
    }
    if let Some((w, h)) = raw.split_once('x')
        && let (Ok(w), Ok(h)) = (w.parse::<u16>(), h.parse::<u16>())
    {
        return format!("{w}x{h}");
    }
    "Unknown".into()
}

fn graphics(config: &Table, took: &Table, force_rays: bool) -> String {
    let style = crate::ui::settings::interface_name(config);
    let rays = quality::rays(config, force_rays).map_or("Custom", |at| quality::RAYS[at]);
    format!(
        "Resolution: {}   /   Interface: {style}\nUpscaler: {}   /   Quality: {}\nRay tracing: {rays}",
        resolution(config),
        choice(config, took, "upscaler"),
        choice(config, took, "upscale_quality")
    )
}

fn original(folder: Option<&Path>) -> String {
    let Some(dir) = folder.and_then(|folder| GameDir::open(folder).ok()) else { return "Not found".into() };
    let version = dir.validate(&SPEC).exe_build.unwrap_or("Unknown version");
    let tags = languages::LANGUAGES
        .iter()
        .filter(|lang| dir.exists(&format!("LANGUAGES/{}.bin", lang.stem)))
        .map(|lang| lang.tag)
        .collect::<Vec<_>>();
    let language = match languages::registry_language() {
        Some(tag) if tags.contains(&tag) || (tag == "en-GB" && tags.contains(&"en")) => tag.to_owned(),
        _ if tags.is_empty() => "Unknown".into(),
        _ => tags.join(", "),
    };
    format!("{version}   /   Language: {language}")
}

/// Take a snapshot before doing the slower work away from the UI.
pub fn collect(app: &App) -> impl FnOnce() -> Report + Send + 'static {
    let mut private = Private::local(&app.config);
    let version = version(&app.build);
    let api = choice(&app.config, &app.took, "backend");
    let settings = graphics(&app.config, &app.took, app.own.asks_for_rays(&app.config));
    let mods = app
        .library
        .items
        .iter()
        .map(|item| &item.row)
        .filter(|row| row.enabled)
        .map(|row| (row.id.clone(), row.version.clone()))
        .collect::<Vec<_>>();
    let folder = app.game_dir().map(Path::to_owned);
    let paths = app.paths.clone();
    let mods_dir = paths.mods(app.own.mods_dir.as_deref());
    move || {
        private.include_profile(&paths.config);
        let mods = match mods.is_empty() {
            true => "None".to_owned(),
            false => mods.iter().map(|(id, version)| private.modification(id, version)).collect::<Vec<_>>().join(", "),
        };
        #[cfg(windows)]
        let hardware = windows::read(&private);
        #[cfg(not(windows))]
        let hardware = Hardware {
            os: std::env::consts::OS.into(),
            cpu: std::env::consts::ARCH.into(),
            ram: "Unknown".into(),
            gpu: Vec::new(),
        };
        let original = original(folder.as_deref());
        let filter = privacy::Filter::new(&private, &paths, folder.as_deref(), &mods_dir);
        let last = log::last(&paths.logs, filter.as_ref());
        let details = format!("{settings}\nOriginal game: {original}\nEnabled mods: {mods}\n{last}");
        Report::new(version, hardware, &api, &details)
    }
}
