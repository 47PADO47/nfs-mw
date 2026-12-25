//! The graphics settings on the launcher's second page: the ones that cost or win the most speed, or depend on the screen and the
//! graphics card. This list is all there is to change when the game's own menu gets another set: the launcher draws what it finds here,
//! and a test of the game reads every value back and checks what the game does when the file is silent.

use super::setting::{Choice, Needs, ON_OFF, PLAIN, Setting, choice};

/// Settings that stand together under one name.
pub struct Group {
    pub name: &'static str,
    /// Which of the two columns it is in.
    pub column: usize,
    /// Only when the player allows ray tracing.
    pub ray_tracing: bool,
    pub settings: &'static [Setting],
}

const SMART: &[&str] = &["dlss", "fsr3"];
const SIMPLE: &[&str] = &["bilinear", "fsr1"];

pub const GROUPS: &[Group] = &[
    Group {
        name: "Sharpness and speed",
        column: 0,
        ray_tracing: false,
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
                usual: 1,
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
                usual: 1,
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
                usual: 1,
                ..PLAIN
            },
        ],
    },
    Group {
        name: "Screen and card",
        column: 0,
        ray_tracing: false,
        settings: &[
            Setting {
                key: "appearance.display.mode",
                label: "HDR",
                help: "Automatic uses it when Windows has HDR on for your screen.",
                choices: &[choice("off", "Off"), choice("auto", "Automatic"), choice("on", "On")],
                usual: 1,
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
        name: "Detail",
        column: 1,
        ray_tracing: false,
        settings: &[
            Setting {
                key: "detail.world",
                label: "World",
                help: "How much of the city is there, and how sharp it is.",
                choices: &[
                    choice("low", "Low"),
                    choice("medium", "Medium"),
                    choice("high", "High"),
                    choice("maximum", "Maximum"),
                ],
                usual: 3,
                ..PLAIN
            },
            Setting {
                key: "detail.car",
                label: "Cars",
                help: "Highest never swaps a car for a simpler one.",
                choices: &[choice("low", "Low"), choice("high", "High"), choice("highest", "Highest")],
                usual: 2,
                ..PLAIN
            },
            Setting {
                key: "detail.geometry_range",
                label: "Detailed scenery",
                help: "How far away the full models stay.",
                choices: &[choice("1x", "1x"), choice("1.5x", "1.5x"), choice("2x", "2x")],
                usual: 0,
                ..PLAIN
            },
            Setting {
                key: "detail.visibility_range",
                label: "Small things",
                help: "How far away small things are drawn.",
                choices: &[choice("1x", "1x"), choice("1.5x", "1.5x"), choice("2x", "2x")],
                usual: 0,
                ..PLAIN
            },
            Setting {
                key: "texture_filtering",
                label: "Sharp roads and walls",
                help: "For what you see at an angle.",
                choices: &[
                    choice("trilinear", "Soft"),
                    choice("anisotropic-8x", "8x"),
                    choice("anisotropic-16x", "16x"),
                ],
                usual: 1,
                ..PLAIN
            },
            Setting {
                key: "reflections",
                label: "Reflections in cars",
                help: "The street around the car, in its paint.",
                choices: &[
                    choice("off", "Off"),
                    choice("low", "Low"),
                    choice("medium", "Medium"),
                    choice("high", "High"),
                ],
                usual: 2,
                ..PLAIN
            },
            Setting {
                key: "road_reflections",
                label: "Reflections in wet roads",
                help: "The street in a wet road.",
                choices: &[choice("off", "Off"), choice("vehicles", "On")],
                usual: 1,
                ..PLAIN
            },
            Setting {
                key: "ao",
                label: "Shade in corners",
                help: "Soft shade under cars and where walls meet.",
                choices: &[
                    choice("off", "Off"),
                    choice("low", "Low"),
                    choice("medium", "Medium"),
                    choice("high", "High"),
                ],
                ..PLAIN
            },
            Setting {
                key: "appearance.lighting.sun_shadows",
                label: "Sun shadows",
                help: "The city and the cars cast real shadows. One of the costliest settings.",
                // The game's own menu sets both keys too.
                choices: &[
                    Choice { also: &[("shadows", "off")], ..choice("false", "Off") },
                    Choice { also: &[("shadows", "high")], ..choice("true", "On") },
                ],
                switch: true,
                ..PLAIN
            },
            Setting {
                key: "smoke_quality",
                label: "Tyre smoke",
                help: "",
                choices: &[choice("standard", "Standard"), choice("high", "High")],
                usual: 0,
                ..PLAIN
            },
            Setting {
                key: "motion_blur",
                label: "Motion blur",
                help: "Blurs the edges of the picture at speed.",
                choices: ON_OFF,
                usual: 1,
                switch: true,
                ..PLAIN
            },
        ],
    },
    Group {
        name: "Ray tracing",
        column: 1,
        ray_tracing: true,
        settings: &[
            Setting {
                key: "appearance.lighting.ray_car_reflections",
                label: "Traced reflections in cars",
                help: "",
                choices: ON_OFF,
                switch: true,
                ..PLAIN
            },
            Setting {
                key: "appearance.lighting.ray_road_reflections",
                label: "Traced reflections in wet roads",
                help: "",
                choices: ON_OFF,
                usual: 1,
                switch: true,
                ..PLAIN
            },
            Setting {
                key: "appearance.lighting.ray_sun_shadows",
                label: "Traced sun shadows",
                help: "Softer and more exact, and heavy.",
                choices: ON_OFF,
                switch: true,
                needs: Some(Needs {
                    key: "appearance.lighting.sun_shadows",
                    values: &["true"],
                    told: "Needs sun shadows.",
                }),
                ..PLAIN
            },
        ],
    },
];

pub fn settings() -> impl Iterator<Item = &'static Setting> {
    GROUPS.iter().flat_map(|group| group.settings)
}
