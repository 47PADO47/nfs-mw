//! Small state accessors and setters of [`AiCar`], kept out of `car.rs` to keep that file short.

use super::*;

impl AiCar {
    pub(in crate::scenes::world::ai) fn is_drag_traffic(&self) -> bool {
        self.cruise.scripted_target.is_some()
    }

    /// The second crossing stimulus stops a traffic character without detaching its trailer.
    pub(in crate::scenes::world::ai) fn stop_drag_traffic(&mut self) {
        if self.is_drag_traffic() {
            self.cruise.street = 0.0;
            self.cruise.highway = 0.0;
            self.speed = 0.0;
        }
    }

    pub(in crate::scenes::world::ai) fn scene_treads(&self, pose: CarPose) -> ([Vec3; 4], f32, bool) {
        self.rig.scene_treads(&self.sim, pose)
    }

    pub(in crate::scenes::world::ai) fn scene_spec(&self) -> &blackbox_vehicle::VehicleSpec {
        self.sim.scene_spec()
    }

    pub(in crate::scenes::world::ai) fn scene_sim(&mut self) -> &mut CarSim {
        &mut self.sim
    }

    /// Makes this car a roadblock car: it stays where it was placed with the brakes on.
    pub fn set_roadblock(&mut self) {
        self.patrol = false;
        self.roadblock = true;
        self.breaker_stop = true;
        self.sim.collision_role.cop = true;
        self.sim.collision_goal = Some(super::ROADBLOCK_GOAL);
        if self.damage.is_none() {
            self.damage = Some(CopDamage::for_model(&self.name, self.sim.events.as_ref().map(|e| e.spec())));
        }
    }

    /// What a cop's own driving does this think, for the pursuit trace: `reverse` (a stuck reverse), `ram` (a goal's
    /// drive to its slot), `close`, `turnaround` or `road`, with the road action's speed limit. `None` for a car that is
    /// not a chase cop.
    pub(in crate::scenes::world) fn cop_drive_trace(&self) -> Option<(&'static str, f32)> {
        let Role::Cop(cop) = &self.role else { return None };
        let ram = self.goal.get().command().is_some() && cop.ram_allowed;
        let action = match (self.driver.reverse_override_left() > 0.0, ram) {
            (true, _) => "reverse",
            (false, true) => "ram",
            (false, false) => cop.trace_action(),
        };
        Some((action, cop.speed_limit()))
    }

    /// Whether the car's gearbox is in reverse, for the pursuit trace.
    pub(in crate::scenes::world) fn in_reverse_gear(&self) -> bool {
        self.sim.driver_view().gear_is_reverse
    }

    /// The avoidance radius the car advertises to the other cars' neighbourhood tests (spec
    /// `ai-pursuit-obstacle-selection.md`, avoidable neighbourhood): a cop's or racer's last road look-ahead, a traffic
    /// car's (or a patrol's) traffic look-ahead, and the default for a roadblock car, which never sets one.
    pub fn avoid_radius(&self) -> f32 {
        if self.roadblock {
            return blackbox_roads::DEFAULT_AVOID_RADIUS;
        }
        match &self.role {
            Role::Cop(cop) => cop.avoid_radius(),
            Role::Racer(racer) => racer.avoid_radius(),
            Role::Traffic => self.avoidable_radius,
        }
    }

    /// Whether this car is part of a roadblock (and so holds its place).
    pub fn is_roadblock(&self) -> bool {
        self.roadblock
    }

    /// Puts this roadblock car in the standing roadblock `group`.
    pub fn set_roadblock_group(&mut self, group: u32) {
        self.roadblock_group = group;
    }

    /// The standing roadblock this car belongs to, if any.
    pub fn roadblock_group(&self) -> Option<u32> {
        (self.roadblock && self.roadblock_group != 0).then_some(self.roadblock_group)
    }

    /// The car's identity for the roadblock and the pursuit: its entity id in the world, stable for the car's life and
    /// independent of render-side work such as model uploads (`docs/specs/multiplayer/determinism.md`, D5).
    pub fn key(&self) -> u32 {
        self.entity
    }

    /// Gives the car its entity id as it joins the world (`TrafficWorld::admit`).
    pub(in crate::scenes::world::ai) fn set_entity(&mut self, entity: u32) {
        self.entity = entity;
        self.manners = super::Manners::new(entity, self.tractor);
    }

    /// A roadblock car joins the chase as an ordinary pursuit cop, as the cheat rule recruits it (`AIPursuit` takes the
    /// nearest car of the roadblock into its own list). It keeps its place, speed and damage and is driven by the
    /// pursuit from the next step. Returns whether it was a roadblock car that could join.
    pub(in crate::scenes::world::ai) fn recruit_to_pursuit(
        &mut self,
        car: super::cop::CopCar,
        player: blackbox_vehicle::performance::Performance,
        net: &blackbox_roads::RoadNetwork,
        index: &blackbox_roads::SegmentIndex,
    ) -> bool {
        if !self.roadblock || self.is_wrecked() {
            return false;
        }
        self.roadblock = false;
        self.roadblock_group = 0;
        self.breaker_stop = false;
        self.patrol = true;
        let joined = self.join_pursuit(car, player, net, index);
        self.patrol = false;
        joined
    }

    /// Who asked for the car, and whether it stands where it was put.
    pub(in crate::scenes::world::ai) fn stay(&self) -> Stay {
        self.stay
    }

    pub(in crate::scenes::world::ai) fn set_stay(&mut self, stay: Stay) {
        self.stay = stay;
    }

    /// The car stands where the player parked it, with the brakes on.
    pub(in crate::scenes::world::ai) fn is_parked(&self) -> bool {
        self.stay == Stay::Parked
    }

    /// A parked car joins the traffic, from a cursor in the lane beside it.
    pub(in crate::scenes::world::ai) fn drive_off(&mut self, mut nav: RoadNav) {
        nav.half_width = self.half.0;
        self.target = nav.position;
        self.nav = nav;
        self.manners.reset();
        self.idle = 0.0;
        self.stay = Stay::Drives;
        self.cruise.sets_off = true;
    }

    pub(in crate::scenes::world::ai) fn half_length(&self) -> f32 {
        self.half.1
    }

    pub fn set_breaker_stop(&mut self, stop: bool) {
        self.breaker_stop = stop;
    }

    pub fn pose(&self, alpha: f32) -> CarPose {
        self.previous.lerp(&self.current, alpha)
    }

    /// Re-seats a standing car on the ground under its four wheels (a roadblock car). False leaves its first seat.
    pub(in crate::scenes::world::ai) fn seat_on_wheels(&mut self, ground: &dyn blackbox_vehicle::Ground) -> bool {
        if !self.sim.seat_on_wheels(ground) {
            return false;
        }
        self.current = self.sim.pose();
        self.previous = self.current;
        true
    }

    /// The pose the car is drawn at: the NIS scene's pose while a scene drives it, otherwise the physics pose at `alpha`.
    pub fn render_pose(&self, alpha: f32) -> CarPose {
        self.nis_pose.unwrap_or_else(|| self.pose(alpha))
    }

    /// Sets the pose a NIS scene gives the car, or clears it with `None`.
    pub fn set_nis_pose(&mut self, pose: Option<CarPose>) {
        self.nis_pose = pose;
        if pose.is_none() {
            self.nis_look = NisLook::default();
        }
    }

    pub(in crate::scenes::world::ai) fn nis_ground_lift(&self) -> f32 {
        self.sim.nis_ground_lift()
    }

    pub(in crate::scenes::world::ai) fn nis_geometry(&self) -> (f32, f32, [bool; 4]) {
        self.sim.nis_geometry()
    }

    pub(in crate::scenes::world::ai) fn set_nis_body_tilt(&mut self, tilt: glam::Quat) {
        self.nis_look.tilt = tilt;
    }

    /// The police lights and the head lights a NIS scene sets (`ENISLights`), `None` for the car's own.
    pub(in crate::scenes::world::ai) fn set_nis_lights(&mut self, lights: Option<(bool, bool)>) {
        self.nis_look.lights = lights;
    }

    /// Whether the light bar flashes: the scene's choice while it sets one, else the car's police state.
    pub(in crate::scenes::world::ai) fn shows_emergency(&self) -> bool {
        self.nis_look.lights.map_or_else(|| self.emergency_lights(), |(cop, _)| cop && self.is_police())
    }

    /// Repairs the car's damage for a NIS scene.
    pub(in crate::scenes::world::ai) fn repair_nis(&mut self) {
        self.sim.repair();
    }

    /// Whether the head lights are on: the scene's choice while it sets one, else on.
    pub(in crate::scenes::world::ai) fn shows_headlights(&self) -> bool {
        self.nis_look.lights.map_or(self.lamp_sensor.applied.unwrap_or(true), |(_, head)| head)
    }

    /// Collision separation belongs to this tick's displayed pose too.
    pub fn sync_contacts(&mut self) {
        if let Some(trailer) = self.trailer.as_mut() {
            trailer.sync_contacts();
        }
        self.sim.finish_retirement_contacts();
        self.current = self.sim.pose();
    }

    pub fn is_finite(&self) -> bool {
        self.sim.is_finite()
    }

    /// Seconds the car has had no wheel on the ground (it fell off the map, or flew).
    pub fn airborne_time(&self) -> f32 {
        self.airborne
    }

    /// Seconds the car has been standing still.
    pub fn idle_time(&self) -> f32 {
        self.idle
    }

    /// Speed along the car, m/s.
    pub fn speed(&self) -> f32 {
        self.sim.telemetry().speed_mps
    }

    /// A line about what the car is doing, for the `traffic status` command.
    pub fn debug(&self) -> String {
        let damage = self.damage_status();
        format!(
            "{} segment {} lane {} t {:.2}{}{}{}, wants {:.1} m/s{damage}",
            if self.is_cop() {
                "cop"
            } else if self.patrol {
                "patrol"
            } else {
                "traffic"
            },
            self.nav.segment,
            self.nav.lane,
            self.nav.t,
            if self.blocked { ", blocked" } else { "" },
            if self.manners.is_waiting() { ", waits for a light" } else { "" },
            if self.nav.dead_end { ", dead end" } else { "" },
            self.speed
        )
    }

    pub fn controls(&self) -> AiControls {
        self.controls
    }

    /// What the tail-pipe flames need of the car after a physics step (`car_flames.rs`).
    pub(in crate::scenes::world::ai) fn flame_state(&self) -> crate::scenes::world::exhaust::CarState {
        if let Some(pose) = self.nis_pose {
            return crate::scenes::world::exhaust::CarState::animated(
                pose,
                self.nis_look.velocity,
                self.nis_look.nitrous,
            );
        }
        let telemetry = self.sim.telemetry();
        crate::scenes::world::exhaust::CarState {
            to_world: self.pose(1.0).transform(),
            velocity: self.sim.velocity(),
            gear: telemetry.gear,
            throttle: self.controls.gas,
            exhaust_load: telemetry.exhaust_load(self.controls.gas),
            nitrous: telemetry.nos_burning,
            bottle: telemetry.nos,
        }
    }

    /// The car's model, as its rig holds it.
    pub(in crate::scenes::world::ai) fn model(&self) -> &nfsmw_data::car::CarModel {
        self.rig.model()
    }

    /// An identity of the car that holds for its life (the radio keys its cops by it).
    pub(in crate::scenes::world::ai) fn render_key(&self) -> u32 {
        self.render_id
    }

    /// A cop chasing the player.
    pub fn is_cop(&self) -> bool {
        matches!(self.role, Role::Cop(_)) && !self.rival_unit && !self.is_wrecked()
    }

    /// A cop car cruising like traffic.
    pub fn is_patrol(&self) -> bool {
        self.patrol
    }

    /// Adds `dt` to the time the car has been out of view, or clears it when it is in view.
    pub fn note_view(&mut self, in_view: bool, dt: f32) {
        self.offscreen = match in_view {
            true => 0.0,
            false => self.offscreen + dt,
        };
    }

    pub fn offscreen_time(&self) -> f32 {
        self.offscreen
    }

    /// Seconds since the car was placed.
    pub fn age(&self) -> f32 {
        self.elapsed
    }

    /// Whether the patrol pass may recycle this cop now, given whether its spot is available to recycle
    /// (`AIVehicle::CanRespawn`). Remembers a visit to the area that is not.
    pub fn may_respawn(&mut self, spot_available: bool) -> bool {
        let age = self.age();
        self.respawn.can_respawn(spot_available, age)
    }

    /// Half the car's diagonal (metres): the radius of its bounding sphere.
    pub fn bounding_radius(&self) -> f32 {
        self.radius
    }

    /// The owner handle of the car's detached parts (`props::fragments`): they live while it does.
    pub fn part_owner(&self) -> Option<Weak<()>> {
        self.sim.events.as_ref().map(|events| Rc::downgrade(&events.owner))
    }

    /// The player car's speed (m/s) this physics step, read by the crash gate in `hits.rs`.
    pub fn set_player_speed(&mut self, speed: f32) {
        self.player_speed = speed;
    }
}

impl AiCar {
    /// Where the car is in physics space and which way it faces, for the spawner's spacing test.
    /// The rolling radius of each wheel, in the model's wheel order.
    pub fn wheel_radii(&self) -> [f32; 4] {
        self.sim.wheel_radii()
    }

    pub fn physics_position(&self) -> Vec3 {
        self.sim.driver_view().position
    }

    /// Which way the car faces, in physics space (unit length): the axis of its rear cone of sight.
    pub fn physics_forward(&self) -> Vec3 {
        let forward = self.sim.driver_view().forward;
        forward.try_normalize().unwrap_or(Vec3::Z)
    }
}

/// Presentation state while a cutscene owns the car. Cleared together with its pose.
#[derive(Debug, Clone, Copy, Default)]
pub(in crate::scenes::world::ai) struct NisLook {
    pub tilt: glam::Quat,
    pub lights: Option<(bool, bool)>,
    pub nitrous: bool,
    pub velocity: Vec3,
    pub rev: Option<(f32, f32)>,
}
