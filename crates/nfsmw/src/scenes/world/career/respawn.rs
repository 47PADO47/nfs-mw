//! Where the car returns to after a bust in a career (`docs/specs/busted-aftermath.md` section 7): the respawn marker of
//! the last safe house the player visited, else of the last zone of any kind. Free roam resumes there once the player
//! leaves the safe house menu.
//!
//! Retain both the exit position and heading through streaming, including a return to a running world.
//! See docs/specs/world-return-radio-and-rides.md.

use glam::Vec3;

use super::WorldScene;
use crate::scenes::world::entry_zones::ZoneKind;
use crate::scenes::world::players::tether;
use crate::scenes::world::road::Spawn;

/// How far behind the lead the guests are put after the lead's respawn, in metres (as a co-op guest joins).
const GUEST_BEHIND_M: f32 = 12.0;

/// The place a guest is put at behind a lead at `position` facing `heading` (radians from +X, render space).
fn guest_spot(position: Vec3, heading: f32) -> Vec3 {
    let forward = Vec3::new(heading.cos(), heading.sin(), 0.0);
    tether::behind(position, forward, GUEST_BEHIND_M)
}

/// The respawn markers the player has visited, in render space.
#[derive(Debug, Default, Clone, Copy, PartialEq)]
pub(in crate::scenes::world) struct Respawns {
    /// The marker of the last visited zone of any kind (`+0x108`).
    pub home: Option<Spawn>,
    /// The marker of the last visited safe house (`+0x10C`).
    pub safe_house: Option<Spawn>,
    /// Leaving a safe house or returning after a bust: the car goes to the marker when the game runs again.
    pub pending: bool,
    /// The lead was moved to a marker: the guests follow once the lead stands on the road.
    pub guests_behind: bool,
}

impl Respawns {
    /// The player engaged a zone whose respawn marker is `marker`.
    pub fn visit(&mut self, kind: ZoneKind, marker: Option<Spawn>) {
        let Some(marker) = marker else { return };
        self.home = Some(marker);
        if kind == ZoneKind::SafeHouse {
            self.safe_house = Some(marker);
        }
    }

    /// Where a car released from the safe house menu starts: the safe house marker, else the last zone's.
    pub fn target(&self) -> Option<Spawn> {
        self.safe_house.or(self.home)
    }
}

impl WorldScene {
    /// Remembers the respawn marker of the zone called `name`, which the player engaged.
    pub(in crate::scenes::world) fn career_visit_zone(&mut self, kind: ZoneKind, name: &str) {
        let marker = self.entry.zones.zones.iter().find(|zone| zone.name == name).and_then(|zone| zone.respawn);
        self.career.respawn.visit(kind, marker);
    }

    /// The world starts from the safe house menu that stood before it (Resume Career, the first visit): the car goes to the
    /// respawn marker of the safe house `zone` the player came to, else to the career's start point, which is the marker
    /// the original falls back to when no zone was visited (`career-safehouse-2.md` section 9.3).
    pub fn start_at_safe_house(&mut self, zone: Option<&str>, last_house: Option<&str>) {
        // Leaving a car lot loads a fresh world. Keep the house for a later bust.
        if let Some(name) = last_house.filter(|name| Some(*name) != zone) {
            self.career_visit_zone(ZoneKind::SafeHouse, name);
        }
        let visited = zone.and_then(|name| self.entry.zones.zones.iter().find(|z| z.name == name));
        if let Some(zone) = visited {
            self.career.respawn.visit(zone.kind, zone.respawn);
        }
        let Some(spawn) = visited.and_then(|zone| zone.respawn).or(self.entry.zones.career_start) else {
            return log::warn!("career: no safe house marker or start point, the car starts where the world puts it");
        };
        let at = spawn.position;
        (self.camera.position.x, self.camera.position.y) = (at.x, at.y);
        if let Some(drive) = self.players.lead_mut() {
            drive.respawn_at(spawn);
            self.career.respawn.guests_behind = true;
            return;
        }
        // start_driving consumes the pending marker after it creates the driver.
        self.career.pending_jump = Some(crate::career::JumpPoint { at, heading: Some(spawn.heading), chase: false });
    }

    /// The world starts with the car at a milestone's or a bounty place's spawn point from the rap sheet's pages
    /// (`career-rapsheet-2.md` section 5.1): exactly on the marker, facing its `Rotation`, stopped, as a garage exit is
    /// put on its marker. A point without a heading puts the car on the road nearest it, as a respawn does. A milestone's or a
    /// bounty place's point then starts a chase there (`jump_chase.rs`).
    pub fn start_at_point(&mut self, point: crate::career::JumpPoint) -> bool {
        let at = point.xy();
        (self.camera.position.x, self.camera.position.y) = (at[0], at[1]);
        if self.players.lead().is_none() {
            // A new world has no car yet: it is put on the point when it is made, and its chase is armed then.
            self.career.pending_jump = Some(point);
            log::info!("career: the car will start at ({:.0}, {:.0})", at[0], at[1]);
            return true;
        }
        // The running world fades to black first; the car moves under the black (`jump_fade.rs`).
        self.begin_jump_fade(point);
        true
    }

    /// Moves the car to a jump's point, and arms its chase.
    pub(in crate::scenes::world) fn move_to_point(&mut self, point: crate::career::JumpPoint) {
        let at = point.xy();
        let Some(drive) = self.players.lead_mut() else { return };
        match point.heading {
            Some(heading) => drive.respawn_at(crate::scenes::world::road::Spawn { position: point.at, heading }),
            None => drive.respawn_near(at, None),
        }
        self.career.respawn.guests_behind = true;
        if point.chase {
            self.arm_jump_chase();
        }
        log::info!("career: the car jumps to ({:.0}, {:.0})", at[0], at[1]);
    }

    pub(in crate::scenes::world) fn return_from_safe_house(&mut self) {
        self.career.respawn.pending = true;
        self.restore_roaming_weather();
    }

    /// The game runs again after the safe house menu or a paid bust: the car goes to the respawn marker.
    pub(super) fn career_respawn(&mut self) {
        self.career_guests_behind_lead();
        if !std::mem::take(&mut self.career.respawn.pending) {
            return;
        }
        let Some(spawn) = self.career.respawn.target().or(self.entry.zones.career_start) else { return };
        let Some(drive) = self.players.lead_mut() else {
            self.career.respawn.pending = true;
            return;
        };
        drive.respawn_at(spawn);
        self.career.respawn.guests_behind = true;
    }

    /// Once the lead stands on the road after a move to a marker, every guest is put 12 m behind it, facing the lead's
    /// heading. The lead's road is only known when its placement ends, so the guests wait for it.
    fn career_guests_behind_lead(&mut self) {
        if !self.career.respawn.guests_behind {
            return;
        }
        let Some(lead) = self.players.lead().filter(|drive| drive.has_sim() && drive.waiting_for_road().is_none())
        else {
            return;
        };
        let heading = lead.heading();
        let spot = guest_spot(lead.position(), heading);
        self.career.respawn.guests_behind = false;
        // A guest the chase still hunts drives on: only the busted lead went to the marker (`docs/specs/coop-career.md`
        // section 5).
        let chase = self.coop.as_ref().map(|session| &session.chase);
        for guest in self.players.guests_mut() {
            if chase.is_some_and(|chase| chase.is_chased(guest.id)) {
                continue;
            }
            guest.drive.respawn_near([spot.x, spot.y], Some(heading));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn marker(x: f32, y: f32, heading: f32) -> Spawn {
        Spawn { position: Vec3::new(x, y, 4.0), heading }
    }

    #[test]
    fn a_safe_house_marker_wins_over_the_last_zone() {
        let mut respawns = Respawns::default();
        respawns.visit(ZoneKind::SafeHouse, Some(marker(1.0, 2.0, 1.3)));
        respawns.visit(ZoneKind::CarLot, Some(marker(9.0, 9.0, 1.3)));
        assert_eq!(respawns.home, Some(marker(9.0, 9.0, 1.3)));
        assert_eq!(respawns.target(), Some(marker(1.0, 2.0, 1.3)));
    }

    #[test]
    fn without_a_safe_house_the_last_zone_is_the_target() {
        let mut respawns = Respawns::default();
        assert_eq!(respawns.target(), None);
        respawns.visit(ZoneKind::AutoShop, Some(marker(5.0, 6.0, 1.3)));
        assert_eq!(respawns.target(), Some(marker(5.0, 6.0, 1.3)));
    }

    #[test]
    fn a_zone_without_a_marker_remembers_nothing() {
        let mut respawns = Respawns::default();
        respawns.visit(ZoneKind::SafeHouse, None);
        assert_eq!(respawns, Respawns::default());
    }

    #[test]
    fn a_guest_stands_12_metres_behind_the_lead() {
        let spot = guest_spot(Vec3::new(10.0, 0.0, 1.5), 0.0);
        assert!((spot - Vec3::new(-2.0, 0.0, 1.5)).length() < 1e-4, "{spot:?}");
        let spot = guest_spot(Vec3::new(10.0, 0.0, 1.5), std::f32::consts::FRAC_PI_2);
        assert!((spot - Vec3::new(10.0, -12.0, 1.5)).length() < 1e-3, "{spot:?}");
    }
}

#[cfg(test)]
#[path = "respawn_installed_tests.rs"]
mod installed_tests;
