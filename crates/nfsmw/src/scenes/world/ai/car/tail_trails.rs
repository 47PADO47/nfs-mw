//! Nitrous taillight trails of race opponents and police: the player's enhanced trail and the player's setting, with
//! each car's own nitrous and lamps (`docs/specs/nitrous-light-trails.md`).

use blackbox_render::EffectLayer;
use glam::Vec3;

use super::super::TrafficWorld;
use super::AiCar;
use crate::scenes::world::car_light_flares::FlareView;
use crate::settings::TailTrailStyle;

/// Where the trail has faded out with distance, metres from the camera.
const DISTANCE: f32 = 200.0;
/// Cars that draw an enhanced trail at a time: a full grid and a cop.
const CARS: usize = 8;

impl TrafficWorld {
    /// Once per drawn frame: the enhanced trails follow the cars as they are drawn, on the world's scaled time.
    pub(in crate::scenes::world) fn advance_tail_trails(&mut self, dt: f32, style: TailTrailStyle, camera: Vec3) {
        let wanted = match style.enabled && style.enhanced {
            true => self.cars.iter().map(|car| car.trail_rank(self.alpha, camera)).collect(),
            false => Vec::new(),
        };
        let chosen = choose(&wanted);
        for (index, car) in self.cars.iter_mut().enumerate() {
            car.advance_tail_trail(dt, self.alpha, style, chosen.contains(&index));
        }
    }
}

/// The cars that get a trail, by their rank.
fn choose(ranks: &[Option<(bool, f32)>]) -> Vec<usize> {
    let mut wanted: Vec<_> = ranks.iter().enumerate().filter_map(|(index, rank)| Some((index, (*rank)?))).collect();
    wanted.sort_by(|(_, a), (_, b)| a.0.cmp(&b.0).then(a.1.total_cmp(&b.1)));
    wanted.into_iter().take(CARS).map(|(index, _)| index).collect()
}

impl AiCar {
    /// The car's place in the queue for a trail: first the ones that have one, then the nearest. `None`: no trail.
    fn trail_rank(&self, alpha: f32, camera: Vec3) -> Option<(bool, f32)> {
        let shown = self.tail_trails.is_shown();
        let distance = self.render_pose(alpha).position.distance(camera);
        let wants = (shown || self.tail_trails.is_burning()) && self.trails_allowed() && distance < DISTANCE;
        wants.then_some((!shown, distance))
    }

    /// Not in a cutscene, where the simulation stands still, nor in the off phase of a reset's blink.
    fn trails_allowed(&self) -> bool {
        self.nis_pose.is_none() && !self.reset_hidden()
    }

    fn advance_tail_trail(&mut self, dt: f32, alpha: f32, style: TailTrailStyle, chosen: bool) {
        self.tail_style = style;
        let frame = self.lamp_frame(alpha);
        self.tail_trails.advance_visual(dt, frame, chosen);
    }

    /// How much brighter the tail lamps are while the nitrous burns; 0 without an enhanced trail.
    pub(super) fn nos_glow(&self) -> f32 {
        if !self.tail_trails.is_burning() || !self.tail_trails.is_shown() || !self.trails_allowed() {
            return 0.0;
        }
        self.tail_style.lamp_level(self.tail_trails.speed()) * self.tail_trails.engagement(self.tail_style.engagement)
    }

    pub(in crate::scenes::world::ai) fn smooth_trails(&self, alpha: f32, view: FlareView, layer: &mut EffectLayer) {
        if !self.tail_trails.is_shown() || !self.trails_allowed() {
            return;
        }
        self.rig.flares().draw_smooth_trails(
            self.rig.lights(),
            &self.tail_trails,
            self.lamp_frame(alpha),
            self.lamp_state(),
            view,
            self.tail_style,
            self.sim.box_bounds(),
            layer,
        );
    }
}

#[cfg(test)]
mod tests;
