use crate::scenes::world::space::to_physics;
use blackbox_collision::CollisionWorld;

use super::{Residency, TileState};

impl Residency {
    pub(super) fn wanted_resident(&self) -> bool {
        // The map packs the camera is in or near count: a car must not start before the ground of a second world is there.
        self.wanted
            .iter()
            .chain(&self.mod_wanted)
            .all(|i| matches!(self.tiles.get(i), Some(TileState::Resident { .. })))
    }

    /// A tile the current zone wants that is not in yet.
    fn on_its_way(&self, tile: usize) -> bool {
        self.wanted_set.contains(&tile) && !matches!(self.tiles.get(&tile), Some(TileState::Resident { .. }))
    }

    /// Keep driving while distant scenery loads. Actual local collision packs must be resident;
    /// zone names need not have a corresponding tile. Old collision/props stay until the new zone loads.
    pub fn simulation_ready(&self, [x, y]: [f32; 2], margin: f32) -> bool {
        if !self.shared_ready || !self.has_zone {
            return false;
        }
        let point = to_physics(glam::Vec3::new(x, y, 0.0));
        // The grid of a second world lists the packs that are loaded, so it cannot say that one is missing: the packs the
        // camera is in or near must be in first.
        if self.dynamic_grid
            && !self.mod_wanted.iter().all(|i| matches!(self.tiles.get(i), Some(TileState::Resident { .. })))
        {
            return false;
        }
        match self.collision.resident_near(point, margin) {
            Some(true) => true,
            // The surroundings also name the collision of zones further on, which this zone does not load: a cell of
            // the grid is 64 m wide. The car waits only for what is on its way to this zone. It used to wait until
            // every tile the zone wants was in, far scenery too, and stood still at speed in front of a hole.
            Some(false) => {
                let mut missing = self.collision.missing_near(point, margin);
                !missing.any(|section| self.zones.tiles_of(section).any(|tile| self.on_its_way(tile)))
            }
            None => self.wanted_resident(),
        }
    }

    /// A helicopter can acquire a new slope only in the drivable section resident at the sample.
    pub(in crate::scenes::world) fn heli_section(&self, at: [f32; 2]) -> Option<u32> {
        let (section, tile) = self.zones.drivable_tile(at)?;
        matches!(self.tiles.get(&tile), Some(TileState::Resident { .. })).then_some(section)
    }

    /// The collision of the tiles that are resident now.
    pub fn collision(&self) -> &CollisionWorld {
        &self.collision
    }

    /// Invalidates cached environment captures after streaming or a visibility-set change.
    pub fn visual_revision(&self) -> u64 {
        self.visual_revision
    }

    /// A number that changes for as long as loading moves: a section arrived, or went to the GPU.
    pub fn progress(&self) -> u64 {
        self.progress
    }

    pub(super) fn note_progress(&mut self) {
        self.progress = self.progress.wrapping_add(1);
    }

    /// Whether the shared sets and every tile the current zone needs are resident.
    pub fn complete(&self) -> bool {
        self.shared_ready
            && self.has_zone
            && self.arrived.iter().all(|data| !self.wanted_set.contains(&data.index))
            && self.wanted_resident()
            && (self.lockstep || self.shared.stream.sharp())
    }

    /// The current zone, e.g. `D14`.
    pub fn zone(&self) -> Option<String> {
        self.zones.name()
    }

    /// (resident tiles, loading tiles, shared sets ready).
    pub fn counts(&self) -> (usize, usize, bool) {
        let resident = self.tiles.values().filter(|s| matches!(s, TileState::Resident { .. })).count();
        (resident, self.tiles.len() - resident, self.shared_ready)
    }
}

#[cfg(test)]
mod tests {
    use blackbox_collision::{CollisionPack, Grid, InstanceRef};

    use super::super::shadow_tests::fixture;
    use super::*;

    /// The fixture in zone A1, on ground whose cell names the collision of `sections`.
    fn on_ground_of(sections: &[u16]) -> Residency {
        let (mut residency, mut renderer) = fixture();
        let mut grid = Grid::empty([-2000.0, -2000.0], 64.0, 63, 63);
        for &section in sections {
            grid.add(InstanceRef::new(section, 0), [-2000.0, -2000.0], [2000.0, 2000.0]);
        }
        residency.collision = CollisionWorld::new(Some(grid));
        residency.update(&mut renderer, -400.0, 0.0);
        assert_eq!(residency.zone().as_deref(), Some("A1"));
        residency
    }

    fn arrive(residency: &mut Residency, section: u32) {
        let pack = CollisionPack { section, instances: vec![], articles: vec![], objects: vec![] };
        residency.collision.insert(pack);
    }

    #[test]
    fn a_helicopter_only_samples_resident_drivable_sections() {
        let mut residency = on_ground_of(&[101]);
        let at = [-400.0, 0.0];
        residency.tiles.insert(0, TileState::Requested);
        assert_eq!(residency.heli_section(at), None);
        let tile = TileState::Resident { resources: Default::default(), placed: vec![], packs: vec![] };
        residency.tiles.insert(0, tile);
        assert_eq!(residency.heli_section(at), Some(101));
        assert_eq!(residency.heli_section([5000.0, 5000.0]), None);
    }

    #[test]
    fn the_car_waits_for_the_ground_that_is_on_its_way() {
        let mut residency = on_ground_of(&[101]);
        residency.tiles.insert(0, TileState::Requested);
        assert!(!residency.simulation_ready([-400.0, 0.0], 20.0));
        let resident = TileState::Resident { resources: Default::default(), placed: vec![], packs: vec![101] };
        residency.tiles.insert(0, resident);
        arrive(&mut residency, 101);
        assert!(residency.simulation_ready([-400.0, 0.0], 20.0));
    }

    #[test]
    fn a_tile_that_is_not_even_asked_for_yet_is_on_its_way_too() {
        let mut residency = on_ground_of(&[101]);
        residency.tiles.remove(&0);
        assert!(!residency.simulation_ready([-400.0, 0.0], 20.0), "all request slots can be taken");
    }

    #[test]
    fn the_car_does_not_wait_for_a_section_this_zone_never_loads() {
        // 104 is in no list of A1, and distant scenery (103) is still loading.
        let mut residency = on_ground_of(&[101, 104]);
        arrive(&mut residency, 101);
        residency.tiles.insert(2, TileState::Requested);
        assert!(residency.simulation_ready([-400.0, 0.0], 20.0));
    }
}
