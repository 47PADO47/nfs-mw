//! Why an option cannot be changed now. The rule of a row is in one place (`Setting::missing`): the game's menu dims the
//! row by it and says the reason, and the graphics panel (F8) uses it for the same option.

use std::sync::atomic::{AtomicBool, Ordering};

use blackbox_gfx::Capabilities;
use blackbox_render::RaySession;

use crate::i18n::t;

/// What has to be there first.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Need {
    RayCard,
    Rays,
    RayReflections,
    RayShadows,
    ReconstructionCard,
    Dlss,
    TemporalUpscaler,
    SpatialUpscaler,
    Fsr,
    /// An upscaler that does not smooth the edges itself.
    PlainUpscaler,
    GenerationCard,
    /// Reflex or Anti-Lag 2.
    LowLatency,
    NoGeneration,
    NoVsync,
    OwnWindowSize,
    HdrScreen,
    Hdr,
    EnhancedStyle,
    DayAndNight,
    SunShadows,
    RoadMaterials,
    GlossyCars,
    CarReflections,
    MotionBlur,
    TreatmentWithStrength,
    /// Original or MW subtle.
    VisualTreatment,
    NoHdr,
    TireSmoke,
    SmokeColorMode,
    /// Something the row's own help already names.
    Other,
}

impl Need {
    /// The reason, for the player.
    pub fn text(self) -> String {
        match self {
            Self::RayCard => t!("options-needs-ray-card"),
            Self::Rays => t!("options-needs-rays"),
            Self::RayReflections => t!("options-needs-ray-reflections"),
            Self::RayShadows => t!("options-needs-ray-shadows"),
            Self::ReconstructionCard => t!("options-needs-reconstruction-card"),
            Self::Dlss => t!("options-needs-dlss"),
            Self::TemporalUpscaler => t!("options-needs-temporal-upscaler"),
            Self::SpatialUpscaler => t!("options-needs-spatial-upscaler"),
            Self::Fsr => t!("options-needs-fsr"),
            Self::PlainUpscaler => t!("options-needs-plain-upscaler"),
            Self::GenerationCard => t!("options-needs-generation-card"),
            Self::LowLatency => t!("options-needs-low-latency"),
            Self::NoGeneration => t!("options-needs-no-generation"),
            Self::NoVsync => t!("options-needs-no-vsync"),
            Self::OwnWindowSize => t!("options-needs-own-window-size"),
            Self::HdrScreen => t!("options-needs-hdr-screen"),
            Self::Hdr => t!("options-needs-hdr"),
            Self::EnhancedStyle => t!("options-needs-enhanced-style"),
            Self::DayAndNight => t!("options-needs-day-and-night"),
            Self::SunShadows => t!("options-needs-sun-shadows"),
            Self::RoadMaterials => t!("options-needs-road-materials"),
            Self::GlossyCars => t!("options-needs-glossy-cars"),
            Self::CarReflections => t!("options-needs-car-reflections"),
            Self::MotionBlur => t!("options-needs-motion-blur"),
            Self::TreatmentWithStrength => t!("options-needs-treatment-strength"),
            Self::VisualTreatment => t!("options-needs-visual-treatment"),
            Self::NoHdr => t!("options-needs-no-hdr"),
            Self::TireSmoke => t!("options-needs-tire-smoke"),
            Self::SmokeColorMode => t!("options-needs-smoke-color-mode"),
            Self::Other => String::new(),
        }
    }
}

/// `need`, unless it is there.
pub(super) fn unless(there: bool, need: Need) -> Option<Need> {
    (!there).then_some(need)
}

/// What runs now, as far as a row depends on it.
#[derive(Clone, Copy, Debug)]
pub struct Running {
    pub caps: Capabilities,
    pub rays: RaySession,
    /// The display the window is on can show HDR.
    pub hdr: bool,
    /// The picture goes out in HDR now.
    pub hdr_output: bool,
}

impl Running {
    pub fn now(caps: &Capabilities) -> Self {
        Self {
            caps: *caps,
            rays: blackbox_render::ray_session(),
            hdr: HDR.load(Ordering::Relaxed),
            hdr_output: HDR_OUTPUT.load(Ordering::Relaxed),
        }
    }
}

/// True until a renderer says otherwise: an unknown display holds no row back.
static HDR: AtomicBool = AtomicBool::new(true);
static HDR_OUTPUT: AtomicBool = AtomicBool::new(false);

/// Note whether the display the window is on can show HDR, and whether it does.
pub fn note_hdr(status: &blackbox_gfx::DisplayStatus) {
    HDR.store(status.supported, Ordering::Relaxed);
    HDR_OUTPUT.store(status.active, Ordering::Relaxed);
}
