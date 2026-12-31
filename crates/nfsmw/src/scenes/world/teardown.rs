//! Freeing the GPU resources the world uploaded, when the scene leaves the window (`Scene::close`).

use blackbox_gfx::RenderBackend;

use super::WorldScene;

impl WorldScene {
    /// Frees what the scene uploaded: the sections, the sky and the normal materials, the car, the traffic, the
    /// contact markers, the traffic lights, the cop health bars and the explosions. The remembered bounce light is
    /// emptied. The shadow casters, the reflections
    /// and the projected wet-road reflection it set are cleared; all are set again every frame, so a next scene that
    /// already runs is not affected. The focus mask is not cleared: this runs after the next scene's init, which may
    /// have set its own.
    pub(super) fn close_world(&mut self, renderer: &mut dyn RenderBackend) {
        // The player car goes with the world: its live heat goes into its career record.
        self.clear_trial_model(renderer);
        self.forfeit_road();
        crate::modding::road_feed::reset();
        self.write_driven_heat();
        // The next scene has set its light by now, so the world does not come back from behind an open shop.
        if let Some(mut backdrop) = self.garage_backdrop.take() {
            crate::viewer::Scene::close(&mut backdrop, renderer);
        }
        // Camera water belongs to this world, and must not remain over the next menu or car viewer.
        renderer.set_effects(&blackbox_gfx::EffectLayer::default());
        renderer.set_shadow_casters(None);
        self.shadow_feed.fed = false;
        renderer.set_reflection_scene(None);
        renderer.set_projected_reflection_scene(None);
        renderer.set_ray_reflection_instances(&[]);
        // The next world has its own places: nothing remembered for this one's holds there.
        renderer.forget_world_light();
        self.wet_road.instances.clear();
        self.panorama.release(renderer);
        self.residency.release(renderer);
        self.nis.release_gpu(renderer);
        for player in self.players.take_all() {
            player.drive.release(renderer);
        }
        if let Some(traffic) = self.traffic.as_mut() {
            traffic.release(renderer);
        }
        if let Some(markers) = self.marker_meshes.take() {
            markers.release(renderer);
        }
        if let Some(lamps) = self.lamp_meshes.take() {
            lamps.release(renderer);
        }
        self.cop_health.release(renderer);
        self.explosions.release(renderer);
        self.heli_wash.release(renderer);
        self.finish_flares.release(renderer);
        self.ambient_fx.release(renderer);
        self.object_fx.release(renderer);
        self.car_damage_fx.release(renderer);
        self.impact_fx.release(renderer);
        self.rain_splash.release(renderer);
        #[cfg(feature = "multiplayer")]
        if let Some(mode) = self.net_client.as_mut() {
            mode.release(renderer);
        }
    }
}

#[cfg(test)]
#[path = "teardown_tests.rs"]
mod tests;
