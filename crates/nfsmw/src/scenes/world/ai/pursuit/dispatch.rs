//! Deployment clocks. See `ai-pursuit-reinforcement-lifecycle.md`, Dispatch clocks.

use super::{CollisionWorld, Focus, SurfaceTable, TrafficWorld};
use crate::scenes::world::StateHasher;

/// Variable pursuit task. Accumulate scaled game time even across speed changes.
#[derive(Debug, Default)]
pub(in crate::scenes::world::ai) struct Clock {
    ticks: u8,
    elapsed: f32,
}

impl Clock {
    pub(in crate::scenes::world::ai) fn advance(&mut self, dt: f32) -> Option<f32> {
        if dt <= 0.0 {
            return None;
        }
        self.ticks += 1;
        self.elapsed += dt;
        if self.ticks < 4 {
            return None;
        }
        self.ticks = 0;
        Some(std::mem::take(&mut self.elapsed))
    }

    pub(in crate::scenes::world::ai) fn hash_into(&self, hash: &mut StateHasher) {
        hash.u32(u32::from(self.ticks));
        hash.f32(self.elapsed);
    }
}

impl TrafficWorld {
    /// Once per physics tick. The manager keeps running between chases so the
    /// post-sensing roadblock pass can release a surviving block on its next run.
    pub(in crate::scenes::world::ai) fn tick_pursuit(
        &mut self,
        dt: f32,
        focus: Focus,
        collision: &CollisionWorld,
        surfaces: &SurfaceTable,
    ) {
        self.refresh_wave();
        self.cops.advance_dispatch(self.pursuit.is_some());
        if let Some(pursuit) = self.pursuit.as_mut()
            && let Some(elapsed) = pursuit.dispatch.advance(dt)
        {
            self.tick_reserves(elapsed, focus);
        }
        if self.cops.dispatch_due() {
            self.dispatch_cops(2.0 * dt, focus, collision, surfaces);
        }
    }

    /// Both tasks must see the current heat row, including when a backup
    /// arrives on a tick between manager runs.
    fn refresh_wave(&mut self) {
        self.note_police_fleet();
        let Some(pursuit) = self.pursuit.as_mut() else { return };
        pursuit.set_wave_scale(self.police.wave_scale());
        let Some(level) = self.police.level() else { return };
        if !pursuit.follow_heat(level) {
            return;
        }
        let wave: Vec<_> = pursuit.wave().map(|(name, _, _)| name.to_owned()).collect();
        log::info!("pursuit: heat {level}, the wave is now {}", wave.join(", "));
        if let Some(loader) = self.model_loader.as_mut() {
            loader.prioritize_cops(&wave);
        }
    }

    fn tick_reserves(&mut self, dt: f32, focus: Focus) {
        let Some(pursuit) = self.pursuit.as_mut() else { return };
        self.roadblocks.tick_lottery(dt);
        let Some(player) = focus.body else { return };
        if !self.police.can_begin() {
            return;
        }
        pursuit.spawn_timer -= dt;
        self.update_budget(dt, focus);
        self.sample_roadblocks(dt, player.position);
    }

    /// Direct manager fixtures supply one full decision and manager run.
    /// Clock regressions exercise `finish_step` and the real per-tick scheduling.
    #[cfg(test)]
    pub(in crate::scenes::world::ai) fn update_pursuit(
        &mut self,
        elapsed: f32,
        focus: Focus,
        collision: &CollisionWorld,
        surfaces: &SurfaceTable,
    ) {
        self.refresh_wave();
        self.tick_reserves(elapsed, focus);
        self.dispatch_cops(elapsed, focus, collision, surfaces);
    }
}
