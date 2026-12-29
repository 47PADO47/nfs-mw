//! AI actors use the shared authored vehicle flares; optional indicators stay separate.

use super::super::manners::Signal;
use super::AiCar;
use crate::scenes::world::car_light_flares::FlareView;
use crate::scenes::world::car_lights::LampState;
use crate::scenes::world::local_lights::VehicleLamps;
use blackbox_render::TexturedEffect;

impl AiCar {
    /// The simulation stands still under an animated vehicle. Use the same frame as the drawn body.
    pub(super) fn lamp_frame(&self, alpha: f32) -> glam::Mat4 {
        let frame = self.render_pose(alpha).transform();
        if self.nis_pose.is_none() {
            return frame;
        }
        frame * glam::Mat4::from_quat(self.nis_look.tilt)
    }

    pub(in crate::scenes::world::ai) fn lamp_state(&self) -> LampState {
        LampState {
            broken: self.sim.lamp_damage(),
            emergency: match self.shows_emergency() {
                true => 0x7000,
                false => 0,
            },
            time: self.lamp_time(1.0),
            brake: self.sim.lamp_brake(),
            reverse: self.sim.telemetry().gear < 0,
            headlights: self.shows_headlights(),
            adaptive: self.lamp_sensor.applied.is_some() && self.nis_look.lights.is_none(),
            daytime_running: self.lamp_sensor.applied == Some(false) && self.nis_look.lights.is_none(),
            optics: self.lamp_sensor.optics,
            blend: self.nis_look.lights.is_none().then(|| self.lamp_sensor.blend(self.shows_headlights())).flatten(),
            separate: self.rig.lights().has_daytime(),
            enhanced: self.rig.enhanced_lamps(),
            nos_glow: self.nos_glow(),
            ..Default::default()
        }
    }

    pub(in crate::scenes::world::ai) fn sense_lights(
        &mut self,
        night: Option<f32>,
        rain: f32,
        dt: f32,
        map: Option<&crate::audio::environment_context::EnvironmentMap>,
    ) {
        let at = self.physics_position();
        if let Some(on) = self.lamp_sensor.update(night, rain, dt, (self.light_phase - 0.5) * 0.12, || {
            crate::scenes::world::lamp_sensor::enclosed(map, at)
        }) {
            log::debug!(target: "vehicle_lighting", "traffic {} automatic low beams {} at {:?}, night {:.2}, rain {:.2}", self.name,on,at,night.unwrap_or_default(),rain);
        }
        self.lamp_sensor.optics = crate::garage::vehicle_lighting::Optics::factory(&self.name);
        let on = self.shows_headlights();
        if let Some(trailer) = &mut self.trailer {
            trailer.running_lights = on && (night.is_none() || trailer.is_hitched());
            trailer.adaptive = night.is_some();
        }
    }

    pub(in crate::scenes::world::ai) fn has_local_headlights(&self) -> bool {
        let state = self.lamp_state();
        state.beam_level() > 0.0
            && !state.dark
            && self
                .rig
                .lights()
                .lamps()
                .iter()
                .any(|lamp| lamp.kind == crate::scenes::world::car_lights::Kind::Head && lamp.flags & state.broken == 0)
    }

    pub(in crate::scenes::world::ai) fn local_headlights(
        &self,
        alpha: f32,
        strength: f32,
        out: &mut Vec<blackbox_gfx::LocalLight>,
    ) {
        let state = self.lamp_state();
        if state.beam_level() <= 0.0 || state.dark {
            return;
        }
        let transform = self.lamp_frame(alpha);
        for lamp in self
            .rig
            .lights()
            .lamps()
            .iter()
            .filter(|lamp| lamp.kind == crate::scenes::world::car_lights::Kind::Head && lamp.flags & state.broken == 0)
            .take(2)
        {
            out.push(crate::scenes::world::local_lights::headlight(
                transform,
                lamp,
                strength * state.beam_level(),
                state.adaptive.then_some(state.optics),
            ));
        }
    }

    pub(in crate::scenes::world::ai) fn vehicle_lamps(&self, alpha: f32) -> VehicleLamps<'_> {
        VehicleLamps {
            key: self.key(),
            lamps: self.rig.lights(),
            transform: self.lamp_frame(alpha),
            state: self.lamp_state(),
        }
    }

    /// The lamps, frame and lamp state of the car's light bar while it runs, for the light it casts; `None` when the
    /// bar is off or the car has no siren lamps. The state carries the same `time` as the flares, so both flash
    /// together. Reads only.
    pub(in crate::scenes::world::ai) fn light_bar(&self, alpha: f32) -> Option<VehicleLamps<'_>> {
        if !self.shows_emergency() {
            return None;
        }
        let lamps = self.rig.lights();
        if !lamps.lamps().iter().any(|lamp| crate::scenes::world::local_lights::siren_colour(lamp.kind).is_some()) {
            return None;
        }
        let mut bar = self.vehicle_lamps(alpha);
        bar.state.time = self.lamp_time(alpha);
        Some(bar)
    }

    /// Shows the indicators of `signal` lit all the time: a debug aid.
    pub(in crate::scenes::world::ai) fn hold_indicator(&mut self, signal: Option<Signal>) {
        self.manners.hold_indicator(signal);
    }

    /// `indicators`: the cars show their indicators (the `turn_signals` setting).
    pub fn flares(&self, alpha: f32, indicators: bool, view: FlareView, out: &mut Vec<TexturedEffect>) {
        let indicators = match indicators && self.nis_pose.is_none() {
            true => self.manners.indicator_levels(),
            false => [None; 2],
        };
        let state = LampState { time: self.lamp_time(alpha), indicators, ..self.lamp_state() };
        let world = self.lamp_frame(alpha);
        self.rig.flares().draw(self.rig.lights(), world, state, view, out);
        // Nitrous smears the brake flares along the car's last poses, as the player's does.
        if self.nis_pose.is_none() && self.tail_style.enabled && !self.tail_style.enhanced {
            self.rig.flares().draw_trails(self.rig.lights(), &self.tail_trails, world, state, view, out);
        }
        if let Some(trailer) = &self.trailer {
            let indicators = if trailer.is_hitched() { indicators } else { [None; 2] };
            trailer.flares(alpha, indicators, view, out);
        }
    }

    pub(in crate::scenes::world::ai) fn lamp_time(&self, alpha: f32) -> f32 {
        if self.steps == 0 {
            return self.light_phase;
        }
        (self.elapsed - self.step_delta + alpha.clamp(0.0, 1.0) * self.step_delta) + self.light_phase
    }
}
