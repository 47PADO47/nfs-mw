/// The pages of the menu.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Page {
    Play,
    Files,
    Settings,
    Mods,
    Updates,
    About,
}

impl Page {
    pub const ALL: [Self; 6] = [Self::Play, Self::Files, Self::Settings, Self::Mods, Self::Updates, Self::About];

    pub fn label(self) -> &'static str {
        match self {
            Page::Play => "Play",
            Page::Files => "Game files",
            Page::Settings => "Settings",
            Page::Mods => "Mods",
            Page::Updates => "Updates",
            Page::About => "About",
        }
    }

    pub fn title(self) -> String {
        use crate::i18n::t;

        match self {
            Self::Play => t!("play"),
            Self::Files => t!("game-files"),
            Self::Settings => t!("settings"),
            Self::Mods => t!("mods"),
            Self::Updates => t!("updates"),
            Self::About => t!("about"),
        }
    }

    pub fn named(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|page| page.label().to_lowercase().starts_with(&name.to_lowercase()))
    }

    pub(super) fn beside(self, by: isize) -> Self {
        let at = Self::ALL.iter().position(|page| *page == self).unwrap_or(0) as isize;
        Self::ALL[(at + by).rem_euclid(Self::ALL.len() as isize) as usize]
    }
}

/// The tabs of the Settings page.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum SettingsTab {
    #[default]
    General,
    Advanced,
    Files,
}

impl SettingsTab {
    pub const ALL: [Self; 3] = [Self::General, Self::Advanced, Self::Files];

    pub fn title(self) -> String {
        use crate::i18n::t;

        match self {
            Self::General => t!("settings-tab-general"),
            Self::Advanced => t!("advanced-graphics"),
            Self::Files => t!("settings-tab-files"),
        }
    }
}
