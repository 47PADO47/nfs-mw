use super::*;

const ROCKPORT: Calibration = Calibration { origin: [-1224.8894, -1591.1449], width: 6659.332 };

fn close(a: [f32; 2], b: [f32; 2]) {
    assert!((a[0] - b[0]).abs() < 1e-2 && (a[1] - b[1]).abs() < 1e-2, "{a:?} != {b:?}");
}

#[test]
fn a_point_is_on_a_picture_up_to_its_edges() {
    assert!(covers(&ROCKPORT, [0.0, 0.0]));
    assert!(covers(&ROCKPORT, ROCKPORT.origin));
    assert!(!covers(&ROCKPORT, [-1300.0, 0.0]));
    assert!(!covers(&ROCKPORT, [0.0, 5100.0]));
}

#[test]
fn picture_units_go_back_to_the_world() {
    for p in [[0.0, 0.0], [-1000.0, 4000.0], [5000.0, -1500.0]] {
        close(to_world(&ROCKPORT, ROCKPORT.to_map(p)), p);
    }
}

#[test]
fn only_points_off_rockport_make_the_box() {
    let points = [[0.0, 0.0], [-9000.0, -2600.0], [-2700.0, 4200.0], [3000.0, 3000.0]];
    assert_eq!(outside_box(&ROCKPORT, &points), Some([[-9000.0, -2600.0], [-2700.0, 4200.0]]));
    assert_eq!(outside_box(&ROCKPORT, &[[0.0, 0.0], [100.0, 100.0]]), None);
}

#[test]
fn the_extra_picture_keeps_rockports_scale_and_covers_the_box() {
    let bounds = [[-9100.0, -2700.0], [-1440.0, 4300.0]];
    let square = extra_square(&ROCKPORT, 8, bounds).unwrap();
    let tile = square.calibration.width / square.side as f32;
    assert!((tile - ROCKPORT.width / 8.0).abs() < 1e-3, "a tile is as wide as Rockport's");
    let margin = [[-9100.0 - MARGIN_M, -2700.0 - MARGIN_M], [-1440.0 + MARGIN_M, 4300.0 + MARGIN_M]];
    for corner in [margin[0], margin[1], [margin[0][0], margin[1][1]], [margin[1][0], margin[0][1]]] {
        assert!(covers(&square.calibration, corner), "{corner:?}");
    }
    assert_eq!(square.side, 13);
}

#[test]
fn a_box_too_large_has_no_picture() {
    assert_eq!(extra_square(&ROCKPORT, 8, [[-50_000.0, 0.0], [50_000.0, 10.0]]), None);
}

#[test]
fn the_world_square_holds_both_pictures() {
    let extra = extra_square(&ROCKPORT, 8, [[-9100.0, -2700.0], [-1440.0, 4300.0]]).unwrap().calibration;
    let world = world_square(&ROCKPORT, &extra);
    for picture in [ROCKPORT, extra] {
        let far = [picture.origin[0] + picture.width, picture.origin[1] + picture.width];
        assert!(covers(&world, picture.origin) && covers(&world, far));
    }
}

#[test]
fn the_minimap_keeps_rockports_picture_away_from_the_way_out() {
    let extra = extra_square(&ROCKPORT, 8, [[-9100.0, -2700.0], [-590.0, 4300.0]]).unwrap().calibration;
    for own in [[100.0, 1000.0], [200.0, 2600.0], [2000.0, 2000.0]] {
        assert!(!extra_shows(&ROCKPORT, &extra, own), "{own:?} is far from the exit");
    }
    for new in
        [[-300.0, 2590.0], [-567.0, 2590.0], [-680.0, 2303.0], [-854.0, 1886.0], [-1450.0, 2700.0], [-6000.0, 900.0]]
    {
        assert!(extra_shows(&ROCKPORT, &extra, new), "{new:?} is near the exit or past it");
        // What the minimap shows round the car is on the picture.
        assert!([-500.0, 500.0].into_iter().all(|by| covers(&extra, [new[0] + by, new[1] + by])));
    }
    assert!(!extra_shows(&ROCKPORT, &extra, [-30_000.0, 0.0]), "off both pictures");
}

#[test]
fn the_north_coast_keeps_rockports_picture_where_the_extra_one_ends() {
    let extra = extra_square(&ROCKPORT, 8, [[-9100.0, -2700.0], [-590.0, 4300.0]]).unwrap().calibration;
    // The petrol station by the coast road: less than 600 m from the top edge, the extra picture ends just east of it.
    let station = [762.34, 4524.6];
    assert!(covers(&extra, station) && !covers(&extra, [station[0] + 500.0, station[1]]));
    assert!(!extra_shows(&ROCKPORT, &extra, station));
}

#[test]
fn the_tiles_fill_the_picture_from_the_top_left() {
    let square = extra_square(&ROCKPORT, 8, [[-9100.0, -2700.0], [-590.0, 4300.0]]).unwrap();
    let Calibration { origin: [left, low], width } = square.calibration;
    let (first, last) = (tile(&square, 0), tile(&square, square.side * square.side - 1));
    close([first.origin[0], first.origin[1] + first.width], [left, low + width]);
    close([last.origin[0] + last.width, last.origin[1]], [left + width, low]);
}

#[test]
fn rockport_opens_the_world_map_as_wide_as_before() {
    let extra = extra_square(&ROCKPORT, 8, [[-9100.0, -2700.0], [-1440.0, 4300.0]]).unwrap().calibration;
    let world = world_square(&ROCKPORT, &extra);
    let (zoom, at) = home_view(&world, &ROCKPORT, centre(&ROCKPORT));
    let half = 0.5 / zoom;
    // The view's crop of the world picture is Rockport's picture.
    close(to_world(&world, [at[0] - half, at[1] + half]), ROCKPORT.origin);
    close(
        to_world(&world, [at[0] + half, at[1] - half]),
        [ROCKPORT.origin[0] + ROCKPORT.width, ROCKPORT.origin[1] + ROCKPORT.width],
    );
}
