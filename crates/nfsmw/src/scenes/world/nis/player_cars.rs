//! The NIS player's side of the scene's cars: linking the car channels to the world's cars, their poses, and where
//! they are left when the scene ends.

use glam::{Quat, Vec3};

use super::{CarMemory, CarSpot, CopWait, NisPlayer, Playing, Target};

impl NisPlayer {
    pub fn car_motion(&self, target: Target) -> Option<(super::super::car_events::CarMotion, f32)> {
        let playing = self.play.as_ref()?;
        let slot = playing.links.as_ref()?.iter().find(|(_, linked)| *linked == target)?.0;
        let mut motion = playing.motion[slot];
        // The prologue's daylight encounters light the player's BMW alone. Police and
        // traffic keep their own controls. An explicit channel switch always wins.
        if slot < super::super::cars::CAR_SLOTS / 2 {
            let daylight = ["IntroNis05", "IntroNis10", "EndingNis03"]
                .iter()
                .any(|scene| playing.name.eq_ignore_ascii_case(scene));
            if daylight || self.player_stays || playing.name.eq_ignore_ascii_case("IntroNisDD") {
                motion.lights.get_or_insert((false, !daylight || target == Target::Player));
            }
        }
        Some((motion, playing.run.elapsed()))
    }

    /// The primary channel also supplies a cue when a custom starting slot has no curve.
    pub fn player_rev(&self) -> Option<nfsmw_data::sound::NisRev> {
        self.actor_rev(Target::Player).or_else(|| {
            let playing = self.play.as_ref().filter(|_| self.player_stays)?;
            playing.revs.as_ref()?.sample(0, playing.run.elapsed())
        })
    }

    pub(in crate::scenes::world::nis) fn actor_for(&self, system: u32) -> Option<Target> {
        let slot = super::super::car_events::slot_of(system)?;
        self.play.as_ref()?.links.as_ref()?.iter().find(|(i, _)| *i == slot).map(|p| p.1)
    }

    pub fn actor_rev(&self, target: Target) -> Option<nfsmw_data::sound::NisRev> {
        let playing = self.play.as_ref()?;
        let slot = playing.links.as_ref()?.iter().find(|(_, linked)| *linked == target)?.0;
        playing.revs.as_ref()?.sample(slot, playing.run.elapsed())
    }

    /// Whether a scene plays and its car channels still wait for their real cars (see [`NisPlayer::set_links`]).
    pub fn needs_links(&self) -> bool {
        self.play.as_ref().is_some_and(|playing| playing.links.is_none())
    }

    /// Gives the playing scene's car channels their real cars. Called once per scene: a channel missing from `links`
    /// stays off. Does nothing when no scene plays.
    pub fn set_links(&mut self, links: Vec<(usize, Target)>) {
        if let Some(playing) = self.play.as_mut() {
            playing.links = Some(links);
        }
    }

    /// The cop channels of the playing scene still waiting for a police car, in slot order. Empty when none waits or no
    /// scene plays.
    pub fn cop_waiting(&self) -> &[usize] {
        self.play.as_ref().map_or(&[][..], |playing| playing.cop_wait.slots())
    }

    /// Makes the cop channels `slots` of the playing scene wait for a police car (see [`CopWait`]). Called once per scene,
    /// after [`NisPlayer::set_links`]. Does nothing when no scene plays.
    pub fn wait_for_cops(&mut self, slots: Vec<usize>) {
        if let Some(playing) = self.play.as_mut() {
            playing.cop_wait = CopWait::new(slots);
        }
    }

    /// Gives the waiting cop channel `slot` its real car: the channel is linked and no longer waits.
    pub fn link_waiting_cop(&mut self, slot: usize, target: Target) {
        let Some(playing) = self.play.as_mut() else { return };
        playing.cop_wait.resolve(slot);
        if let Some(links) = playing.links.as_mut() {
            links.push((slot, target));
        }
    }

    /// The traffic indices of the police cars the linked channels take: the cars the scene borrows or spawns.
    pub fn linked_cars(&self) -> Vec<usize> {
        let Some(links) = self.play.as_ref().and_then(|playing| playing.links.as_ref()) else { return Vec::new() };
        links
            .iter()
            .filter_map(|&(_, target)| match target {
                Target::Traffic(index) | Target::Spawned(index) => Some(index),
                Target::Player => None,
            })
            .collect()
    }

    /// Spends `dt` real seconds on the waiting cop channels. Returns the channels that give up now, once their time is
    /// up (see [`CopWait::tick`]).
    pub fn tick_cop_wait(&mut self, dt: f32) -> Vec<usize> {
        self.play.as_mut().map_or_else(Vec::new, |playing| playing.cop_wait.tick(dt))
    }

    /// Each car channel of the playing scene with its slot and its pose now, in render space and before the ground lift.
    /// Empty when no scene plays.
    pub fn car_slots(&self) -> Vec<(usize, CarSpot)> {
        let Some(playing) = self.play.as_ref() else { return Vec::new() };
        let time = playing.run.scene_time();
        playing.cars.iter().map(|car| (car.slot, car.spot(&playing.anchor, time))).collect()
    }

    /// The linked cars' poses now, in render space and before the ground lift. Empty when no scene plays or none is
    /// linked.
    pub fn car_spots(&self) -> Vec<(Target, CarSpot)> {
        self.play.as_ref().map_or_else(Vec::new, Playing::spots)
    }

    pub(in crate::scenes::world::nis) fn collision_sample(
        &self,
        (time, motion): super::super::opening_crash::Tick,
    ) -> Vec<super::super::opening_crash::Sample> {
        let Some(scene) = self.play.as_ref() else { return Vec::new() };
        let links = scene.links.as_deref().unwrap_or_default();
        scene.spots_at(links, time).map(|(slot, target, spot)| (target, spot, motion[slot])).collect()
    }

    /// The playing scene's memory of its cars; `None` when no scene plays.
    pub fn car_memory(&mut self) -> Option<&mut CarMemory> {
        self.play.as_mut().map(|playing| &mut playing.memory)
    }

    /// The linked cars' poses where the last scene ended, once: the next call gives `None` until another scene ends.
    pub fn take_final_cars(&mut self) -> Option<Vec<(Target, CarSpot)>> {
        self.final_cars.take()
    }

    /// Whether the scene that plays is a race's start, which leaves the player's car on its grid slot (see
    /// [`NisPlayer::keep_player_in_place`]).
    pub fn race_start_scene(&self) -> bool {
        self.player_stays && self.play.is_some()
    }

    /// The car the camera's car-space keys follow: the car of channel [`CAMERA_SLOT`] as it stands on the road, or the
    /// channel's own pose until the car is placed. `None` when no scene plays or the scene has no such channel.
    pub fn camera_car(&self) -> Option<CarSpot> {
        let playing = self.play.as_ref()?;
        if playing.memory.camera_car.is_some() {
            return playing.memory.camera_car;
        }
        let slot = camera_slot();
        let car = playing.cars.iter().find(|car| car.slot == slot)?;
        Some(car.spot(&playing.anchor, playing.run.scene_time()))
    }

    /// The linked car the camera follows: the player's, or the camera channel's in a scene without the player.
    pub(in crate::scenes::world::nis) fn camera_target(&self) -> Option<Target> {
        let links = self.play.as_ref()?.links.as_ref()?;
        let player = links.iter().find(|&&(_, target)| target == Target::Player);
        player.or_else(|| links.iter().find(|&&(slot, _)| slot == camera_slot())).map(|&(_, target)| target)
    }

    /// The car's frame for the camera's points now: its position, and its rotation or the one it had when the shot
    /// began, for a key that keeps it (`docs/specs/nis-events-3.md` section 4).
    pub fn camera_frame(&self) -> Option<(Vec3, Quat)> {
        let spot = self.camera_car()?;
        let kept = || {
            let sample = self.sample().filter(|sample| sample.keeps_orientation)?;
            self.play.as_ref()?.memory.shot_car.filter(|&(shot, _)| shot == sample.shot)
        };
        Some((spot.position, kept().map_or(spot.rotation, |(_, rotation)| rotation)))
    }

    /// Stands the camera's car at `spot`: its placed pose, about its centre of gravity. Once per frame.
    pub(in crate::scenes::world::nis) fn set_camera_car(&mut self, spot: CarSpot) {
        let shot = self.sample().map(|sample| sample.shot);
        if let Some(playing) = self.play.as_mut() {
            playing.memory.camera_car = Some(spot);
            if shot != playing.memory.shot_car.map(|(shot, _)| shot) {
                playing.memory.shot_car = shot.map(|shot| (shot, spot.rotation));
            }
        }
    }

    /// The overlay byte of the camera key now (`blackbox_chunk::ice::Key::overlay`); `None` with no camera sample.
    pub fn camera_overlay(&self) -> Option<u8> {
        self.sample().map(|sample| sample.overlay)
    }

    /// The playing scene's time, seconds; `None` when no scene plays.
    pub fn scene_time(&self) -> Option<f32> {
        self.play.as_ref().map(|playing| playing.run.scene_time())
    }

    /// Leaves the player's car where it was when the scene that plays or loads ends: the scene's last pose of it is not
    /// handed back (a race's intro, whose car never left its grid slot). Cleared by the next [`NisPlayer::play`].
    pub fn keep_player_in_place(&mut self) {
        self.player_stays = true;
    }
}

/// The linked cars handed back at a scene's end: all of them, or without the player's car when it stays in place.
pub(super) fn handed_back(spots: Vec<(Target, CarSpot)>, player_stays: bool) -> Vec<(Target, CarSpot)> {
    match player_stays {
        true => spots.into_iter().filter(|&(target, _)| target != Target::Player).collect(),
        false => spots,
    }
}

/// The channel slot the camera's car-space keys follow. Which car the original's camera follows is not in the specs;
/// `NFSMW_NIS_CAMERA_SLOT` overrides the choice for comparing captures with the original.
pub(super) fn camera_slot() -> usize {
    std::env::var("NFSMW_NIS_CAMERA_SLOT").ok().and_then(|value| value.parse().ok()).unwrap_or(CAMERA_SLOT)
}

/// The default slot of [`camera_slot`]: `car1`.
pub const CAMERA_SLOT: usize = 0;

impl Playing {
    /// Whether channel `slot` has a car: linked to one, or not linked yet (the events of a scene that has not linked
    /// its cars keep their effect until it does).
    pub(super) fn has_car(&self, slot: usize) -> bool {
        self.links.as_ref().is_none_or(|links| links.iter().any(|&(linked, _)| linked == slot))
    }
}
