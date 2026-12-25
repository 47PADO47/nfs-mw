//! The settings that matter before the first start, each with the few values that make sense to someone who has not seen the game run
//! yet. The launcher shows them, and a test of the game reads every value back.

use super::setting::{PLAIN, Setting, choice};

/// What the launcher shows, in this order.
pub const SETTINGS: [Setting; 6] = [
    Setting {
        key: "window_mode",
        label: "Window",
        help: "Borderless fills the screen and lets you switch to other programs at once.",
        choices: &[
            choice("windowed", "In a window"),
            choice("borderless", "Borderless"),
            choice("exclusive", "Full screen"),
        ],
        ..PLAIN
    },
    Setting {
        key: "resolution",
        label: "Resolution",
        help: "Native is the size of your screen.",
        choices: &[
            choice("native", "Native"),
            choice("1280x720", "720p"),
            choice("1920x1080", "1080p"),
            choice("2560x1440", "1440p"),
            choice("3840x2160", "4K"),
        ],
        ..PLAIN
    },
    Setting {
        key: "graphics_preset",
        label: "Graphics",
        help: "Low is for laptops and older cards. Fine-tune it later in the game: F8, or Options.",
        choices: &[
            choice("custom", "As set in the game"),
            choice("low", "Low"),
            choice("medium", "Medium"),
            choice("high", "High"),
        ],
        ..PLAIN
    },
    Setting {
        key: "max_fps",
        label: "Frame limit",
        help: "A limit keeps the graphics card cooler and quieter.",
        choices: &[
            choice("unlocked", "None"),
            choice("60", "60"),
            choice("120", "120"),
            choice("144", "144"),
            choice("240", "240"),
        ],
        ..PLAIN
    },
    Setting {
        key: "vsync",
        label: "Vertical sync",
        help: "On stops the picture from tearing. Off answers the controls a little faster.",
        choices: &[choice("true", "On"), choice("false", "Off")],
        switch: true,
        ..PLAIN
    },
    Setting {
        key: "boot_to_menu",
        label: "Start with",
        help: "The films and title screen the game opens with, or the main menu at once.",
        choices: &[choice("false", "The intro"), choice("true", "The main menu")],
        switch: true,
        ..PLAIN
    },
];
