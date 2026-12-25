//! How the player likes the developer tools: what the overlays show and where, and how large the panels are. It is kept in
//! `devtools.toml` beside the game's config, so it needs no setting of its own.

use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};

/// A corner of the screen.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub(crate) enum Corner {
    #[default]
    TopLeft,
    TopRight,
    BottomLeft,
    BottomRight,
}

impl Corner {
    pub(crate) const ALL: [Self; 4] = [Self::TopLeft, Self::TopRight, Self::BottomLeft, Self::BottomRight];

    pub(crate) fn name(self) -> &'static str {
        match self {
            Self::TopLeft => "Top left",
            Self::TopRight => "Top right",
            Self::BottomLeft => "Bottom left",
            Self::BottomRight => "Bottom right",
        }
    }

    /// Where the thing in this corner hangs from.
    pub(crate) fn anchor(self) -> egui::Align2 {
        match self {
            Self::TopLeft => egui::Align2::LEFT_TOP,
            Self::TopRight => egui::Align2::RIGHT_TOP,
            Self::BottomLeft => egui::Align2::LEFT_BOTTOM,
            Self::BottomRight => egui::Align2::RIGHT_BOTTOM,
        }
    }
}

/// What the shot line says (`shot.rs`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct ShotFields {
    pub camera: bool,
    pub car: bool,
    pub place: bool,
    pub weather: bool,
    /// The district and the speed: to read, not to go back to.
    pub extras: bool,
}

impl Default for ShotFields {
    fn default() -> Self {
        Self { camera: true, car: true, place: true, weather: true, extras: false }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct Prefs {
    pub metrics_corner: Corner,
    /// The shot line is on screen.
    pub shot: bool,
    /// It stays when the interface is hidden for a screenshot.
    pub shot_when_hidden: bool,
    pub shot_corner: Corner,
    pub shot_fields: ShotFields,
    /// The size of the panels and overlays; 1 follows the height of the picture.
    pub scale: f32,
    /// The width the docked panel was dragged to.
    pub panel_width: Option<f32>,
    /// The graphics panel lists the pages with every single value.
    pub graphics_developer: bool,
}

impl Default for Prefs {
    fn default() -> Self {
        Self {
            metrics_corner: Corner::TopLeft,
            shot: false,
            shot_when_hidden: true,
            shot_corner: Corner::BottomLeft,
            shot_fields: ShotFields::default(),
            scale: 1.0,
            panel_width: None,
            graphics_developer: false,
        }
    }
}

/// The sizes the panels may have.
pub(crate) const SCALES: std::ops::RangeInclusive<f32> = 0.6..=2.0;

impl Prefs {
    /// The kept preferences, or the defaults when there are none or the file cannot be read.
    pub(crate) fn load() -> Self {
        path().and_then(|path| read(&path)).unwrap_or_else(|error| {
            log::debug!("developer tools preferences: {error:#}");
            Self::default()
        })
    }

    pub(crate) fn save(&self) -> Result<()> {
        write(&path()?, self)
    }

    /// How many times larger than its window's own scale the interface is drawn, for a picture of `height` points: panels made
    /// for 1200 points stay as large on a 4K screen without a desktop scale.
    pub(crate) fn zoom(&self, height: f32) -> f32 {
        let follow = ((height / 1200.0) * 4.0).round() / 4.0;
        follow.clamp(1.0, 4.0) * self.scale.clamp(*SCALES.start(), *SCALES.end())
    }
}

fn path() -> Result<PathBuf> {
    let config = crate::settings::Settings::config_path().context("no per-user config folder")?;
    Ok(config.with_file_name("devtools.toml"))
}

fn read(path: &Path) -> Result<Prefs> {
    match std::fs::read_to_string(path) {
        Ok(text) => toml::from_str(&text).context("devtools.toml is not valid"),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(Prefs::default()),
        Err(error) => Err(error.into()),
    }
}

fn write(path: &Path, prefs: &Prefs) -> Result<()> {
    if let Some(folder) = path.parent() {
        std::fs::create_dir_all(folder)?;
    }
    let staged = path.with_extension("toml.tmp");
    std::fs::write(&staged, toml::to_string(prefs)?)?;
    std::fs::rename(&staged, path).context("replacing devtools.toml")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn preferences_come_back_as_they_were_written() {
        let folder = std::env::temp_dir().join(format!("devtools-prefs-{}", std::process::id()));
        let path = folder.join("devtools.toml");
        assert_eq!(read(&path).unwrap(), Prefs::default(), "no file yet");
        let kept = Prefs { shot: true, shot_corner: Corner::TopRight, panel_width: Some(700.0), ..Prefs::default() };
        write(&path, &kept).unwrap();
        assert_eq!(read(&path).unwrap(), kept);
        std::fs::write(&path, "shot = true").unwrap();
        assert_eq!(read(&path).unwrap(), Prefs { shot: true, ..Prefs::default() }, "missing fields are defaults");
        std::fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn the_panels_grow_with_the_picture_but_never_shrink_below_their_own_size() {
        let zoom = |height| Prefs::default().zoom(height);
        assert_eq!(zoom(720.0), 1.0);
        assert_eq!(zoom(1080.0), 1.0);
        assert_eq!(zoom(1440.0), 1.25);
        assert_eq!(zoom(2160.0), 1.75);
        assert_eq!(Prefs { scale: 0.8, ..Prefs::default() }.zoom(1080.0), 0.8);
    }
}
