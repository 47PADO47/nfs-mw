//! The graphics settings on the launcher's second page: the ones that cost or win the most speed, or depend on the screen and the
//! graphics card. The launcher draws what it finds here, and a test of the game reads every value back. The quality choices and ray
//! tracing are in [`super::quality`].

use toml::Table;

use super::setting::{Choice, Needs, ON_OFF, PLAIN, Setting, choice};

/// Settings that stand together under one name.
pub struct Group {
    pub name: &'static str,
    /// Which of the two columns it is in.
    pub column: usize,
    pub settings: &'static [Setting],
}

const SMART: &[&str] = &["auto", "dlss", "fsr3", "fsr4"];
const SIMPLE: &[&str] = &["auto", "bilinear", "fsr1"];

pub const GROUPS: &[Group] = &[
    Group {
        name: "Sharpness and speed",
        column: 0,
        settings: &[
            Setting {
                key: "upscaler",
                label: "Upscaler",
                help: "Draws fewer pixels and fills in the rest. Auto takes DLSS on an NVIDIA RTX card, FSR 4 on a recent Radeon under DirectX 12, and FSR 3 on most others. Choosing FSR 4 uses DirectX 12.",
                choices: &[
                    choice("auto", "Auto"),
                    choice("bilinear", "None"),
                    choice("fsr1", "FSR 1"),
                    choice("fsr3", "FSR 3"),
                    choice("fsr4", "FSR 4"),
                    choice("dlss", "DLSS"),
                ],
                ..PLAIN
            },
            Setting {
                key: "upscale_quality",
                label: "Upscale quality",
                help: "Auto takes Balanced at 4K, Quality at 1440p and Native at 1080p. Native is the sharpest, Performance the fastest that still looks good at 4K.",
                choices: &[
                    choice("by-resolution", "Auto"),
                    choice("native", "Native"),
                    choice("quality", "Quality"),
                    choice("balanced", "Balanced"),
                    choice("performance", "Performance"),
                    choice("ultra_performance", "Ultra performance"),
                ],
                needs: Some(Needs { key: "upscaler", values: SMART, told: "" }),
                ..PLAIN
            },
            Setting {
                key: "post_aa",
                label: "Anti-aliasing",
                help: "SMAA is the better one. DLSS, FSR 3 and FSR 4 do this themselves.",
                choices: &[choice("off", "Off"), choice("fxaa", "FXAA"), choice("smaa", "SMAA")],
                needs: Some(Needs { key: "upscaler", values: SIMPLE, told: "" }),
                ..PLAIN
            },
            Setting {
                key: "frame_generation",
                label: "Frame generation",
                help: "Puts made-up frames between the real ones. For NVIDIA RTX 40 and 50 cards, together with DLSS or FSR 3.",
                choices: &[choice("off", "Off"), choice("2x", "2x"), choice("3x", "3x"), choice("4x", "4x")],
                needs: Some(Needs { key: "vsync", values: &["false"], told: "Needs vertical sync off." }),
                ..PLAIN
            },
            Setting {
                key: "reflex",
                label: "NVIDIA Reflex",
                help: "The car answers the controls sooner. Always on with frame generation.",
                choices: &[choice("off", "Off"), choice("on", "On"), choice("boost", "Boost")],
                ..PLAIN
            },
        ],
    },
    Group {
        name: "Screen and card",
        column: 0,
        settings: &[
            Setting {
                key: "appearance.display.mode",
                label: "HDR",
                help: "Automatic uses it when Windows has HDR on for your screen.",
                choices: &[choice("off", "Off"), choice("auto", "Automatic"), choice("on", "On")],
                ..PLAIN
            },
            Setting {
                key: "backend",
                label: "Graphics API",
                help: "Try another one when the game does not start or the picture is wrong.",
                choices: &[choice("auto", "Automatic"), choice("vulkan", "Vulkan"), choice("dx12", "DirectX 12")],
                ..PLAIN
            },
        ],
    },
    Group {
        name: "Effects",
        column: 1,
        settings: &[
            Setting {
                key: "smoke_quality",
                label: "Tire smoke",
                help: "",
                choices: &[choice("standard", "Standard"), choice("high", "High")],
                ..PLAIN
            },
            Setting {
                key: "motion_blur",
                label: "Motion blur",
                help: "Blurs the edges of the picture at speed.",
                choices: ON_OFF,
                switch: true,
                ..PLAIN
            },
        ],
    },
];

pub fn settings() -> impl Iterator<Item = &'static Setting> {
    GROUPS.iter().flat_map(|group| group.settings)
}

/// The file beside the config file in which the game says what it took for the upscaling settings on Auto: only a running game knows
/// what the graphics card can do and how big the picture is.
pub const TOOK: &str = "auto-upscaling.toml";

/// The label of a choice. Auto says what the game took the last time it ran, such as "Auto (DLSS)".
pub fn label(setting: &Setting, choice: &Choice, took: &Table) -> String {
    let told = |key: &str| took.get(key)?.as_str();
    let name = || {
        let value = told(setting.key)?;
        match (setting.key, value) {
            ("upscaler", "off") => Some("None"),
            ("upscale_quality", "native") if told("upscaler") == Some("dlss") => Some("DLAA"),
            _ => setting.choices.iter().find(|choice| choice.value == value).map(|choice| choice.label),
        }
    };
    match choice.label == "Auto" {
        true => name().map_or_else(|| choice.label.to_owned(), |name| format!("{} ({name})", choice.label)),
        false => choice.label.to_owned(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn auto_says_what_the_game_took() {
        let first = |key: &str, took: &str| {
            let setting = Setting::with_key(key).unwrap();
            label(setting, &setting.choices[0], &took.parse().unwrap())
        };
        let took = "upscaler = \"dlss\"\nupscale_quality = \"native\"";
        assert_eq!(
            (first("upscaler", took), first("upscale_quality", took)),
            ("Auto (DLSS)".into(), "Auto (DLAA)".into())
        );
        assert_eq!(first("upscale_quality", "upscaler = \"fsr3\"\nupscale_quality = \"balanced\""), "Auto (Balanced)");
        assert_eq!(
            (first("upscaler", "upscaler = \"off\""), first("upscaler", "")),
            ("Auto (None)".into(), "Auto".into())
        );
    }
}
