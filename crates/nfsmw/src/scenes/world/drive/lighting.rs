use super::Drive;
use crate::scenes::world::{
    car_light_flares::CarLightFlares,
    car_lights::{CarLights, LampState},
};
use glam::Mat4;

impl Drive {
    pub(in crate::scenes::world) fn light_mount(&self) -> Option<crate::garage::light_kit::Mount> {
        use crate::garage::light_kit::Mount;
        use crate::scenes::world::car_lights::Kind;
        let mut mount = Mount::body(self.rig.model(), self.lamp_frame())?;
        let lamps = self.rig.lights();
        let broken = self.sim.as_ref().map_or(0, |s| s.lamp_damage());
        if self.lights_dark() {
            return None;
        }
        // A whole damaged end loses its tube. Cars without lamp markers
        // and a single cracked lens both keep their chassis lighting.
        let working = |kind| {
            let mut end = lamps.lamps().iter().filter(|l| l.kind == kind && l.flags != 0).peekable();
            end.peek().is_none() || end.any(|l| broken & l.flags == 0)
        };
        mount.front = working(Kind::Head);
        mount.rear = working(Kind::Tail);
        Some(mount)
    }

    /// The lamps of a fitted light kit, seen from below.
    pub(in crate::scenes::world) fn draw_light_kit(
        &self,
        parts: &nfsmw_data::car::customization::Selection,
        time: f32,
        camera: glam::Vec3,
    ) -> Option<blackbox_gfx::EffectLayer> {
        let kit = crate::garage::light_kit::active().filter(|_| !self.reset.blink.hidden())?;
        let mount = self.light_mount()?;
        let shine = kit.shine(parts, &mount, time, 1.0)?;
        let mut layer = blackbox_gfx::EffectLayer::default();
        kit.draw_lamps(&shine, self.rig.lamps_below(), &mount, camera, &mut layer);
        Some(layer)
    }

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
