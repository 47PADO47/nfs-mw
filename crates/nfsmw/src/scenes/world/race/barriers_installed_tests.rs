//! The driver's mask on the install's own race walls (`docs/specs/race-barriers.md` section 6): with a race's list
//! switched on, a probe across each wall is stopped for the player and the racers and passes for traffic and police.

use std::collections::{BTreeMap, BTreeSet};

use blackbox_collision::CollisionWorld;
use glam::Vec3;

use super::switches;
use crate::scenes::world::drive::walls::world_cast_with_mask;
use crate::scenes::world::scenery_groups::SceneryGroups;

/// Half the length of a probe across a wall, metres: shorter than the gap between a wall and the next thing.
const REACH: f32 = 0.25;

#[test]
#[ignore = "needs the game (set NFSMW_GAME_DIR)"]
fn installed_race_walls_stop_the_player_and_let_traffic_and_police_through() {
    let dir = game_install::GameDir::open(std::env::var_os("NFSMW_GAME_DIR").expect("set NFSMW_GAME_DIR")).unwrap();
    let data = nfsmw_data::gameplay::load(&dir).unwrap();
    let index = nfsmw_data::world::WorldIndex::open(&dir, nfsmw_data::world::DEFAULT_TRACK).unwrap();
    let groups = SceneryGroups::new(index.scenery_groups.clone());
    let mut collision = CollisionWorld::new(index.collision_grid.clone());
    // Each grouped wall: where a probe crosses it, and the unit step across it.
    let mut walls: BTreeMap<u16, Vec<(Vec3, Vec3)>> = BTreeMap::new();
    for section in index.sections.iter().filter(|s| s.is_spatial()) {
        let bytes = dir.read_range(&index.stream_file, u64::from(section.file_offset), section.size as usize).unwrap();
        for pack in blackbox_collision::read_collision_packs(&bytes).unwrap() {
            for (i, instance) in pack.instances.iter().enumerate().filter(|(_, instance)| instance.group != 0) {
                let Some(article) = pack.article_of(i) else { continue };
                for barrier in &article.barriers {
                    let (a, b) = (Vec3::from(instance.to_world(barrier.p0)), Vec3::from(instance.to_world(barrier.p1)));
                    let along = Vec3::new(b.x - a.x, 0.0, b.z - a.z);
                    let Some(across) = Vec3::new(along.z, 0.0, -along.x).try_normalize() else { continue };
                    walls.entry(instance.group).or_default().push(((a + b) * 0.5, across));
                }
            }
            collision.insert(pack);
        }
    }
    let listed: BTreeSet<u16> = data
        .races
        .iter()
        .flat_map(|race| switches(race.barriers.iter().map(String::as_str), &groups))
        .map(|switch| switch.group)
        .collect();
    assert!(listed.len() > 700, "the install's races list more than 700 groups: {}", listed.len());
    // Probes across the walls of two-sided groups, those that stop the player, and the same for the one-sided
    // (drive-through) groups, whose walls stop a car from their front only.
    let (mut probes, mut stopped, mut one_sided, mut one_sided_stopped) = (0, 0, 0, 0);
    for &group in &listed {
        let two_sided = groups.two_sided(group);
        collision.set_group_enabled(group, true);
        collision.set_group_two_sided(group, two_sided);
        for &(middle, across) in walls.get(&group).map_or(&[][..], Vec::as_slice) {
            for step in [across, -across] {
                let (from, to) = (middle + step * REACH, middle - step * REACH);
                // The scenery group of the wall a body with this mask meets on the probe, 0 for the fixed world's.
                let wall = |mask: u16| {
                    let info = world_cast_with_mask(&collision, mask)(from, to)?.info.filter(|info| info.barrier)?;
                    Some(collision.pack(info.section)?.instances.get(info.instance)?.group)
                };
                let player = usize::from(wall(0) == Some(group));
                match two_sided {
                    true => (probes, stopped) = (probes + 1, stopped + player),
                    false => (one_sided, one_sided_stopped) = (one_sided + 1, one_sided_stopped + player),
                }
                assert!(wall(0x40).is_none_or(|g| g == 0), "traffic meets a wall of group {group} at {middle:?}");
                assert!(wall(0x80).is_none_or(|g| g == 0), "police meet a wall of group {group} at {middle:?}");
            }
        }
        collision.set_group_enabled(group, false);
        collision.set_group_two_sided(group, false);
    }
    eprintln!(
        "{} groups: {stopped} of {probes} probes stop the player, {one_sided_stopped} of {one_sided} one-sided",
        listed.len()
    );
    assert!(probes > 10_000, "the listed groups have walls: {probes}");
    assert!(stopped * 100 >= probes * 99, "the walls stop the player from both sides: {stopped} of {probes}");
    assert!(one_sided_stopped * 100 >= one_sided * 49, "a one-sided wall stops the player from its front");
}
