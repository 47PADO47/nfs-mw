//! Presentation metadata and the contents of a mod, including when switched off.
//! The inventory is read once, on demand, so normal game startup does no extra directory walks.

use super::manager::Row;
use blackbox_modding::host::Manifest;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub enum Category {
    Cars,
    Traffic,
    Police,
    World,
    Textures,
    Effects,
    Sound,
    Interface,
    Gameplay,
    #[default]
    Other,
}

impl Category {
    pub fn label(self) -> &'static str {
        match self {
            Self::Cars => "Cars",
            Self::Traffic => "Traffic",
            Self::Police => "Police",
            Self::World => "World",
            Self::Textures => "Textures",
            Self::Effects => "Effects",
            Self::Sound => "Sound",
            Self::Interface => "Interface & video",
            Self::Gameplay => "Gameplay",
            Self::Other => "Other",
        }
    }

    fn parse(name: &str) -> Option<Self> {
        Some(match name {
            "cars" => Self::Cars,
            "traffic" => Self::Traffic,
            "police" => Self::Police,
            "world" => Self::World,
            "textures" => Self::Textures,
            "effects" => Self::Effects,
            "sound" => Self::Sound,
            "interface" => Self::Interface,
            "gameplay" => Self::Gameplay,
            "other" => Self::Other,
            _ => return None,
        })
    }

    /// The choices in both panels. Empty categories never take a place.
    pub fn choices<'a>(rows: impl Iterator<Item = &'a Row>) -> Vec<(Option<Self>, String)> {
        let mut counts = BTreeMap::new();
        let mut total = 0;
        for row in rows {
            total += 1;
            *counts.entry(row.category()).or_insert(0usize) += 1;
        }
        let mut out = vec![(None, format!("All categories ({total})"))];
        out.extend(counts.into_iter().map(|(cat, n)| (Some(cat), format!("{} ({n})", cat.label()))));
        out
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Filter {
    #[default]
    All,
    On,
    Off,
    Problems,
    Restart,
}

impl Filter {
    pub const ALL: [Self; 5] = [Self::All, Self::On, Self::Off, Self::Problems, Self::Restart];
    pub fn label(self) -> &'static str {
        match self {
            Self::All => "All",
            Self::On => "On",
            Self::Off => "Off",
            Self::Problems => "Problems",
            Self::Restart => "Needs restart",
        }
    }
    pub fn accepts(self, row: &Row, changes: &super::changes::Changes) -> bool {
        match self {
            Self::All => true,
            Self::On => row.enabled,
            Self::Off => !row.enabled,
            Self::Problems => row.enabled && (row.reason.is_some() || changes.shadowed(&row.id)),
            Self::Restart => !row.live,
        }
    }
}

#[derive(Debug, Default, PartialEq, Eq)]
pub struct Details {
    pub authors: String,
    pub license: String,
    pub credits: String,
    pub homepage: Option<String>,
    pub changelog: String,
    explicit: Option<Category>,
    hint: String,
    dir: PathBuf,
    inventory: OnceLock<Inventory>,
}

impl Details {
    pub(super) fn read(dir: &Path, table: &toml::Value, manifest: Option<&Manifest>) -> Self {
        let field = |key: &str| {
            table.get("manager").and_then(|v| v.get(key)).and_then(toml::Value::as_str).unwrap_or_default().trim()
        };
        let url = field("homepage");
        let homepage = url
            .strip_prefix("https://")
            .or_else(|| url.strip_prefix("http://"))
            .filter(|rest| {
                !rest.starts_with('/')
                    && !rest.is_empty()
                    && !url.contains(['\\', '"'])
                    && !url.contains(char::is_whitespace)
                    && !url.contains(char::is_control)
            })
            .map(|_| url.to_owned());
        let hint = manifest.map(|m| format!("{} {}", m.id, m.name).to_ascii_lowercase()).unwrap_or_default();
        Self {
            authors: manifest.map(|m| m.authors.join(", ")).unwrap_or_default(),
            license: manifest.and_then(|m| m.license.clone()).unwrap_or_default(),
            credits: field("credits").to_owned(),
            homepage,
            changelog: field("changelog").to_owned(),
            explicit: Category::parse(field("category")).or_else(|| {
                ["career", "garage", "races"].iter().any(|key| table.get(*key).is_some()).then_some(Category::Gameplay)
            }),
            hint,
            dir: dir.to_owned(),
            inventory: OnceLock::new(),
        }
    }

    pub fn inventory(&self) -> &Inventory {
        self.inventory.get_or_init(|| {
            let mut inventory = Inventory::default();
            if !self.dir.as_os_str().is_empty() {
                inventory.walk(&self.dir, Path::new(""), 0);
                inventory.category = inventory.infer(&self.hint);
            }
            inventory
        })
    }

    pub fn picture(&self) -> Option<PathBuf> {
        if self.dir.as_os_str().is_empty() {
            return None;
        }
        ["preview.png", "preview.jpg", "screenshot.png", "screenshot.jpg", "icon.png", "icon.jpg"]
            .iter()
            .map(|name| self.dir.join(name))
            .find(|path| path.symlink_metadata().is_ok_and(|m| m.is_file()))
    }
}

impl Row {
    pub fn category(&self) -> Category {
        self.details.explicit.unwrap_or_else(|| self.details.inventory().category)
    }

    pub fn keywords(&self) -> String {
        format!("{} {} {} {} {}", self.id, self.about, self.details.authors, self.category().label(), self.version)
    }
}

/// Logical file sizes and distinct names, independent of which overlay wins.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Inventory {
    pub groups: BTreeMap<&'static str, BTreeSet<String>>,
    bytes: u64,
    partial: bool,
    category: Category,
    traffic: bool,
    police: bool,
    geometry: bool,
}

impl Inventory {
    pub fn size(&self) -> String {
        let mut n = self.bytes as f64;
        let mut unit = "B";
        for next in ["KiB", "MiB", "GiB", "TiB"] {
            if n < 1024.0 {
                break;
            }
            n /= 1024.;
            unit = next;
        }
        let prefix = match self.partial {
            true => "at least ",
            false => "",
        };
        format!("{prefix}{n:.1} {unit}")
    }

    fn walk(&mut self, root: &Path, relative: &Path, depth: u8) {
        if depth > 20 {
            self.partial = true;
            return;
        }
        let Ok(entries) = std::fs::read_dir(root.join(relative)) else {
            self.partial = true;
            return;
        };
        for entry in entries {
            let Ok(entry) = entry else {
                self.partial = true;
                continue;
            };
            let Ok(meta) = entry.metadata() else {
                self.partial = true;
                continue;
            };
            let path = relative.join(entry.file_name());
            if meta.is_symlink() {
                self.partial = true;
                continue;
            }
            if meta.is_dir() {
                self.walk(root, &path, depth + 1);
                continue;
            }
            if !meta.is_file() {
                continue;
            }
            self.bytes = self.bytes.saturating_add(meta.len());
            let name = path.to_string_lossy().replace('\\', "/").to_ascii_lowercase();
            if name.starts_with("cars/")
                // An inactive declaration still describes the role of the supplied models.
                && (name.ends_with(".toml") || name.ends_with(".toml.disabled"))
                && meta.len() < 1024 * 1024
                && let Ok(text) = std::fs::read_to_string(entry.path())
                && let Ok(car) = toml::from_str::<toml::Table>(&text)
            {
                match car.get("role").and_then(toml::Value::as_str) {
                    Some("traffic") => self.traffic = true,
                    Some("cop") => self.police = true,
                    _ => {}
                }
            }
            self.track(&name);
        }
    }

    fn add(&mut self, kind: &'static str, name: &str) {
        self.groups.entry(kind).or_default().insert(name.to_owned());
    }

    fn track(&mut self, path: &str) {
        let Some(file) = path.strip_prefix("files/") else {
            if let Some(car) = path.strip_prefix("cars/").and_then(|s| s.strip_suffix(".toml")) {
                self.add("Cars", car);
            }
            for (folder, kind) in [
                ("textures/", "Texture files"),
                ("music/", "Audio files"),
                ("replace/", "Replacement sets"),
                ("roads/", "World files"),
                ("surfaces/", "World files"),
                ("worlds/", "World files"),
                ("scenery/", "World files"),
                ("races/", "Race files"),
                ("lang/", "Interface files"),
                ("spoilers/", "Car parts"),
            ] {
                if let Some(name) = path.strip_prefix(folder) {
                    self.add(kind, name);
                }
            }
            return;
        };
        let root = file.split('/').next().unwrap_or_default();
        match root {
            "cars" => {
                let car = file.split('/').nth(1).unwrap_or_default();
                self.add("Cars", car);
                self.police |= car.starts_with("cop");
                self.traffic |= car.starts_with("traf") || car.starts_with("semi") || car.starts_with("trailer");
                self.geometry |= file.ends_with("geometry.bin");
            }
            "sound" | "music" => self.add("Audio files", file),
            "movies" | "frontend" => self.add("Interface files", file),
            "tracks" | "world" | "surfaces" => self.add("World files", file),
            "races" | "racebin" => self.add("Race files", file),
            "nitrous" | "tiresmoke" | "rainsplash" | "sparks" | "wetroad" | "skidmarks" | "xenon" => {
                self.add("Effect files", file)
            }
            _ => {}
        }
        if file.ends_with(".dds") || file.ends_with("/textures.bin") || file.ends_with("/vinyls.bin") {
            self.add("Texture files", file);
        }
        self.traffic |= file.starts_with("global/traffic");
    }

    fn infer(&self, hint: &str) -> Category {
        let has = |k: &str| self.groups.contains_key(k);
        let word = |s: &str| hint.split(|c: char| !c.is_ascii_alphanumeric()).any(|part| part == s);
        match () {
            _ if !self.geometry && !word("traffic") && (word("texture") || word("textures") || word("vinyls")) => {
                Category::Textures
            }
            _ if self.police => Category::Police,
            _ if self.traffic || word("traffic") => Category::Traffic,
            _ if has("Replacement sets") || has("World files") => Category::World,
            _ if has("Effect files") || word("rain") || word("lighting") => Category::Effects,
            _ if self.geometry || has("Car parts") => Category::Cars,
            _ if has("Texture files") => Category::Textures,
            _ if has("Cars") => Category::Cars,
            _ if has("Audio files") => Category::Sound,
            _ if has("Interface files") => Category::Interface,
            _ if has("Race files") => Category::Gameplay,
            _ => Category::Other,
        }
    }
}

/// Bounded local thumbnail shared by the game and launcher.
pub fn preview(path: &Path) -> Option<image::RgbaImage> {
    const PICTURE: u32 = 1280;
    if path.metadata().ok()?.len() > 32 * 1024 * 1024 {
        return None;
    }
    let mut reader = image::ImageReader::open(path).ok()?.with_guessed_format().ok()?;
    let mut limits = image::Limits::default();
    (limits.max_image_width, limits.max_image_height) = (Some(8192), Some(8192));
    limits.max_alloc = Some(96 * 1024 * 1024);
    reader.limits(limits);
    let picture = reader.decode().ok()?;
    let picture =
        if picture.width().max(picture.height()) > PICTURE { picture.thumbnail(PICTURE, PICTURE) } else { picture };
    Some(picture.to_rgba8())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;

    #[test]
    fn folders_and_roles_precede_hints_and_explicit_categories_win() {
        for (file, expected) in [
            ("files/cars/trafcab/geometry.bin", Category::Traffic),
            ("files/cars/copcar/geometry.bin", Category::Police),
            ("files/cars/tuner/textures.bin", Category::Textures),
            ("files/cars/sport/geometry.bin", Category::Cars),
            ("replace/trees.toml", Category::World),
            ("files/sound/bank.bin", Category::Sound),
            ("files/races/a.bin", Category::Gameplay),
            ("files/movies/a.vp6", Category::Interface),
            ("files/wetroad/a.toml", Category::Effects),
        ] {
            let mut inv = Inventory::default();
            inv.track(file);
            assert_eq!(inv.infer(""), expected);
        }
        let mut mixed = Inventory::default();
        mixed.track("files/cars/copcar/textures.bin");
        mixed.track("files/cars/sport/textures.bin");
        assert_eq!(mixed.infer("car texture pack"), Category::Textures);
        let table = toml::from_str("[manager]\ncategory='other'\nhomepage='file:///bad'\n[career]\n").unwrap();
        let details = Details::read(Path::new(""), &table, None);
        assert!(details.homepage.is_none());
        let row = Row { details: Arc::new(details), ..Row::default() };
        assert_eq!(row.category(), Category::Other);
        assert_eq!(Category::choices([&row].into_iter()).len(), 2);
    }

    #[test]
    fn switches_and_problems_are_separate_from_running_state() {
        let changes = super::super::changes::Changes::default();
        let mut row = Row { enabled: true, ..Row::default() };
        assert!(Filter::On.accepts(&row, &changes));
        assert!(Filter::Restart.accepts(&row, &changes));
        assert!(!Filter::Problems.accepts(&row, &changes));
        row.reason = Some("missing".into());
        assert!(Filter::Problems.accepts(&row, &changes));
        row.enabled = false;
        assert!(Filter::Off.accepts(&row, &changes));
        assert!(!Filter::Problems.accepts(&row, &changes));
    }
}
