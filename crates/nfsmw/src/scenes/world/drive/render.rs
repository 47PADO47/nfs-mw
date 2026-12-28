//! Main-view and independent-pass car submission.
use super::*;
use crate::scenes::world::car_lights::LampState;

impl Drive {
    pub(in crate::scenes::world) fn set_tail_style(&mut self, style: crate::settings::TailTrailStyle) {
        self.tail_style = style;
    }
    pub(super) fn nos_glow(&self) -> f32 {
        if self.tail_trails.preview_active() {
            return self.tail_style.lamp_level(self.tail_trails.speed())
                * self.tail_trails.fade()
                * self.tail_trails.engagement(self.tail_style.engagement);
        }
        if !self.nos_burning() {
            return 0.0;
        }
        self.tail_style.lamp_level(self.speed()) * self.tail_trails.engagement(self.tail_style.engagement)
    }
    /// Append the car's instances.
    pub fn instances(&self, out: &mut Vec<blackbox_render::Instance>) {
        self.instances_with_detail(None, out);
    }
    pub(in crate::scenes::world) fn instances_with_detail(
        &self,
        detail: Option<&DetailView>,
        out: &mut Vec<blackbox_render::Instance>,
    ) {
        // The reset's blink hides the whole car in its off phase.
        if self.reset.blink.hidden() {
            return;
        }
        if let Some(sim) = &self.sim {
            let dark = self.lights_dark();
            let revealed = sim.events.as_ref().map(|e| e.revealed_slots()).unwrap_or_default();
            let first = out.len();
            self.rig.instances_detail(
                &self.render_pose(),
                sim.events.as_ref().map(|e| &e.hidden_slots),
                &revealed,
                DrawOptions {
                    damage: sim.events.as_ref().map(|e| e.source_levels()),
                    car: crate::scenes::world::keys::PLAYER_CAR,
                    nos_lamps: !dark && self.nos_glow() > 0.0,
                    lamps: [
                        self.nis_headlights.unwrap_or(self.headlights) && !dark,
                        LampState {
                            brake: self.visible_brake(),
                            broken: sim.lamp_damage(),
                            dark,
                            ..Default::default()
                        }
                        .brake_surfaces_on(),
                    ],
                    reverse: self.nis_pose.is_none() && sim.telemetry().gear < 0 && !dark,
                    detail,
                    glass: self.cracked.mask(),
                    broken_lights: sim.lamp_damage(),
                    steering: sim.steering_input(),
                    body_tilt: self.body_tilt(),
                },
                out,
            );
            for instance in &mut out[first..] {
                instance.forward_speed = self.speed();
            }
            self.rider.instances(&self.render_pose(), out);
        }
    }
}
