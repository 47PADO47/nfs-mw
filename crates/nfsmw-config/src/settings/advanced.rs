//! The graphics settings on the launcher's second page: the ones that cost or win the most speed, or depend on the screen and the
//! graphics card. The launcher draws what it finds here, and a test of the game reads every value back. The quality choices and ray
//! tracing are in [`super::quality`].

use super::setting::{Needs, ON_OFF, PLAIN, Setting, choice};

/// Settings that stand together under one name.
pub struct Group {
    pub name: &'static str,
    /// Which of the two columns it is in.
    pub column: usize,
    pub settings: &'static [Setting],
}

const SMART: &[&str] = &["dlss", "fsr3"];
const SIMPLE: &[&str] = &["bilinear", "fsr1"];

pub const GROUPS: &[Group] = &[
    Group {
        name: "Sharpness and speed",
        column: 0,
        settings: &[
            Setting {
                key: "upscaler",
                label: "Upscaling",
                help: "Draws fewer pixels and fills in the rest. DLSS looks best and needs an NVIDIA RTX card; FSR 3 works on most cards.",
                choices: &[
                    choice("bilinear", "None"),
                    choice("fsr1", "FSR 1"),
                    choice("fsr3", "FSR 3"),
                    choice("dlss", "DLSS"),
                ],
                ..PLAIN
            },
            Setting {
                key: "upscale_quality",
                label: "Upscaling quality",
                help: "Native is the sharpest. Performance is the fastest that still looks good at 4K.",
                choices: &[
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
                label: "Smooth edges",
                help: "SMAA is the better one. DLSS and FSR 3 do this themselves.",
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
                label: "Graphics system",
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
                label: "Tyre smoke",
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
