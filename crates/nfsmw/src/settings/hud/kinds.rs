//! The named choices of the Custom HUD's tables: the preset, the map mode, the notification level and the palette.

/// A starting point for the HUD options. A preset fills only the options the player has not set
/// ([`HudPreset::layer`](super::HudPreset::layer)).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum HudPreset {
    /// What the original's HUD shows, when it shows it. The default.
    #[default]
    Original,
    /// Every extra on: telemetry, free-roam extras, world markers, every notification, and the fuller race and pursuit
    /// boards.
    Advanced,
}
names!(HudPreset, "original or advanced", [(Self::Original, "original"), (Self::Advanced, "advanced")]);

/// How the Custom HUD shows the road map. Its orientation is the `minimap` setting
/// ([`MinimapMode`](crate::settings::MinimapMode)), not a choice of its own.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum MapMode {
    /// No map.
    Off,
    /// A minimap in the bottom left corner. The default.
    #[default]
    Compact,
    /// The road lines straight on the world at the top centre of the screen. The name is kept from when the map was in
    /// the middle of the view.
    Centered,
    /// The centred map, larger (still at the top).
    Expanded,
}
names!(
    MapMode,
    "off, compact, centered or expanded",
    [(Self::Off, "off"), (Self::Compact, "compact"), (Self::Centered, "centered"), (Self::Expanded, "expanded")]
);

/// Which notifications the Custom HUD shows on top of what the original tells. A traffic offence is always told, since the
/// original tells it too.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum NotificationLevel {
    /// Every notification.
    All,
    /// Only the important ones.
    Important,
    /// None. The default.
    #[default]
    Off,
}
names!(
    NotificationLevel,
    "all, important or off",
    [(Self::All, "all"), (Self::Important, "important"), (Self::Off, "off")]
);

/// The colour palette of the Custom HUD, for colour vision deficiencies. Every state also reads without colour.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum HudPalette {
    /// The theme's own colours. The default.
    #[default]
    Default,
    /// Colours that stay apart for red-green deficiency.
    Deuteranopia,
    /// Colours that stay apart for blue-yellow deficiency.
    Tritanopia,
}
names!(
    HudPalette,
    "default, deuteranopia or tritanopia",
    [(Self::Default, "default"), (Self::Deuteranopia, "deuteranopia"), (Self::Tritanopia, "tritanopia")]
);
