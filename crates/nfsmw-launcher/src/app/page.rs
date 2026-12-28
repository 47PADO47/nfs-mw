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

    pub fn named(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|page| page.label().to_lowercase().starts_with(&name.to_lowercase()))
    }

    pub(super) fn beside(self, by: isize) -> Self {
        let at = Self::ALL.iter().position(|page| *page == self).unwrap_or(0) as isize;
        Self::ALL[(at + by).rem_euclid(Self::ALL.len() as isize) as usize]
    }
}
