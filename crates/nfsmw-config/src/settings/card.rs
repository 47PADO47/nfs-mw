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
                ("AMD Anti-Lag 2", "The car answers the controls sooner. Turning it on takes DirectX 12.")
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

/// What a setting does with the rest of the file, where that is not what the file says: Anti-Lag 2 is on in a new
/// profile, as Reflex is, but does nothing without DirectX 12.
pub fn in_effect(table: &Table, key: &str, card: Card) -> Option<&'static str> {
    (card == Card::Radeon && key == "reflex" && !is(table, "backend", "dx12")).then_some("off")
}

/// After the player changed `key`: FSR 4 and Anti-Lag 2 run under DirectX 12 only, so choosing one takes that API along.
/// Choosing another API leaves the upscaler to the game again.
pub fn settle(table: &mut Table, key: &str, card: Card) {
    if is(table, "backend", "dx12") {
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

/// Whether the file asks for FSR 4 and leaves the API on automatic, which is Vulkan: FSR 3 would run instead. A file that
/// was not written by this page can say that.
pub fn wants_directx(table: &Table, card: Card) -> bool {
    card != Card::Rtx && is(table, "upscaler", "fsr4") && is(table, "backend", "auto")
}

pub fn take_directx(table: &mut Table) {
    set(table, "backend", "dx12");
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
    fn fsr_4_takes_directx_12_and_another_api_drops_fsr_4() {
        let mut table = Table::new();
        choose(&mut table, "upscaler", "fsr4");
        assert!(is(&table, "backend", "dx12"));
        choose(&mut table, "backend", "vulkan");
        assert!(is(&table, "upscaler", "auto"));
        choose(&mut table, "upscaler", "fsr3");
        assert!(is(&table, "backend", "vulkan"));
    }

    #[test]
    fn anti_lag_takes_directx_12_when_it_is_chosen_and_not_by_being_the_default() {
        let mut table = Table::new();
        assert!(is(&table, "reflex", "on"), "a new profile has it on");
        assert!(!wants_directx(&table, Card::Radeon), "nobody asked for DirectX 12");
        assert_eq!(in_effect(&table, "reflex", Card::Radeon), Some("off"));
        assert_eq!(in_effect(&table, "reflex", Card::Rtx), None);
        choose(&mut table, "reflex", "on");
        assert!(is(&table, "backend", "dx12"));
        assert_eq!(in_effect(&table, "reflex", Card::Radeon), None);
        choose(&mut table, "backend", "vulkan");
        assert!(is(&table, "reflex", "on"), "the choice is kept for the next time");
    }

    #[test]
    fn a_file_with_fsr_4_on_automatic_is_given_directx_12_unless_the_card_has_dlss() {
        let mut table = Table::new();
        table.insert("upscaler".into(), "fsr4".into());
        assert!(wants_directx(&table, Card::Radeon) && !wants_directx(&table, Card::Rtx));
        take_directx(&mut table);
        assert!(is(&table, "backend", "dx12") && !wants_directx(&table, Card::Radeon));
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
