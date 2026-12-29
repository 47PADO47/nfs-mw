use blackbox_vehicle::air_control::AirAxes;

use super::terrain::refresh_ground_reference;
use super::*;
use crate::scenes::world::body_ground::BodyGround;

mod air;

/// What the start of a step leaves for the rest of it: the library's input and what the car can meet.
#[derive(Debug, Clone, Copy)]
pub(in crate::scenes::world) struct StepStart {
    pub(super) input: InputState,
    /// The rider's weight the player asks, -1 (back) to 1 (forward): only a bike's ride reads it.
    pub(super) weight: f32,
    /// The player's air control for this step (`air_control` setting, `docs/specs/air-control.md`); `None` when it is off or the car is not
    /// the player's.
    pub(super) air: Option<AirAxes>,
    pub(super) delta: f32,
    /// Whether there is a collision world; without it the car only meets the road.
    pub(super) has_world: bool,
}

impl StepStart {
    /// Set a computer driver's pedals and steering once body advance has updated its speed.
    pub(in crate::scenes::world) fn set_driver_controls(&mut self, input: &DriveInput) {
        self.input = input.to_vehicle();
    }

    /// Whether the step has a collision world, so the body's terrain caches prepare the wheels' ground.
    pub(super) fn prepared(&self) -> bool {
        self.has_world
    }
}

impl CarSim {
    /// One physics step. `world` is the collision the body's walls are tested against (the ground is
    /// `ground`); without it the car only meets the road.
    ///
    /// Composes preparation, body integration, body contacts, driving response and publication.
    /// Shared callers place car pairs between body integration and contacts.
    #[cfg(test)]
    pub fn step(
        &mut self,
        input: &DriveInput,
        ground: &dyn Ground,
        world: Option<(&CollisionWorld, &mut PropWorld)>,
    ) -> Impact {
        self.step_with_delta(FIXED_STEP, input, ground, world)
    }

    /// One step with an explicit simulation delta; invalid deltas leave all state unchanged.
    /// The caller owns scheduling and shared-world contact order; see `docs/specs/player-timestep.md`.
    #[cfg(test)]
    pub fn step_with_delta(
        &mut self,
        dt: f32,
        input: &DriveInput,
        ground: &dyn Ground,
        mut world: Option<(&CollisionWorld, &mut PropWorld)>,
    ) -> Impact {
        if !dt.is_finite() || dt <= 0.0 {
            return Impact::default();
        }
        let collision = world.as_ref().map(|(collision, _)| *collision);
        let start =
            self.begin_step_with_delta(dt, input, collision.is_some(), world.as_mut().map(|(_, props)| &mut **props));
        self.begin_body(&start);
        self.finish_body(&start, ground, world.as_mut().map(|(collision, props)| (*collision, &mut **props)));
        self.integration().run(&start, ground, collision);
        self.end_step(&start, ground, world)
    }

    /// The start of a step, up to the integration: the input and the explosions that push the body.
    /// `props` is `None` without a collision world.
    pub(in crate::scenes::world) fn begin_step_with_delta(
        &mut self,
        dt: f32,
        input: &DriveInput,
        has_world: bool,
        props: Option<&mut PropWorld>,
    ) -> StepStart {
        if !dt.is_finite() || dt <= 0.0 {
            return StepStart {
                input: input.to_vehicle(),
                weight: input.weight,
                air: None,
                delta: dt,
                has_world: false,
            };
        }
        self.step_delta = dt;
        self.pull_bike();
        self.pending_body_impact = Impact::default();
        self.memo.drag_crash = false;
        self.reset_collision.advance(dt);
        self.before_velocity = self.vehicle.body().linear_velocity;
        let weight = input.weight;
        let air = crate::scenes::world::bike_assist::air_control(self.collision_role.player, input.air);
        let input = input.to_vehicle();
        self.previous_contact_pose = (self.vehicle.position(), self.vehicle.body().orientation);
        if let (Some(props), Some(events)) = (props, &self.events) {
            props.vehicle_explosions(self.vehicle.body_mut(), &events.owner, self.collision_role.player, dt);
        }
        if let Some(events) = &self.events {
            let punctured = events.punctured();
            for wheel in (0..4).filter(|&w| punctured[w]) {
                self.vehicle.tire_damage.puncture(wheel);
            }
        }
        StepStart { input, weight, air, delta: dt, has_world }
    }

    /// Resolves world contacts and body drag after the shared pair pass, before driving response.
    pub(in crate::scenes::world) fn finish_body(
        &mut self,
        start: &StepStart,
        ground: &dyn Ground,
        world: Option<(&CollisionWorld, &mut PropWorld)>,
    ) {
        if !start.delta.is_finite() || start.delta <= 0.0 {
            return;
        }
        self.pending_body_impact = match world {
            Some((collision, props)) => {
                let frame = self
                    .geometry
                    .as_ref()
                    .map(|g| BodyGeometryFrame { geometry: &g.body, previous: self.previous_contact_pose });
                // The original prunes object pairs before its end-frame world collision callback.
                let mut objects = Impact::default();
                props.collide_vehicle_admitted(
                    &mut self.vehicle,
                    frame.map(|frame| crate::scenes::world::props::VehicleSweep {
                        frame,
                        travel: self.before_velocity * start.delta,
                    }),
                    &mut objects,
                    self.sound_identity,
                    self.collision_role.player,
                    || self.reset_collision.admit(),
                );
                let terrain = self.terrain_query();
                refresh_ground_reference(&mut self.vehicle, &mut self.ground_reference, collision, terrain);
                let wall_exclusion = self.terrain_exclusion();
                // A car meets the barriers with its own shapes; the outline probes are for bikes and bodies without shapes.
                let volumes = frame.filter(|_| self.ride.is_none()).map(|frame| walls::BodyVolumes {
                    frame,
                    collision,
                    exclusion: wall_exclusion,
                });
                let probes = walls::world_cast_with_mask(collision, wall_exclusion);
                let mut impact = walls::resolve_into(
                    &mut self.vehicle,
                    self.previous_contact_pose.0,
                    if volumes.is_some() { &|_, _| None } else { &probes },
                    &walls::world_props(props),
                    &self.walls,
                    &|surface| ground.world_friction(surface),
                    self.collision_role.player,
                    &mut self.wall_scratch,
                );
                if let Some(volumes) = volumes {
                    walls::resolve_volumes(
                        &mut self.vehicle,
                        &volumes,
                        &self.walls,
                        &|surface| ground.world_friction(surface),
                        self.collision_role.player,
                        &mut impact,
                    );
                }
                impact.impulse = impact.impulse.max(objects.impulse);
                impact.contacts.extend(objects.contacts);
                impact.damage.splice(0..0, objects.damage);
                impact.drag_crash |= objects.drag_crash;
                impact.sounds.extend(objects.sounds);
                impact.effects.extend(objects.effects);
                impact
            }
            None => {
                self.vehicle.ground_reference = None;
                Impact::default()
            }
        };
        match self.ride.as_deref_mut() {
            Some(ride) => ride.finish_body(&mut self.vehicle, start.delta, ground),
            None => {
                let prepared = start.prepared().then(|| BodyGround::new(ground, &self.ground_reference));
                let ground = prepared.as_ref().map_or(ground, |prepared| prepared as &dyn Ground);
                match self.collision_role.player {
                    true => self.vehicle.finish_body_step(start.delta, ground),
                    false => self.vehicle.finish_ai_body_step(start.delta, ground),
                }
            }
        }
    }

    /// Publishes body contacts and driving response once both phases have completed.
    pub(in crate::scenes::world) fn end_step(
        &mut self,
        start: &StepStart,
        _ground: &dyn Ground,
        _world: Option<(&CollisionWorld, &mut PropWorld)>,
    ) -> Impact {
        if !start.delta.is_finite() || start.delta <= 0.0 {
            return Impact::default();
        }
        let input = start.input;
        let mut impact = std::mem::take(&mut self.pending_body_impact);

        self.smacked.append(&mut impact.smacked);
        self.prop_struck |=
            impact.contacts.iter().any(|c| matches!(c.kind, ContactKind::PropRigid | ContactKind::PropMovable));

        let body = self.vehicle.body();
        let rotation = body.rotation();
        let bottom_point =
            body.position - rotation.y_axis * body.dimension().y - rotation.z_axis * (body.dimension().z * 0.75);
        impact.sounds.extend(self.vehicle.body_contacts().iter().filter(|c| c.impulse_delta_v > 0.0).map(|c| {
            let bottom = self.wheels_down() > 2 && rotation.y_axis.dot(c.normal) > 0.2;
            crate::audio::CarContact {
                body_pair: None,
                sound_profile: 0,
                vehicle: None,
                audio_zone: Some(nfsmw_data::sound::CollisionZone::from_local_normal(rotation.transpose() * c.normal)),
                detached: false,
                source: crate::audio::ContactSource::Ground,
                identity: 0,
                surface: c.surface,
                point: if bottom { bottom_point } else { c.point },
                normal: c.normal,
                velocity: c.velocity,
                delta_v: c.impulse_delta_v,
                front: false,
                bottom,
            }
        }));
        self.append_ground_damage(&mut impact.damage);
        self.queue_ground_effects();
        self.queue_body_effects(&impact);
        match self.ride.as_deref_mut() {
            Some(ride) => ride.advance(start.delta),
            None => self.advance_wheel_visuals(start.delta),
        }
        let body = self.vehicle.body();
        self.memo.record(&input, &impact, self.before_velocity, body.linear_velocity, body.mass());
        self.queue_non_player_sounds(&impact);
        self.advance_lamps(input.brake, start.delta);
        self.apply_air_control(start.air);
        impact
    }
}

impl CarSim {
    /// Damage and visible effects share the contact even when animation drives the car.
    pub(super) fn queue_body_effects(&mut self, impact: &Impact) {
        for &raw in &impact.effects {
            self.queue_effect(raw);
        }
        if let Some(events) = self.events.as_mut() {
            for &hit in &impact.damage {
                if self.collision_role.cop && !hit.allows_cop() {
                    continue;
                }
                events.hit(hit);
            }
        }
    }
}
