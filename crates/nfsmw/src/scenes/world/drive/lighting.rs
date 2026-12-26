use super::Drive;
use crate::scenes::world::{
    car_light_flares::CarLightFlares,
    car_lights::{CarLights, LampState},
};
use glam::Mat4;

impl Drive {
    pub(in crate::scenes::world) fn lamp_frame(&self) -> Mat4 {
        self.render_pose().transform() * Mat4::from_quat(self.body_tilt())
    }

    /// The car's lamps, with the car frame and what lights them. Copied, so the caller can hold the effect layer.
    pub fn lamp_source(&self) -> (CarLights, CarLightFlares, Mat4, LampState) {
        let dark = self.lights_dark();
        let reverse = self.nis_pose.is_none() && self.sim.as_ref().is_some_and(|s| s.telemetry().gear < 0) && !dark;
        let state = LampState {
            broken: self.sim.as_ref().map_or(0, |s| s.lamp_damage()),
            emergency: 0,
            brake: self.visible_brake(),
            nos_glow: self.nos_glow(),
            reverse,
            steer: self.steer_lamp,
            headlights: self.nis_headlights.unwrap_or(self.headlights) && !dark,
            enhanced: self.rig.enhanced_lamps(),
            adaptive: self.lamp_sensor.applied.is_some() && self.nis_headlights.is_none(),
            daytime_running: self.lamp_sensor.applied == Some(false) && self.nis_headlights.is_none() && !dark,
            optics: self.lamp_sensor.optics,
            blend: self.nis_headlights.is_none().then(|| self.lamp_sensor.blend(self.headlights)).flatten(),
            separate: self.rig.lights().has_daytime(),
            indicators: [None; 2],
            dark,
            time: self.lamp_time,
        };
        let frame = self.lamp_frame();
        (self.rig.lights().clone(), self.rig.flares().clone(), frame, state)
    }
}
