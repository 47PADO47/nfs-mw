//! Tests for the map's placement (`place.rs`): the on-screen map at the top centre, clear of the top columns on the four
//! window shapes, the minimap in the bottom-left corner, and the corner's stack over it.

use blackbox_ui::{Clip, Leaning, Rect};
use glam::Vec2;

use super::modes::{CENTERED_DROP, CENTERED_HALF, COMPACT_HALF, EXPANDED_HALF, Overlay};
use super::place::{Area, CORNER_GAP, MIN_HALF_WIDTH, SIDE_RESERVE, cleared};
use crate::settings::hud::{HudSettings, MapMode};
use crate::ui::present::Screen;
use crate::ui::theme::custom::layout::{Anchor, HudBox};
use crate::ui::theme::custom::parts::SLASH_ROOM;
use crate::ui::theme::custom::shape::LEAN;

const FOUR_THREE: Screen = Screen { width: 1024.0, height: 768.0, pixels_per_point: 1.0 };
const SIXTEEN_NINE: Screen = Screen { width: 1920.0, height: 1080.0, pixels_per_point: 1.0 };
const TWENTY_ONE_NINE: Screen = Screen { width: 2560.0, height: 1080.0, pixels_per_point: 1.0 };
const THIRTY_TWO_NINE: Screen = Screen { width: 5120.0, height: 1440.0, pixels_per_point: 1.25 };
const SHAPES: [Screen; 4] = [FOUR_THREE, SIXTEEN_NINE, TWENTY_ONE_NINE, THIRTY_TWO_NINE];
const ON_SCREEN: [MapMode; 2] = [MapMode::Centered, MapMode::Expanded];

fn near(a: f32, b: f32) -> bool {
    (a - b).abs() < 1e-3
}

fn area(mode: MapMode, frame: &HudBox) -> Area {
    Area::of(&Overlay::of(mode, 0.35), frame, false)
}

fn settings(mode: MapMode) -> HudSettings {
    HudSettings { map_mode: mode, ..HudSettings::default() }
}

#[test]
fn the_on_screen_map_hangs_from_the_top_of_the_safe_area_centred_across() {
    for shape in SHAPES {
        let frame = HudBox::new(shape, 1.0);
        for mode in ON_SCREEN {
            let area = area(mode, &frame);
            assert!(near(area.centre.y - area.half.y, frame.safe().min_y()), "{mode:?} on {shape:?}");
            assert!(near(area.centre.x, frame.content().x), "{mode:?} on {shape:?}");
            assert!(area.centre.y + area.half.y < 72.0, "{mode:?} leaves the car clear on {shape:?}");
        }
    }
}

#[test]
fn the_minimap_sits_in_the_bottom_left_corner_and_grows_with_the_hud() {
    for shape in SHAPES {
        for scale in [0.75, 1.0, 1.5] {
            let frame = HudBox::new(shape, scale);
            let area = area(MapMode::Compact, &frame);
            let (x, y) = frame.point(Anchor::BottomLeft);
            // The slash and the lean of the panel's foot stand between the safe area's edge and the panel.
            let left = x + SLASH_ROOM * frame.scale() + LEAN * area.half.y;
            assert!(near(area.centre.x - area.half.x, left) && near(area.centre.y + area.half.y, y), "{shape:?}");
            assert!(near(area.half.x, COMPACT_HALF[0] * frame.content().h * frame.scale()));
            let panel = Rect::new(area.centre.x, area.centre.y, 2.0 * area.half.x, 2.0 * area.half.y);
            assert_eq!(area.clip, Clip::Leaning(Leaning::new(panel, LEAN)));
        }
    }
}

#[test]
fn the_on_screen_map_clears_the_top_columns_where_they_leave_room() {
    for shape in SHAPES {
        for scale in [0.75, 1.0] {
            let frame = HudBox::new(shape, scale);
            let column = frame.safe().max_x() - SIDE_RESERVE * frame.scale();
            for mode in ON_SCREEN {
                let area = area(mode, &frame);
                let squeezed = near(area.half.x, MIN_HALF_WIDTH);
                assert!(squeezed || area.centre.x + area.half.x < column, "{mode:?} on {shape:?} at {scale}");
            }
        }
    }
}

#[test]
fn a_wide_window_gets_the_modes_own_size() {
    let frame = HudBox::new(TWENTY_ONE_NINE, 1.0);
    let height = frame.content().h;
    assert!((area(MapMode::Centered, &frame).half - Vec2::from(CENTERED_HALF) * height).length() < 1e-3);
    assert!(near(area(MapMode::Expanded, &frame).half.y, EXPANDED_HALF[1] * height));
}

#[test]
fn the_car_is_in_the_middle_north_up_and_low_heading_up() {
    let frame = HudBox::new(SIXTEEN_NINE, 1.0);
    let overlay = Overlay::of(MapMode::Centered, 0.35);
    let (still, turning) = (Area::of(&overlay, &frame, false), Area::of(&overlay, &frame, true));
    assert_eq!(still.car, still.centre);
    assert!(near(turning.car.y, turning.centre.y + CENTERED_DROP * turning.half.y));
    assert!(turning.clip.contains(turning.car) && turning.reach() > still.reach());
}

#[test]
fn only_the_minimap_lifts_the_corners_stack() {
    let plain = HudBox::new(SIXTEEN_NINE, 1.0);
    let size = (100.0, 30.0);
    let at = |mode, anchor| cleared(plain, &settings(mode)).place(anchor, (0.0, 0.0), size);
    for mode in [MapMode::Off, MapMode::Centered, MapMode::Expanded] {
        assert_eq!(cleared(plain, &settings(mode)), plain, "{mode:?} is thin lines over the world");
    }
    let lifted = at(MapMode::Compact, Anchor::BottomLeft);
    let map = area(MapMode::Compact, &plain);
    assert!(near(lifted.max_y(), map.centre.y - map.half.y - CORNER_GAP), "{lifted:?}");
    for anchor in [Anchor::TopLeft, Anchor::TopRight, Anchor::BottomRight, Anchor::TopCentre] {
        assert_eq!(at(MapMode::Compact, anchor), plain.place(anchor, (0.0, 0.0), size), "{anchor:?}");
    }
}
