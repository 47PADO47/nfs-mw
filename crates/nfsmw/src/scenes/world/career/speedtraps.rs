//! The career's speed traps in free roam (`docs/specs/career-milestones.md` section 3.7,
//! `docs/specs/career-scripts-events.md` section 7.2). A trap is a place of the road: driving into it above the
//! trap's threshold completes it (bounty to the car, a challenge passed in its bin); only a trap that can still be
//! completed appears on the minimap and warns the player about a missed target.

use nfsmw_career::economy::cash::award_player_bounty;
use nfsmw_career::milestones::speedtrap::Crossing;
use nfsmw_career::phone::{BinMoment, bin_messages};

use crate::hud::{HudEvent, HudState, MapBlip, SPEED_CAMERA};
use crate::scenes::world::players::{LEAD, PlayerId};
use crate::scenes::world::{WorldScene, space};
use crate::settings::SpeedUnits;

/// How close the car has to come to a speed trap's place to be inside it when the record states no `Radius`. It does on
/// all 39: 20 m, 25 m on one and 30 m on two (`docs/formats/gameplay-races.md`).
const DEFAULT_RADIUS: f32 = 20.0;

/// The line the console log gets when a car drives into a speed camera: the speed it was judged at and the speed the camera asks, in the
/// units the player chose (`speed_units`). The camera asks more than a car does at the start of the career: its target is 130 to 320 km/h.
fn camera_line(passed: bool, kmh: f32, target_kmh: f32, units: SpeedUnits) -> String {
    let (speed, name) = units.of_kmh(kmh);
    let (target, _) = units.of_kmh(target_kmh);
    let verdict = if passed { "passed" } else { "too slow" };
    format!("speed camera: {verdict}, {speed:.0} {name}, target {target:.0} {name}")
}

/// The traps each player's car is inside, by key: a trap fires when a car enters it, not while it stays.
#[derive(Default)]
pub(in crate::scenes::world) struct TrapWatch {
    /// Per player, the keys of the traps that car was near last frame.
    inside: Vec<(PlayerId, Vec<u32>)>,
}

impl TrapWatch {
    /// The keys among `near` that `who`'s car was not near last frame; remembers `near` for its next frame.
    fn entered(&mut self, who: PlayerId, near: Vec<u32>) -> Vec<u32> {
        let was = self.inside_of(who);
        let entered = near.iter().copied().filter(|key| !was.contains(key)).collect();
        *was = near;
        entered
    }

    /// The keys `who`'s car was near last frame, empty on its first frame.
    fn inside_of(&mut self, who: PlayerId) -> &mut Vec<u32> {
        let at = match self.inside.iter().position(|(id, _)| *id == who) {
            Some(at) => at,
            None => {
                self.inside.push((who, Vec::new()));
                self.inside.len() - 1
            }
        };
        &mut self.inside[at].1
    }

    /// Forgets the cars that are no longer in the world (a guest that left co-op).
    fn keep(&mut self, present: &[PlayerId]) {
        self.inside.retain(|(id, _)| present.contains(id));
    }

    fn clear(&mut self) {
        self.inside.clear();
    }
}

/// The career record a trap's bounty goes to: the car that tripped it. The lead's car is the career's car; a guest's car
/// is its own record. `None` when that car has no record.
fn trap_credit(lead_handle: u32, guest_handle: Option<u32>, who: PlayerId) -> Option<u32> {
    if who == LEAD {
        return Some(lead_handle);
    }
    guest_handle
}

impl WorldScene {
    /// One frame of the speed traps: a trap a car has just driven into is judged at that car's speed.
    pub(super) fn career_speed_traps(&mut self) {
        let Some(data) = self.gameplay.clone() else { return };
        if self.race.is_some() || self.photo_shot.is_some() {
            self.career.traps.clear();
            return;
        }
        let present: Vec<PlayerId> = self.players.iter().map(|player| player.id).collect();
        self.career.traps.keep(&present);
        let cars: Vec<(PlayerId, glam::Vec3, f32)> = self
            .players
            .iter()
            .filter(|player| player.drive.has_sim())
            .map(|player| {
                let at = glam::Vec3::from(space::to_physics(player.drive.position()));
                (player.id, at, player.drive.speed().abs() * 3.6)
            })
            .collect();
        for (who, at, kmh) in cars {
            let near: Vec<u32> = data
                .speed_traps
                .iter()
                .filter(|trap| {
                    let radius = trap.radius.unwrap_or(DEFAULT_RADIUS);
                    trap.position.is_some_and(|p| p.with_y(0.0).distance(at.with_y(0.0)) < radius)
                })
                .map(|trap| trap.key)
                .collect();
            for key in self.career.traps.entered(who, near) {
                self.drive_into_trap(who, key, kmh);
            }
        }
    }

    /// The car of `who` drove into the trap `key` at `kmh`.
    fn drive_into_trap(&mut self, who: PlayerId, key: u32, kmh: f32) {
        let guest_handle = self.coop.as_ref().and_then(|coop| coop.guest_handle);
        let phone = &mut self.career.phone;
        let outcome = self.career.handle.with(|career| {
            let trap = career.traps.iter_mut().find(|trap| trap.key() == key)?;
            // The camera is retired as soon as the first player earns it.
            // A guest can cross the same gate in this very frame.
            if !trap.is_active() {
                return None;
            }
            let bin = trap.bin();
            let target = f32::from(trap.threshold_kmh());
            let crossing = trap.crossing(kmh);
            let Crossing::Passed { bounty, .. } = crossing else { return Some((crossing, 0, target)) };
            career.milestones.update_stat(nfsmw_career::milestones::StatType::SpeedtrapSpeed, kmh, true);
            let credit = trap_credit(career.settings.car_handle, guest_handle, who);
            if let Some(record) = credit.and_then(|handle| career.stable.career_for_handle_mut(handle)) {
                award_player_bounty(record, bounty);
            }
            career.blacklist.challenge_passed(bin, &key.to_string());
            let total = u32::try_from(career.stable.total_bounty()).unwrap_or(u32::MAX);
            career.blacklist.bounty_changed(total);
            let count = career.blacklist.bin(bin).map_or(0, |record| record.challenges.len());
            let count = u8::try_from(count).unwrap_or(u8::MAX);
            phone.queue_bin_messages(&mut career.settings.sms, bin_messages(bin, BinMoment::Challenges(count)));
            Some((crossing, bounty, target))
        });
        let Some((crossing, bounty, target)) = outcome.flatten() else { return };
        crate::parity::career_trace::record(
            "speed_camera",
            serde_json::json!({
                "key": key, "speed_kmh": kmh, "target_kmh": target, "passed": matches!(crossing, Crossing::Passed { .. }),
                "bounty": bounty,
            }),
        );
        match crossing {
            Crossing::Passed { speed_kmh, .. } => {
                log::info!("{}", camera_line(true, speed_kmh, target, SpeedUnits::current()));
                log::info!("career: speed trap {key:#x} passed at {speed_kmh:.0} km/h, bounty {bounty}");
                self.career.trap_photo = Some(crate::viewer::PhotoReport {
                    kind: crate::viewer::PhotoKind::SpeedTrap,
                    picture: None,
                    cash: 0,
                    time: 0.0,
                    speed: speed_kmh / 3.6,
                    time_left: 0.0,
                    bounty,
                });
                if who == LEAD {
                    self.hud_feed.push(HudEvent::SpeedTrap { kmh: speed_kmh, passed: true });
                }
            }
            Crossing::TooSlow => {
                log::info!("{}", camera_line(false, kmh, target, SpeedUnits::current()));
                if who == LEAD {
                    self.hud_feed.push(HudEvent::SpeedTrap { kmh, passed: false });
                }
            }
        }
    }

    /// Where the traps that can be completed now (armed and not done) are, in render space.
    pub(in crate::scenes::world) fn open_speed_traps(&self) -> Vec<glam::Vec3> {
        let Some(data) = self.gameplay.as_ref() else { return Vec::new() };
        let active: Vec<u32> = self
            .career
            .handle
            .with(|career| career.traps.iter().filter(|t| t.is_active()).map(|t| t.key()).collect())
            .unwrap_or_default();
        let open = data.speed_traps.iter().filter(|trap| active.contains(&trap.key));
        open.filter_map(|trap| trap.position).map(|position| space::to_render(position.to_array())).collect()
    }

    /// Appends the minimap icons of the traps that can be completed now.
    pub(in crate::scenes::world) fn speed_trap_blips(&self, hud: &mut HudState) {
        let first = hud.blips.len();
        for at in self.open_speed_traps() {
            hud.blips.push(MapBlip { style: SPEED_CAMERA, position: [at.x, at.y], active: false, heading: None });
        }
        if let Some(at) = hud.minimap {
            super::super::hud_map_icons::sort_cameras(&mut hud.blips[first..], at.position.into());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[ignore = "needs installed bin 15 camera and world data"]
    fn installed_speed_camera_photo_records_the_measured_crossing_once() {
        use crate::career::{Career, CareerData, CareerHandle};
        use nfsmw_career::blacklist::enter_first_bin;
        use nfsmw_career::milestones::StatType;

        let dir = game_install::GameDir::open(std::env::var_os("NFSMW_GAME_DIR").unwrap()).unwrap();
        let data = CareerData::cached(&dir).unwrap();
        let mut career = Career::new("CAMERA", data.clone(), &Default::default()).unwrap();
        enter_first_bin(&mut career.settings, &mut career.blacklist, &mut career.milestones, &mut career.traps);
        let key = career.traps.iter().find(|trap| trap.bin() == 15).unwrap().key();
        let locked = career.traps.iter().find(|trap| !trap.is_active() && !trap.done()).unwrap().key();
        let handle = CareerHandle::default();
        handle.set(career);
        let mut scene = WorldScene::open(
            &dir,
            crate::scenes::world::Options {
                at: None,
                height: 40.0,
                heading: 0.0,
                pitch: 0.0,
                fog_distance: 1500.0,
                wait_for_load: false,
                drive: None,
            },
        )
        .unwrap();
        scene.set_career(handle.clone(), None);
        let visible = |scene: &WorldScene| {
            let mut hud = HudState::default();
            scene.speed_trap_blips(&mut hud);
            let record = scene.gameplay.as_ref().unwrap().speed_traps.iter().find(|t| t.key == key).unwrap();
            let at = space::to_render(record.position.unwrap().to_array());
            hud.blips.iter().any(|b| b.style == SPEED_CAMERA && b.position == [at.x, at.y])
        };
        assert!(visible(&scene));
        crate::hud::set_mod_message("Other notice", crate::hud::ModMessageTone::Info, 3.0);
        let notice = crate::hud::mod_message_line();
        scene.drive_into_trap(LEAD, locked, 350.0);
        assert_eq!(crate::hud::mod_message_line(), notice);
        assert!(scene.hud_feed.events().is_empty());
        assert!(scene.career.trap_photo.is_none());
        scene.drive_into_trap(LEAD, key, 130.0);
        assert!(matches!(scene.hud_feed.events(), [HudEvent::SpeedTrap { passed: false, .. }]));
        assert!(visible(&scene), "a missed target stays on the map");
        assert!(scene.career.trap_photo.is_none());
        assert_eq!(crate::hud::mod_message_line(), notice);
        scene.hud_feed.begin_frame();
        let kmh = 185.17506;
        scene.drive_into_trap(LEAD, key, kmh);
        assert_eq!(crate::hud::mod_message_line(), notice);
        crate::hud::hide_mod_message();
        assert!(matches!(scene.hud_feed.events(), [HudEvent::SpeedTrap { passed: true, .. }]));
        let report = scene.career.trap_photo.take().unwrap();
        assert_eq!(report.speed, kmh / 3.6);
        check_photo_playback(report);
        assert!(!visible(&scene), "the successful photo retires the camera");
        scene.hud_feed.begin_frame();
        scene.drive_into_trap(LEAD, key, kmh + 5.0);
        assert!(!crate::hud::mod_message_up(), "a completed camera stays silent");
        assert!(scene.hud_feed.events().is_empty());
        assert!(scene.career.trap_photo.is_none());
        let bytes = handle.with(|career| career.profile_bytes()).unwrap();
        let loaded = Career::from_profile_bytes("CAMERA", &bytes, data).unwrap();
        let trap = loaded.traps.iter().find(|trap| trap.key() == key).unwrap();
        assert_eq!(trap.flags(), 5);
        assert!((trap.recorded_mps() - 51.43793).abs() < 0.001);
        assert_eq!(loaded.milestones.stat(StatType::SpeedtrapSpeed).best, Some(kmh));
        assert_eq!(loaded.blacklist.bin(15).unwrap().challenges.len(), 1);
    }

    fn check_photo_playback(report: crate::viewer::PhotoReport) {
        use crate::viewer::Scene;
        let mut fixture = crate::scenes::world::open_arrest_fixture().expect("installed car");
        let world = &mut fixture.scene;
        world.career.trap_photo = Some(report);
        assert!(world.take_trap_photo().is_some());
        assert!(world.take_trap_photo().is_none());
        assert!(!world.owns_soundtrack(), "free-roam photos must leave music alone");
        assert!(world.photo_driving());
        world.step_photo_shot(0.74);
        assert!(world.photo_lens(1.7).is_none());
        world.step_photo_shot(0.01);
        let start = world.photo_lens(1.7).expect("camera cut");
        assert!(!world.photo_driving());
        world.step_photo_shot(0.75);
        let held = world.photo_lens(1.7).unwrap();
        assert!(held.position.is_finite() && start.position.distance(held.position) > 0.01);
        world.photo_moment(crate::viewer::PhotoMoment::Taken { won: false, calm: false });
        assert!(world.advance_presentation(0.1), "the picture settles from the flash");
        world.photo_moment(crate::viewer::PhotoMoment::Dismissed);
        assert!(world.photo_lens(1.7).is_none() && !world.photo_driving());
    }

    #[test]
    fn a_trap_fires_when_entered_and_not_while_the_car_stays() {
        let mut watch = TrapWatch::default();
        assert_eq!(watch.entered(LEAD, vec![7]), vec![7]);
        assert!(watch.entered(LEAD, vec![7]).is_empty(), "still inside");
        assert!(watch.entered(LEAD, Vec::new()).is_empty(), "left");
        assert_eq!(watch.entered(LEAD, vec![7, 9]), vec![7, 9], "both entered again");
    }

    #[test]
    fn each_car_watches_its_own_traps() {
        let guest = PlayerId(1);
        let mut watch = TrapWatch::default();
        assert_eq!(watch.entered(LEAD, vec![7]), vec![7]);
        assert_eq!(watch.entered(guest, vec![7]), vec![7], "the guest enters the same trap on its own");
        assert!(watch.entered(LEAD, vec![7]).is_empty());
        assert!(watch.entered(guest, vec![7]).is_empty());
    }

    #[test]
    fn a_car_that_left_the_world_is_forgotten() {
        let guest = PlayerId(1);
        let mut watch = TrapWatch::default();
        watch.entered(guest, vec![7]);
        watch.keep(&[LEAD]);
        assert_eq!(watch.entered(guest, vec![7]), vec![7], "entered again after rejoining");
    }

    #[test]
    fn the_console_line_names_the_speed_and_the_target_in_the_players_units() {
        assert_eq!(
            camera_line(false, 143.2, 180.0, SpeedUnits::Metric),
            "speed camera: too slow, 143 km/h, target 180 km/h"
        );
        assert_eq!(
            camera_line(true, 214.0, 180.0, SpeedUnits::Metric),
            "speed camera: passed, 214 km/h, target 180 km/h"
        );
        assert_eq!(
            camera_line(false, 143.0, 225.0, SpeedUnits::Imperial),
            "speed camera: too slow, 89 mph, target 140 mph",
            "both in miles per hour for an imperial player"
        );
    }

    #[test]
    fn lead_trap_credits_the_lead_car() {
        assert_eq!(trap_credit(7, Some(9), LEAD), Some(7));
        assert_eq!(trap_credit(7, None, LEAD), Some(7));
    }

    #[test]
    fn guest_trap_credits_the_guest_car() {
        assert_eq!(trap_credit(7, Some(9), PlayerId(1)), Some(9));
    }

    #[test]
    fn guest_without_a_record_credits_nothing() {
        assert_eq!(trap_credit(7, None, PlayerId(1)), None);
    }
}
