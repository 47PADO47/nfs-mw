use super::*;
use crate::hud::MapRoad;

const AREA: Calibration = Calibration { origin: [0.0, 0.0], width: 100.0 };

fn drawn(area: Calibration, roads: Vec<MapRoad>) -> Cover {
    let mut cover = Cover::new(area, area.width as u32, 0..area.width as u32, 0);
    let ids: Vec<u32> = (0..roads.len() as u32).collect();
    cover.draw(&MapRoads::from_roads(roads), &ids);
    cover
}

fn at(cover: &Cover, x: u32, y: u32) -> f32 {
    cover.shown[(y * cover.across + x) as usize]
}

#[test]
fn up_the_picture_is_north() {
    let cover = Cover::new(AREA, 100, 0..100, 0);
    assert_eq!(cover.to_pixel([0.0, 100.0]), [0.0, 0.0], "the top left is the west and the north");
    assert_eq!(cover.to_pixel([100.0, 0.0]), [100.0, 100.0]);
    assert_eq!(cover.to_world(0, 99), [0.5, 0.5]);
    // Some of its rows with a margin lie where they do in the whole.
    let part = Cover::new(AREA, 100, 40..60, 5);
    assert_eq!((part.across, part.down, part.to_world(5, 5)), (110, 30, cover.to_world(0, 40)));
}

#[test]
fn a_road_is_drawn_where_it_runs_and_nowhere_else() {
    // East to west across the middle.
    let cover = drawn(AREA, vec![MapRoad { class: RoadClass::Main, points: vec![[30.0, 50.0], [70.0, 50.0]] }]);
    assert_eq!([at(&cover, 50, 50), at(&cover, 50, 49), at(&cover, 50, 20)], [1.0, 1.0, 0.0]);
    assert_eq!(at(&cover, 0, 50), 0.0, "past the round end of the road");
}

#[test]
fn a_road_that_ends_beside_another_is_drawn_up_to_it() {
    let across = MapRoad { class: RoadClass::Main, points: vec![[200.0, 0.0], [200.0, 400.0]] };
    let ends = |x: f32| MapRoad { class: RoadClass::Side, points: vec![[20.0, 200.0], [x, 200.0]] };
    let area = Calibration { origin: [0.0, 0.0], width: 400.0 };
    for (x, joined) in [(165.0, true), (120.0, false)] {
        let cover = drawn(area, vec![across.clone(), ends(x)]);
        assert_eq!(at(&cover, 180, 200) > 0.0, joined, "a gap of {} m", 200.0 - x);
    }
}

#[test]
fn the_cover_spreads_past_a_road_and_fades() {
    let cover = drawn(AREA, vec![MapRoad { class: RoadClass::Main, points: vec![[-50.0, 50.0], [150.0, 50.0]] }]);
    let soft = cover.spread(5.0);
    let [on, beside, off] = [50, 30, 5].map(|y| soft[y * 100 + 50]);
    assert!(on > 0.99 && (0.1..0.5).contains(&beside) && off == 0.0, "{on} {beside} {off}");
}
