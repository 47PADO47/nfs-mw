use super::*;

fn car() -> [Vec3; 4] {
    [Vec3::new(1.5, 0.8, -0.34), Vec3::new(1.5, -0.8, -0.34), Vec3::new(-1.5, 0.8, -0.34), Vec3::new(-1.5, -0.8, -0.34)]
}

#[test]
fn sunk_and_floating_cars_move_by_their_own_error() {
    for level in [0.0, -1.6] {
        let change = fit(car(), Vec3::ZERO, |_| Some(level)).unwrap();
        for p in car() {
            assert!(change.matrix.transform_point3(p).abs_diff_eq(p.with_z(level), 1e-5));
        }
    }
}

#[test]
fn small_errors_steps_missing_support_and_other_decks_do_not_move_a_car() {
    for level in [-0.32, -4.0, 3.0] {
        assert!(fit(car(), Vec3::ZERO, |_| Some(level)).is_none());
    }
    assert!(fit(car(), Vec3::ZERO, |p| (p.x > 0.0).then_some(0.0)).is_none());
    assert!(fit(car(), Vec3::ZERO, |p| Some(if p.x > 0.0 && p.y > 0.0 { 0.35 } else { 0.0 })).is_none());
}

#[test]
fn a_rigid_correction_matches_the_slope_and_keeps_the_centre() {
    let at = Vec3::new(912.0, 2300.0, 152.0);
    let ground = |p: Vec3| Some(at.z + 0.07 * (p.x - at.x) - 0.04 * (p.y - at.y));
    let points = car().map(|p| at + p);
    let change = fit(points, at, ground).unwrap();
    assert!(change.matrix.transform_point3(at).truncate().abs_diff_eq(at.truncate(), 0.001));
    for point in points {
        let moved = change.matrix.transform_point3(point);
        assert!((moved.z - ground(moved).unwrap()).abs() < 0.005);
    }
}

#[test]
#[ignore = "requires installed map geometry and collision"]
fn installed_parked_cars_follow_the_church_and_bus_station_lots() {
    use blackbox_gfx::MeshHandle;
    use blackbox_scenery::LodModel;
    use nfsmw_data::world::{DEFAULT_TRACK, PropCatalog, WorldIndex, parse_section};

    let dir = game_install::GameDir::open(std::env::var_os("NFSMW_GAME_DIR").unwrap()).unwrap();
    let index = WorldIndex::open(&dir, DEFAULT_TRACK).unwrap();
    let read = |name| {
        let (i, tile) = index.sections.iter().enumerate().find(|(_, s)| s.name == name).unwrap();
        let bytes = dir.read_range(&index.stream_file, u64::from(tile.file_offset), tile.size as usize).unwrap();
        parse_section(i, &bytes).unwrap()
    };
    let catalog = PropCatalog::new(index.prop_bounds.clone(), &blackbox_attrib::Database::new());
    let mut shared = SectionResources::default();
    let register = |resources: &mut SectionResources, data: &SectionData| {
        for solid in &data.solids {
            if let Some(points) = wheels(solid) {
                let mesh = MeshHandle::from_raw(solid.name_hash as usize);
                resources
                    .meshes
                    .insert(solid.name_hash, (mesh, LodModel { num_polys: 1, density: 1.0 }, Default::default()));
                resources.parked_wheels.insert(mesh, points);
            }
        }
    };
    register(&mut shared, &read("X0"));
    register(&mut shared, &read("V34"));
    for name in ["A26", "I48", "I68", "T42"] {
        let mut data = read(name);
        let mut collision = CollisionWorld::new(index.collision_grid.clone());
        for pack in data.collision.drain(..) {
            collision.insert(pack);
        }
        let mut own = SectionResources::default();
        let row_bottom = |data: &SectionData| {
            data.solids
                .iter()
                .filter(|s| parked_name(&s.name) && s.name.contains("_DEINST"))
                .map(|s| s.vertices.iter().map(|v| v.position[2]).fold(f32::INFINITY, f32::min))
                .collect::<Vec<_>>()
        };
        let before_rows = row_bottom(&data);
        let parking = prepare(&mut data).unwrap();
        let after_rows = row_bottom(&data);
        eprintln!("{name} row bottoms {before_rows:.3?} -> {after_rows:.3?}");
        if name == "T42" {
            assert!(before_rows.iter().zip(after_rows).any(|(a, b)| (a - b).abs() > 0.1));
        }
        register(&mut own, &data);
        let (mut placed, _) = super::super::place(&data, &own, &shared, &catalog, &Default::default());
        let before: Vec<_> = placed.iter().map(|p| (p.transform, p.spawner)).collect();
        parking.seat(&mut placed, &mut own, &shared, &collision);
        let mut heights = Vec::new();
        for (car, (old, spawn)) in placed.iter().zip(before) {
            let at = old.w_axis.truncate();
            let delta = car.transform.w_axis.z - at.z;
            heights.push(delta);
            eprintln!("{name} at {at:.2} change {delta:.3}");
            if let Some(s) = spawn {
                let new = car.spawner.unwrap();
                assert!((new.position[1] - s.position[1] - delta).abs() < 0.01);
            }
        }
        match name {
            "A26" => {
                assert_eq!(placed.len(), 2);
                assert!(placed.iter().all(|p| p.spawner.is_some()));
                assert!(heights.contains(&0.0), "the adjacent sedan already stands on the road");
                assert!(heights.iter().any(|d| (0.30..0.37).contains(d)), "church van: {heights:?}");
            }
            "I48" => assert!(heights.iter().any(|d| *d < -1.0), "floating vehicles: {heights:?}"),
            "I68" => assert!(heights.iter().any(|d| *d > 0.25), "sloping lot: {heights:?}"),
            _ => {}
        }
    }
}
