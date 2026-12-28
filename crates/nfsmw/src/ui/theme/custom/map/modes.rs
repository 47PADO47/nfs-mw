//! The map's modes (`docs/specs/custom-hud-map-impl.md`): what each draws, how one turns into the next, and the keys
//! that change them.
//!
//! - **Off:** nothing.
//! - **Compact:** the minimap: a round map in the bottom-left corner.
//! - **Centered:** the on-screen map: the same map faded over the upper middle of the view, the road ahead of the car. The name
//!   is kept for the setting (`map_mode = "centered"`).
//! - **Expanded:** the on-screen map, larger and brighter, that shows farther, with the paths and the stretch of the
//!   route already driven.
//!
//! A mode change blends the old mode's [`Overlay`] into the new one's over `Motion::map_mode`: the shape and the scale
//! glide. A change of place (corner to screen) fades the old one out and then the new one in. With motion reduction the
//! shape and the scale take the new mode at once and only the fades run.
//!
//! The keys (`MapMode`, `MapExpand`, `MapZoomIn`, `MapZoomOut`, `MapOrientation`, `ToggleHud`) change the live
//! settings through [`MapKeys::apply`], which the HUD plugin calls when one is pressed (`hud/map_keys.rs`).

use crate::settings::hud::{MAP_ZOOM_RANGE, MapMode};
use crate::settings::{MinimapMode, Settings};
use crate::ui::theme::custom::dial::FACE;

/// A zoom key multiplies or divides `map_zoom` by this.
pub const ZOOM_STEP: f32 = 1.25;
/// Half the overlays' width and height, as fractions of the content box's height.
pub const COMPACT_HALF: [f32; 2] = [FACE / 480.0; 2];
pub const CENTERED_HALF: [f32; 2] = [0.44, 0.235];
pub const EXPANDED_HALF: [f32; 2] = [0.60, 0.30];
/// The world radius, metres, the overlay's half width shows at zoom 1. The minimap's is the original's window on the city,
/// which it takes from the map itself where there is one (`MapFace::reach_m`).
pub const COMPACT_BASE_M: f32 = 410.0;
pub const CENTERED_BASE_M: f32 = 860.0;
pub const EXPANDED_BASE_M: f32 = 1700.0;
/// How far below the middle the car sits with heading-up, as a share of the half height. The minimap has it in the middle,
/// as the original.
pub const CENTERED_DROP: f32 = 0.86;
pub const EXPANDED_DROP: f32 = 0.55;
/// The minimap is this much more opaque than `map_opacity`: it is read at a glance.
pub const COMPACT_OPACITY_GAIN: f32 = 0.6;
/// How far the Expanded map raises the roads' opacity over `map_opacity`, and the most it raises it to.
pub const EXPANDED_OPACITY_GAIN: f32 = 0.25;
pub const EXPANDED_OPACITY_CAP: f32 = 0.85;

/// The next mode for the `MapMode` key: off, compact, centered, expanded, then off again.
pub fn next_mode(mode: MapMode) -> MapMode {
    match mode {
        MapMode::Off => MapMode::Compact,
        MapMode::Compact => MapMode::Centered,
        MapMode::Centered => MapMode::Expanded,
        MapMode::Expanded => MapMode::Off,
    }
}

/// The `minimap` setting after the `MapOrientation` key: fixed and rotating swap, and off becomes rotating.
pub fn flip_orientation(mode: MinimapMode) -> MinimapMode {
    match mode {
        MinimapMode::Fixed | MinimapMode::Off => MinimapMode::Rotating,
        MinimapMode::Rotating => MinimapMode::Fixed,
    }
}

/// `zoom` one step in (a closer view), within the setting's range.
pub fn zoom_in(zoom: f32) -> f32 {
    (zoom * ZOOM_STEP).clamp(MAP_ZOOM_RANGE.0, MAP_ZOOM_RANGE.1)
}

/// `zoom` one step out (a wider view), within the setting's range.
pub fn zoom_out(zoom: f32) -> f32 {
    (zoom / ZOOM_STEP).clamp(MAP_ZOOM_RANGE.0, MAP_ZOOM_RANGE.1)
}

/// The road opacity of the Expanded map for `map_opacity`: raised, but never above the cap unless the setting is.
pub fn expanded_opacity(map_opacity: f32) -> f32 {
    map_opacity.max((map_opacity + EXPANDED_OPACITY_GAIN).min(EXPANDED_OPACITY_CAP))
}

/// Which of the map's keys were pressed this frame.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct MapPresses {
    pub mode: bool,
    pub expand: bool,
    pub zoom_in: bool,
    pub zoom_out: bool,
    pub orientation: bool,
    pub toggle_hud: bool,
}

impl MapPresses {
    pub fn any(&self) -> bool {
        self.mode || self.expand || self.zoom_in || self.zoom_out || self.orientation || self.toggle_hud
    }
}

/// What the keys remember between presses: the mode the expanded map was opened from, to go back to.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct MapKeys {
    opened_from: Option<MapMode>,
}

impl MapKeys {
    /// Applies this frame's presses to the live settings: the map's mode and zoom (`hud_options`), the orientation
    /// (`minimap`) and the HUD's visibility (`hud`). Nothing here is saved.
    pub fn apply(&mut self, presses: MapPresses, settings: &mut Settings) {
        if presses.mode {
            settings.hud_options.map_mode = next_mode(settings.hud_options.map_mode);
            self.opened_from = None;
        }
        if presses.expand {
            settings.hud_options.map_mode = self.expand(settings.hud_options.map_mode);
        }
        if presses.zoom_in {
            settings.hud_options.map_zoom = zoom_in(settings.hud_options.map_zoom);
        }
        if presses.zoom_out {
            settings.hud_options.map_zoom = zoom_out(settings.hud_options.map_zoom);
        }
        if presses.orientation {
            settings.set_global_minimap(flip_orientation(settings.minimap));
        }
        if presses.toggle_hud {
            settings.hud = !settings.hud;
        }
    }

    /// The mode after `MapExpand` from `mode`: the expanded map, or back from it to the mode it was opened from
    /// (Centered when it was not opened by this key).
    fn expand(&mut self, mode: MapMode) -> MapMode {
        if mode == MapMode::Expanded {
            return self.opened_from.take().unwrap_or(MapMode::Centered);
        }
        self.opened_from = Some(mode);
        MapMode::Expanded
    }
}

/// Where the map is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Spot {
    /// Over the upper middle of the view.
    Screen,
    /// The bottom-left corner.
    Corner,
}

/// What one mode draws, as numbers that blend: the overlay's place, size and scale, its roads' opacity, and how much of
/// the overlay and its extra detail shows (0 or 1 for a settled mode).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Overlay {
    pub spot: Spot,
    /// Half the width and height as fractions of the content box's height.
    pub half: [f32; 2],
    /// The world radius, metres, of the half width at zoom 1.
    pub base_m: f32,
    /// How far below the middle the car sits with heading-up, as a share of the half height.
    pub car_drop: f32,
    pub road_opacity: f32,
    /// The overlay's own fade.
    pub shown: f32,
    /// The Expanded map's extra detail: the paths and the stretch of the route already driven.
    pub detail: f32,
}

impl Overlay {
    /// The overlay of `mode` with the roads at `map_opacity`. Off keeps the Centered shape, hidden, so a change from it
    /// only fades.
    pub fn of(mode: MapMode, map_opacity: f32) -> Self {
        let centered = Self {
            spot: Spot::Screen,
            half: CENTERED_HALF,
            base_m: CENTERED_BASE_M,
            car_drop: CENTERED_DROP,
            road_opacity: map_opacity,
            shown: 1.0,
            detail: 0.0,
        };
        match mode {
            MapMode::Centered => centered,
            MapMode::Expanded => Self {
                half: EXPANDED_HALF,
                base_m: EXPANDED_BASE_M,
                car_drop: EXPANDED_DROP,
                road_opacity: expanded_opacity(map_opacity),
                detail: 1.0,
                ..centered
            },
            MapMode::Compact => Self {
                spot: Spot::Corner,
                half: COMPACT_HALF,
                base_m: COMPACT_BASE_M,
                car_drop: 0.0,
                road_opacity: (map_opacity + COMPACT_OPACITY_GAIN).min(1.0),
                ..centered
            },
            MapMode::Off => Self { shown: 0.0, ..centered },
        }
    }

    /// The overlay `t` (0 to 1) of the way from `self` to `to`, in `to`'s place.
    pub fn blend(self, to: Self, t: f32) -> Self {
        let t = t.clamp(0.0, 1.0);
        let mix = |a: f32, b: f32| a + (b - a) * t;
        Self {
            spot: to.spot,
            half: [mix(self.half[0], to.half[0]), mix(self.half[1], to.half[1])],
            base_m: mix(self.base_m, to.base_m),
            car_drop: mix(self.car_drop, to.car_drop),
            road_opacity: mix(self.road_opacity, to.road_opacity),
            shown: mix(self.shown, to.shown),
            detail: mix(self.detail, to.detail),
        }
    }
}

/// The overlay `progress` (0 to 1, linear) of the way through a change from `from` to `to`. The blend is eased. With
/// motion `reduced` the shape and the scale are `to`'s at once and only the fades blend. A change of place fades out
/// where it was, then in where it goes.
pub fn transition(from: Overlay, to: Overlay, progress: f32, reduced: bool) -> Overlay {
    if from.spot != to.spot && progress < 0.5 {
        return Overlay { shown: from.shown * ease(1.0 - 2.0 * progress), ..from };
    }
    if from.spot != to.spot {
        return Overlay { shown: to.shown * ease(2.0 * progress - 1.0), ..to };
    }
    let blended = from.blend(to, ease(progress));
    if !reduced {
        return blended;
    }
    Overlay { half: to.half, base_m: to.base_m, car_drop: to.car_drop, ..blended }
}

/// Smoothstep: starts and ends gently.
pub fn ease(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}
