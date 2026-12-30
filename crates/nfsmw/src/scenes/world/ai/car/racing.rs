//! A car in a race: what the race reads of it and tells it (`ai/racer.rs`).

mod reset;

use glam::Vec3;

use super::{AiCar, RECOVERY_SPEED, Role};
use crate::scenes::world::ai::racer::RacerState;
use crate::scenes::world::ai::racers::RaceDriving;

impl crate::scenes::world::ai::TrafficWorld {
    /// Use the normal traffic-aware cruise controller until the rolling start.
    /// Seed its road cursor once. A requested neighboring lane can be clipped
    /// to the same lane on a narrow road. The car itself is never repositioned.
    pub(in crate::scenes::world) fn pace_road_driver(
        &mut self,
        id: usize,
        leg: usize,
        speed: f32,
        line_up: Option<(Vec3, Vec3)>,
    ) -> Option<()> {
        let car = self.cars.iter_mut().find(|c| c.racer_id() == Some(id))?;
        let at = car.race_position();
        let Role::Racer(racer) = &mut car.role else { return None };
        racer.set_goal(None);
        // The idle cruise governor can take several seconds to accelerate
        // away from walking pace. Seed only its request, never the body.
        racer.roll_from_grid(speed);
        racer.set_cruise_speed(speed);
        if let Some((player, forward)) = line_up {
            let route = racer.route.as_ref()?;
            let net = &self.network;
            let _ = super::super::racer_route::follow_route((net, &self.index), route, leg, &mut car.nav, at, false);
            let side = blackbox_roads::right_of(forward);
            let sign = if (at - player).dot(side) >= 0. { 1. } else { -1. };
            let target = car.nav.position + side * ((player - car.nav.position).dot(side) + 3.6 * sign);
            let _ = car.nav.snap_offset_at(net, target);
        }
        Some(())
    }

    /// Explicit placement for an open-road driver. Keep the existing car,
    /// hardware and race plan, including its remaining nitrous.
    pub(in crate::scenes::world) fn place_road_driver(
        &mut self,
        id: usize,
        at: Vec3,
        forward: Vec3,
        ground: &crate::scenes::world::drive::WorldGround<'_>,
    ) -> bool {
        use crate::scenes::world::{road::Spawn, space};
        let Some(car) = self.cars.iter_mut().find(|c| c.racer_id() == Some(id)) else { return false };
        let Role::Racer(racer) = &mut car.role else { return false };
        if racer.held || racer.human.is_some() || car.sim.reset_collision_active() {
            return false;
        }
        let facing = space::to_render(forward.to_array());
        let spot = Spawn { position: space::to_render(at.to_array()), heading: facing.y.atan2(facing.x) };
        if car.stand_in.active {
            car.sim.place_kinematic(at, forward, 0.);
            car.stand_in = Default::default();
            car.stand_in.active = true;
        } else if !car.sim.place_moving(ground, spot, 0.) {
            return false;
        }
        car.sim.begin_reset_collision_grace();
        car.nav.init_at_point(&self.network, &self.index, at, forward, true);
        car.nav.enable_trail(&self.network);
        racer.reset = Default::default();
        racer.after_reset();
        car.driver.reset();
        car.controls = Default::default();
        car.previous = car.sim.pose();
        car.current = car.previous;
        car.tail_trails.clear();
        car.target = at + forward * 20.;
        car.speed = 0.;
        car.airborne = 0.;
        car.idle = 0.;
        true
    }

    /// Last physics contact for optional road-run diagnostics, excluding inactive stand-ins.
    pub(in crate::scenes::world) fn race_step(&self, id: usize) -> Option<&crate::scenes::world::drive::StepMemo> {
        let car = self.cars.iter().find(|car| car.racer_id() == Some(id) && car.race_uses_physics())?;
        Some(car.sim.step_memo())
    }

    /// Only a physical racer can report a contact from this step. Stand-ins retain an inactive car.
    pub(in crate::scenes::world) fn drag_crashes(&self) -> impl Iterator<Item = usize> + '_ {
        self.cars.iter().filter(|car| car.race_uses_physics() && car.sim.drag_crash()).filter_map(AiCar::racer_id)
    }
}

impl AiCar {
    pub(in crate::scenes::world::ai) fn race_body(&self) -> &blackbox_vehicle::rigid_body::RigidBody {
        self.sim.body()
    }

    pub(in crate::scenes::world::ai) fn race_uses_physics(&self) -> bool {
        !self.stand_in.active
    }

    /// The elapsed interval only on a tick where this car made a racer decision.
    pub(in crate::scenes::world::ai) fn racer_decision_interval(&self) -> Option<f32> {
        (self.has_thought && self.think_elapsed == 0.0 && self.is_racer()).then_some(self.think_delta)
    }

    #[cfg(test)]
    pub(in crate::scenes::world::ai) fn race_power_diagnostic(&self) -> String {
        self.sim.race_power_diagnostic()
    }

    #[cfg(test)]
    pub(in crate::scenes::world::ai) fn race_diagnostic(&self) -> String {
        format!(
            "position={:?} speed={} target={:?} wanted={} stand_in={:?} segment={} direction={} nav_position={:?} curvature={} dead_end={} path={:?} controls={:?} think_delta={} recovery={} gear={} gas={} brake={}",
            self.race_position(),
            self.race_speed(),
            self.target,
            self.speed,
            self.stand_in,
            self.nav.segment,
            self.nav.node_ind,
            self.nav.position,
            self.nav.curvature,
            self.nav.dead_end,
            self.nav.path,
            self.controls,
            self.think_delta,
            self.driver.reverse_override_left(),
            self.sim.telemetry().gear,
            self.sim.gas_pedal(),
            self.sim.brake_pedal()
        )
    }

    #[cfg(test)]
    pub(in crate::scenes::world::ai) fn race_terrain_diagnostic(&self, collision: &blackbox_collision::CollisionWorld) {
        use crate::scenes::world::drive::drivable_ground_below;
        let ground = |at: Vec3| drivable_ground_below(collision, at.x, at.z, at.y + 20.0, at.y - 60.0);
        eprintln!(
            "RACER_TERRAIN car={:?} target={:?} cursor={:?}",
            ground(self.race_position()),
            ground(self.target),
            ground(self.nav.position)
        );
        let from = self.race_position();
        let to = Vec3::new(self.target.x, from.y, self.target.z);
        let options = blackbox_collision::RayOptions { skip_groups: true, ..Default::default() };
        let wall = collision.ray_cast_filtered(from.to_array(), to.to_array(), &options, |hit| {
            hit.kind == blackbox_collision::HitKind::Barrier || hit.normal[1].abs() < 0.65
        });
        eprintln!("RACER_WALL {wall:?}");
        if let Some(trail) = self.nav.trail() {
            for cookie in trail.cookies() {
                eprintln!("RACER_COOKIE {cookie:?}");
            }
        }
    }

    /// What a HUD shows of this car: the gauges and its place on the map (split screen's second player).
    pub fn hud_state(&self) -> crate::hud::HudState {
        let t = self.sim.telemetry();
        let pose = self.current;
        let nose = pose.rotation * Vec3::X;
        crate::hud::HudState {
            minimap: Some(crate::scenes::world::split::map_position(pose.position, nose)),
            speed: t.speed_mps.abs(),
            rpm: t.rpm,
            max_rpm: t.max_rpm,
            red_line: t.red_line,
            gear: t.gear,
            shifting: t.shifting,
            shift_light: t.shift_up,
            has_nos: t.has_nos,
            nos: t.nos,
            has_turbo: t.has_induction,
            boost_psi: t.boost_psi,
            telemetry: self.sim.hud_telemetry(),
            condition: Some(self.sim.hud_condition()),
            ..Default::default()
        }
    }

    /// The race index of the car, when it is a racer.
    pub fn racer_id(&self) -> Option<usize> {
        match &self.role {
            Role::Racer(racer) => Some(racer.id),
            _ => None,
        }
    }

    /// The car is a racer.
    pub fn is_racer(&self) -> bool {
        matches!(self.role, Role::Racer(_))
    }

    /// The racer's state, for the race to give it a goal, a skill or a release.
    pub fn racer_mut(&mut self) -> Option<&mut RacerState> {
        match &mut self.role {
            Role::Racer(racer) => Some(racer),
            _ => None,
        }
    }

    /// Releases a racer on the rolling grid at its own authored speed.
    pub(in crate::scenes::world::ai) fn roll_from_grid(&mut self, speed: f32) {
        if let Some(racer) = self.racer_mut() {
            racer.roll_from_grid(speed);
        }
        self.speed = speed;
        self.driver.reset();
        self.sim.set_race_staging(false);
        self.sim.roll_from_grid(speed);
    }

    /// A person drives this racer from now on (split screen): the car takes the player's control set-up, with an
    /// automatic gearbox when `automatic`.
    pub fn seat_person(&mut self, automatic: bool) {
        self.sim.configure_human(automatic);
        if let Role::Racer(racer) = &mut self.role {
            racer.human = Some(crate::scenes::world::drive::DriveInput::default());
        }
    }

    /// The pedals the person holds this frame; `false` when this car has no person.
    pub fn set_pedals(&mut self, pedals: crate::scenes::world::drive::DriveInput) -> bool {
        match &mut self.role {
            Role::Racer(racer) if racer.human.is_some() => {
                racer.human = Some(pedals);
                true
            }
            _ => false,
        }
    }

    /// The pedals of the person driving this racer, when one does (split screen).
    pub(in crate::scenes::world::ai) fn human_pedals(&self) -> Option<crate::scenes::world::drive::DriveInput> {
        match &self.role {
            Role::Racer(racer) => racer.human,
            _ => None,
        }
    }

    /// What a person's pedals ask of the car this step: the grid holds it before GO, a wreck is not driven.
    pub(super) fn human_input(
        &mut self,
        pedals: crate::scenes::world::drive::DriveInput,
    ) -> crate::scenes::world::drive::DriveInput {
        use crate::scenes::world::drive::DriveInput;
        if self.is_wrecked() {
            return DriveInput { brake: self.wreck_brake(), ..DriveInput::default() };
        }
        if self.racer_held() {
            return DriveInput { brake: 1.0, handbrake: true, ..DriveInput::default() };
        }
        // A shift or reset the person asked for is carried out once, by the first step that sees it.
        if let Role::Racer(racer) = &mut self.role
            && let Some(held) = racer.human.as_mut()
        {
            held.shift_up = false;
            held.shift_down = false;
            held.gear_select = None;
            held.reset = false;
        }
        pedals
    }

    /// A racer held on the grid before GO.
    pub(super) fn racer_held(&self) -> bool {
        matches!(&self.role, Role::Racer(racer) if racer.held)
    }

    /// The car's place in physics space, for the race's gate tests.
    pub fn race_position(&self) -> Vec3 {
        self.physics_position()
    }

    /// The racer's speed, m/s.
    pub fn race_speed(&self) -> f32 {
        self.speed().abs()
    }

    /// What the racer's driver and car did in the last step, for the race trace; `None` for a car that is not a racer.
    pub fn race_driving(&self) -> Option<RaceDriving> {
        let Role::Racer(racer) = &self.role else { return None };
        let telemetry = self.sim.telemetry();
        let reversing = self.driver.reverse_override_left() > 0.0;
        Some(RaceDriving {
            throttle: self.sim.gas_pedal(),
            brake: self.sim.brake_pedal(),
            steering: self.sim.steering_input(),
            gear: telemetry.gear,
            rpm: telemetry.rpm,
            drive_torque: self.sim.drive_torque(),
            wheels_on_ground: telemetry.wheels_on_ground as u32,
            target_speed: if reversing { RECOVERY_SPEED } else { self.speed },
            base_skill: racer.base_skill,
            catch_up: racer.glue,
            skill: racer.skill(),
            catch_up_force: racer.cheat(),
            stand_in: self.stand_in.active,
            nitrous: telemetry.nos_burning,
        })
    }
}
