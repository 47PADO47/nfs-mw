//! What a tool offers for the graphics card it found, and the settings that only work together.

use toml::Table;

use super::setting::Setting;

/// The kind of graphics card, as far as a tool outside the game can tell.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Card {
    Radeon,
    Rtx,
    /// Another one, or none was found: everything is offered.
    #[default]
    Unsure,
}

impl Card {
    /// The frame generation of this game needs an NVIDIA card.
    pub fn has_setting(self, key: &str) -> bool {
        self != Self::Radeon || key != "frame_generation"
    }

    /// DLSS needs an RTX card and FSR 4 a Radeon.
    pub fn has_choice(self, key: &str, value: &str) -> bool {
        match (self, key) {
            (Self::Radeon, "upscaler") => value != "dlss",
            (Self::Rtx, "upscaler") => value != "fsr4",
            // Anti-Lag 2 has no boost mode.
            (Self::Radeon, "reflex") => value != "boost",
            _ => true,
        }
    }

    /// The name and the help of a setting where the card has its own words for them.
    pub fn words(self, setting: &Setting) -> (&'static str, &'static str) {
        match (self, setting.key) {
            (Self::Radeon, "reflex") => {
                ("AMD Anti-Lag 2", "The car answers the controls sooner. Needs DirectX 12; Automatic picks it for you.")
            }
            _ => (setting.label, setting.help),
        }
    }
}

fn now(table: &Table, key: &str) -> Option<String> {
    Setting::with_key(key)?.read(table)
}

fn set(table: &mut Table, key: &str, value: &str) {
    let found = Setting::with_key(key).and_then(|setting| {
        setting.choices.iter().find(|choice| choice.value == value).map(|choice| (setting, choice))
    });
    if let Some((setting, choice)) = found {
        setting.put(table, choice);
    }
}

fn is(table: &Table, key: &str, value: &str) -> bool {
    now(table, key).as_deref() == Some(value)
}

fn explicit(table: &Table, key: &str) -> bool {
    Setting::with_key(key).is_some_and(|setting| setting.is_there(table))
}

/// Whether Anti-Lag 2 was explicitly enabled for a Radeon, rather than inherited from the new-profile `reflex = "on"` default.
fn anti_lag_wanted(table: &Table, card: Card) -> bool {
    card == Card::Radeon && explicit(table, "reflex") && !is(table, "reflex", "off")
}

/// What a setting does with the rest of the file, where that is not what the file says: Anti-Lag 2 is on in a new
/// profile, as Reflex is, but stays off until the player uses DirectX 12 or turns it on explicitly under Automatic.
pub fn in_effect(table: &Table, key: &str, card: Card) -> Option<&'static str> {
    if card != Card::Radeon || key != "reflex" {
        return None;
    }
    let active = is(table, "backend", "dx12") || (is(table, "backend", "auto") && anti_lag_wanted(table, card));
    (!active).then_some("off")
}

/// After the player changed `key`: FSR 4 and Anti-Lag 2 run under DirectX 12 only. Under Automatic the launcher starts
/// the game with DirectX 12 without overwriting the API choice; from an explicit other API such as Vulkan, choosing one
/// switches the API to DirectX 12. Choosing Vulkan afterwards leaves the upscaler to the game again.
pub fn settle(table: &mut Table, key: &str, card: Card) {
    if is(table, "backend", "dx12") || is(table, "backend", "auto") {
        return;
    }
    match key {
        "upscaler" if is(table, "upscaler", "fsr4") => set(table, "backend", "dx12"),
        "reflex" if card == Card::Radeon && !is(table, "reflex", "off") => set(table, "backend", "dx12"),
        "backend" if is(table, "upscaler", "fsr4") => set(table, "upscaler", "auto"),
        _ => {}
    }
}

/// Hardware ray tracing can share either Vulkan or DX12. Leave an automatic API to the renderer.
pub fn settle_rays(table: &mut Table, enabled: bool) {
    if enabled && is(table, "backend", "gl") {
        set(table, "backend", "auto");
    }
}

/// Whether the game should be launched under DirectX 12 while keeping `backend = "auto"` in the config file:
/// Automatic in the renderer defaults to Vulkan, while FSR 4 and explicit AMD Anti-Lag 2 require DirectX 12.
pub fn wants_directx(table: &Table, card: Card) -> bool {
    if !is(table, "backend", "auto") || card == Card::Rtx {
        return false;
    }
    is(table, "upscaler", "fsr4") || anti_lag_wanted(table, card)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn choose(table: &mut Table, key: &str, value: &str) {
        set(table, key, value);
        settle(table, key, Card::Radeon);
    }

    #[test]
    fn a_radeon_is_not_offered_what_needs_nvidia() {
        assert!(Card::Radeon.has_setting("reflex") && !Card::Radeon.has_setting("frame_generation"));
        assert!(!Card::Radeon.has_choice("reflex", "boost") && Card::Rtx.has_choice("reflex", "boost"));
        assert_eq!(Card::Radeon.words(Setting::with_key("reflex").unwrap()).0, "AMD Anti-Lag 2");
        assert!(!Card::Radeon.has_choice("upscaler", "dlss") && Card::Radeon.has_choice("upscaler", "fsr4"));
        assert!(Card::Rtx.has_setting("reflex") && !Card::Rtx.has_choice("upscaler", "fsr4"));
        assert!(Card::Unsure.has_setting("reflex") && Card::Unsure.has_choice("upscaler", "dlss"));
    }

    #[test]
    fn fsr_4_keeps_automatic_and_only_switches_an_explicit_vulkan_api() {
        let mut table = Table::new();
        choose(&mut table, "upscaler", "fsr4");
        assert!(is(&table, "backend", "auto"), "Automatic stays Automatic");
        assert!(wants_directx(&table, Card::Radeon) && !wants_directx(&table, Card::Rtx));
        choose(&mut table, "backend", "vulkan");
        assert!(is(&table, "upscaler", "auto"));
        assert!(!wants_directx(&table, Card::Radeon));
        choose(&mut table, "upscaler", "fsr4");
        assert!(is(&table, "backend", "dx12"), "explicit Vulkan switches to DirectX 12");
        assert!(!wants_directx(&table, Card::Radeon), "already explicit DirectX 12");
        choose(&mut table, "backend", "auto");
        assert!(is(&table, "upscaler", "fsr4"), "returning to Automatic keeps FSR 4");
        assert!(wants_directx(&table, Card::Radeon));
        choose(&mut table, "backend", "vulkan");
        choose(&mut table, "upscaler", "fsr3");
        assert!(is(&table, "backend", "vulkan"));
    }

    #[test]
    fn anti_lag_keeps_automatic_when_chosen_and_switches_explicit_vulkan() {
        let mut table = Table::new();
        assert!(is(&table, "reflex", "on"), "a new profile has it on");
        assert!(!wants_directx(&table, Card::Radeon), "nobody asked for DirectX 12");
        assert_eq!(in_effect(&table, "reflex", Card::Radeon), Some("off"));
        assert_eq!(in_effect(&table, "reflex", Card::Rtx), None);

        choose(&mut table, "reflex", "on");
        assert!(is(&table, "backend", "auto"), "Automatic stays Automatic");
        assert_eq!(in_effect(&table, "reflex", Card::Radeon), None);
        assert!(wants_directx(&table, Card::Radeon) && !wants_directx(&table, Card::Rtx));

        choose(&mut table, "reflex", "off");
        assert!(is(&table, "backend", "auto"));
        assert!(!wants_directx(&table, Card::Radeon));

        choose(&mut table, "backend", "vulkan");
        choose(&mut table, "reflex", "on");
        assert!(is(&table, "backend", "dx12"), "explicit Vulkan switches to DirectX 12");
        assert_eq!(in_effect(&table, "reflex", Card::Radeon), None);
        assert!(!wants_directx(&table, Card::Radeon));

        choose(&mut table, "backend", "vulkan");
        assert!(is(&table, "reflex", "on"), "the choice is kept for the next time");
        assert_eq!(in_effect(&table, "reflex", Card::Radeon), Some("off"));
        assert!(!wants_directx(&table, Card::Radeon));

        choose(&mut table, "backend", "auto");
        assert_eq!(in_effect(&table, "reflex", Card::Radeon), None);
        assert!(wants_directx(&table, Card::Radeon));
    }

    #[test]
    fn ray_tracing_keeps_both_supported_apis_and_leaves_opengl_only_when_enabled() {
        for api in ["auto", "vulkan", "dx12", "gl"] {
            // The launcher does not offer OpenGL, but a file can name it.
            let mut table = Table::new();
            table.insert("backend".into(), api.into());
            settle_rays(&mut table, false);
            assert!(is(&table, "backend", api));
            settle_rays(&mut table, true);
            assert!(is(&table, "backend", if api == "gl" { "auto" } else { api }));
        }
    }
}
