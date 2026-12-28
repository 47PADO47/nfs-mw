//! The light towers of the amphitheatre through what happens to them in one long session: they stay a breaker.

use super::*;
use crate::scenes::world::{drive::WorldGround, road::Spawn};

/// The middle tower beside the stage, map space.
const TOWER: [f32; 3] = [774.26, 197.44, 114.33];
/// The road below the stage, map space.
const STAGE: [f32; 3] = [740.0, 150.0, 112.0];
/// Along the canyon road to Palmont, map space.
const CANYON: [[f32; 3]; 4] =
    [[-600.0, 2570.0, 220.0], [-743.0, 2108.0, 200.0], [-870.0, 1840.0, 200.0], [-1070.0, 1300.0, 200.0]];
/// A gas station two kilometres away, map space.
const FAR: [f32; 3] = [1157.0, 2130.0, 157.0];

fn physics([x, y, z]: [f32; 3]) -> [f32; 3] {
    space::to_physics(Vec3::new(x, y, z))
}

impl Fixture {
    fn settle(&mut self) {
        for _ in 0..4000 {
            self.scene.update(&mut self.renderer, &self.pad, STEP);
            let waiting = self.scene.players.lead().is_some_and(|drive| drive.waiting_for_road().is_some());
            if self.scene.ready() && self.scene.residency.complete() && !waiting {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(2));
        }
        assert!(self.scene.residency.complete(), "the tiles must be resident");
        self.run(1.0);
    }

    /// Loads the map around a place, as a jump does, without moving the car.
    fn stream(&mut self, at: [f32; 2]) {
        for _ in 0..4000 {
            self.scene.residency.update_centres(&mut self.renderer, &[at]);
            if self.scene.residency.complete() {
                return;
            }
            std::thread::sleep(std::time::Duration::from_millis(2));
        }
        panic!("the map at {at:?} does not load");
    }

    /// Whether the car stands there now: a place with no road in reach leaves it where it was.
    fn arrives(&mut self, [x, y, z]: [f32; 3]) -> bool {
        self.scene.move_to_point(crate::career::JumpPoint { at: Vec3::new(x, y, z), heading: None, chase: false });
        self.settle();
        let drive = self.scene.players.lead().unwrap();
        assert!(drive.waiting_for_road().is_none(), "no road at ({x}, {y})");
        drive.position().truncate().distance(glam::Vec2::new(x, y)) < 300.0
    }

    fn jump(&mut self, at: [f32; 3]) {
        assert!(self.arrives(at), "the car does not get to {at:?}");
    }

    /// Drawn placements that should have a body and have none.
    fn bodiless(&self) -> Vec<String> {
        let residency = &self.scene.residency;
        residency
            .placed()
            .filter(|p| p.spawner.is_some() && p.prop.as_ref().is_some_and(|s| s.bounds.is_some()) && p.prop_id == 0)
            .map(|p| format!("{} #{}", p.prop.as_ref().unwrap().name, p.spawner.unwrap().unique_id))
            .collect()
    }

    fn report(&self, what: &str) {
        let props = self.scene.residency.props();
        let sites = props.breaker_sites(&self.scene.physics, flat(self.roof));
        let bodiless = self.bodiless();
        eprintln!(
            "== {what}: zone {:?}, {} bodiless {:?}",
            self.scene.residency.zone(),
            bodiless.len(),
            &bodiless[..bodiless.len().min(12)]
        );
        for s in sites.iter().take(7) {
            eprintln!(
                "   {} {} fired {} supports {} {}",
                s.id,
                s.engine,
                s.fired,
                s.supports,
                ram::describe(props, s.id)
            );
        }
    }

    /// Drives the car at the tower from several sides until a zone opens; the speed it still had after each run.
    fn ram_tower(&mut self) -> bool {
        let tower = Vec3::from_array(physics(TOWER));
        for degrees in (0..360).step_by(30) {
            let angle = (degrees as f32).to_radians();
            let start = tower + Vec3::new(angle.cos() * 14.0, 0.0, angle.sin() * 14.0);
            let towards = space::to_render((tower - start).to_array());
            let spawn = Spawn { position: space::to_render(start.to_array()), heading: towards.y.atan2(towards.x) };
            let scene = &mut self.scene;
            let ground = WorldGround { collision: scene.residency.collision(), surfaces: &scene.physics.surfaces };
            if !scene.players.lead_mut().unwrap().sim_mut().unwrap().place_moving(&ground, spawn, 30.0) {
                eprintln!("   {degrees}: no ground");
                continue;
            }
            let zone = self.run(1.5);
            let at = space::to_physics(self.scene.players.lead().unwrap().position());
            eprintln!("   {degrees}: zone {zone}, {:.1} m from the tower", Vec3::from_array(at).distance(tower));
            if zone {
                return true;
            }
        }
        false
    }
}

#[test]
#[ignore = "needs the game (set NFSMW_GAME_DIR; NFSC_GAME_DIR adds Palmont): streams the real city"]
fn the_amphitheatre_breaks_every_time_it_stands() {
    let mut f = Fixture::open_at_structure(physics(TOWER), "CARRERAGT", false);
    f.report("fresh");
    let fresh = f.ram_tower();
    f.report("rammed");
    f.scene.ready_race_start(Spawn { position: Vec3::from_array(STAGE), heading: 0.0 }, 0.0, false, false);
    f.settle();
    f.report("race start");
    let race = f.ram_tower();
    f.jump(FAR);
    f.report("far away");
    f.run(181.0);
    f.jump(STAGE);
    f.report("back after three minutes");
    let back = f.ram_tower();
    let mut canyon = Vec::new();
    for at in CANYON {
        f.jump(FAR);
        f.run(181.0);
        if !f.arrives(at) {
            eprintln!("no road at {at:?}");
            continue;
        }
        f.report("canyon");
        f.jump(STAGE);
        f.report("back from the canyon");
        canyon.push((f.bodiless().len(), f.ram_tower()));
    }
    eprintln!("fresh {fresh}, race {race}, back {back}, canyon {canyon:?}");
    assert!(fresh && race && back);
    assert!(!canyon.is_empty() && canyon.iter().all(|&(bodiless, fired)| bodiless == 0 && fired));
}

/// Every icon of a breaker has a breaker with a body under it, also on arrival from the other city.
#[test]
#[ignore = "needs the game (set NFSMW_GAME_DIR; NFSC_GAME_DIR adds Palmont): streams the real city"]
fn every_breaker_icon_has_a_breaker_that_can_be_hit() {
    let mut f = Fixture::open_at_structure(physics(TOWER), "CARRERAGT", false);
    let icons: Vec<Vec3> = f.scene.breaker_icons.visible_markers().map(|(_, at)| at).collect();
    assert!(icons.len() > 20, "{} icons", icons.len());
    eprintln!("{} icons", icons.len());
    let mut empty = Vec::new();
    for (index, icon) in icons.into_iter().enumerate() {
        let at = space::to_render(icon.to_array());
        let [x, y, _] = CANYON[index % CANYON.len()];
        f.stream([x, y]);
        f.stream([at.x, at.y]);
        let sites = f.scene.residency.props().breaker_sites(&f.scene.physics, flat(icon));
        let near = sites.iter().find(|s| flat(s.position).distance(flat(icon)) < 60.0);
        let bodiless = f.bodiless().len();
        if near.is_none() || bodiless > 0 {
            let site = near.map(|s| (s.engine.clone(), s.supports));
            empty.push(format!("({:.0}, {:.0}): {site:?}, {bodiless} without a body", at.x, at.y));
        }
    }
    eprintln!("{empty:#?}");
    assert!(empty.is_empty(), "{} icons", empty.len());
}
