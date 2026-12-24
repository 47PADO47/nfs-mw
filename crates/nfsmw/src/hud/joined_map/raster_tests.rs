use super::*;
use crate::hud::MapRoad;

const AREA: Calibration = Calibration { origin: [0.0, 0.0], width: 100.0 };

fn pixel(canvas: &Canvas, x: u32, y: u32) -> [u8; 4] {
    let at = ((y * canvas.pixels + x) * 4) as usize;
    [canvas.rgba[at], canvas.rgba[at + 1], canvas.rgba[at + 2], canvas.rgba[at + 3]]
}

fn road(class: RoadClass, points: Vec<[f32; 2]>) -> MapRoads {
    MapRoads::from_roads(vec![MapRoad { class, points }])
}

#[test]
fn up_the_picture_is_north() {
    let canvas = Canvas::new(AREA, 100, [0; 4]);
    assert_eq!(canvas.to_pixel([0.0, 100.0]), [0.0, 0.0], "the top left is the west and the north");
    assert_eq!(canvas.to_pixel([100.0, 0.0]), [100.0, 100.0]);
    assert_eq!(canvas.to_world(0, 99), [0.5, 0.5]);
}

#[test]
fn a_road_is_painted_where_it_runs_and_nowhere_else() {
    let look = Look::default();
    let mut canvas = Canvas::new(AREA, 100, look.ground);
    // East to west across the middle.
    canvas.paint(&road(RoadClass::Main, vec![[30.0, 50.0], [70.0, 50.0]]), None, &look, &|_| true);
    assert_eq!(pixel(&canvas, 50, 50), look.main);
    assert_eq!(pixel(&canvas, 50, 49), look.main);
    assert_eq!(pixel(&canvas, 50, 20), look.ground);
    assert_eq!(pixel(&canvas, 0, 50), look.ground, "past the round end of the road");
}

#[test]
fn a_closed_place_is_left_as_it_is() {
    let look = Look::default();
    let mut canvas = Canvas::new(AREA, 100, look.ground);
    canvas.paint(&road(RoadClass::Side, vec![[0.0, 50.0], [100.0, 50.0]]), None, &look, &|p| p[0] > 50.0);
    assert_eq!(pixel(&canvas, 25, 50), look.ground);
    assert_eq!(pixel(&canvas, 75, 50), look.side);
    assert!(!canvas.is_plain(look.ground));
    assert!(Canvas::new(AREA, 4, look.ground).is_plain(look.ground));
}

#[test]
fn main_roads_lie_over_side_roads() {
    let look = Look::default();
    let mut canvas = Canvas::new(AREA, 100, look.ground);
    let roads = MapRoads::from_roads(vec![
        MapRoad { class: RoadClass::Main, points: vec![[0.0, 50.0], [100.0, 50.0]] },
        MapRoad { class: RoadClass::Side, points: vec![[50.0, 0.0], [50.0, 100.0]] },
    ]);
    canvas.paint(&roads, None, &look, &|_| true);
    assert_eq!(pixel(&canvas, 50, 50), look.main);
    canvas.paint(&roads, Some(&[1]), &look, &|_| true);
    assert_eq!(pixel(&canvas, 50, 50), look.side, "only the roads asked for");
}

#[test]
fn a_road_that_ends_beside_another_is_drawn_up_to_it() {
    let look = Look::default();
    let across = MapRoad { class: RoadClass::Main, points: vec![[200.0, 0.0], [200.0, 400.0]] };
    let ends = |x: f32| MapRoad { class: RoadClass::Side, points: vec![[20.0, 200.0], [x, 200.0]] };
    let area = Calibration { origin: [0.0, 0.0], width: 400.0 };
    for (x, joined) in [(165.0, true), (120.0, false)] {
        let mut canvas = Canvas::new(area, 400, look.ground);
        canvas.paint(&MapRoads::from_roads(vec![across.clone(), ends(x)]), None, &look, &|_| true);
        assert_eq!(pixel(&canvas, 180, 200) != look.ground, joined, "a gap of {} m", 200.0 - x);
    }
}

#[test]
fn the_look_is_read_off_a_picture() {
    // Mostly dark ground, some grey road pixels and a brighter blue lake.
    let mut rgba = Vec::new();
    for i in 0..100u8 {
        let p = match i {
            0..80 => [5, 5, 10, 255],
            80..95 => [120, 120, 120, 255],
            _ => [110, 200, 230, 255],
        };
        rgba.extend_from_slice(&p);
    }
    let look = Look::of([rgba.as_slice()]);
    assert_eq!(look.ground, [5, 5, 10, 255]);
    assert_eq!(look.side, [120, 120, 120, 255]);
    assert_eq!(look.main, look.side, "every road has one colour, as in the game's own picture");
    assert_eq!(Look::of([[9u8, 9, 9, 255].as_slice()]).main, Look::default().main, "no roads: the default");
}

#[test]
fn a_clear_sea_is_not_the_ground_of_a_picture_drawn_with_its_alpha() {
    // Mostly empty pixels (clear, or black as on an additive picture), then a dark grey ground with light grey roads.
    let mut rgba = Vec::new();
    for i in 0..100u8 {
        let p = match i {
            0..30 => [200, 220, 255, 0],
            30..60 => [0, 0, 0, 255],
            60..90 => [60, 60, 60, 200],
            _ => [180, 180, 180, 255],
        };
        rgba.extend_from_slice(&p);
    }
    let look = Look::of_shown(&rgba);
    assert_eq!(look.ground, [60, 60, 60, 200]);
    assert_eq!(look.side, [180, 180, 180, 255]);
}
