//! Reflection geometry follows resident world objects, independent of the camera frustum.
use super::super::{WorldScene, visibility};
use blackbox_gfx::RenderBackend;
impl WorldScene {
    pub(super) fn update_ray_scene(&mut self, renderer: &mut dyn RenderBackend, aspect: f32) {
        if !renderer.ray_reflections_enabled() {
            return;
        }
        let lens = self.gameplay_lens(aspect);
        let options = renderer.render_experiments();
        let camera = visibility::Camera {
            view_proj: lens.view_proj(),
            position: lens.position.to_array(),
            forward: lens.forward.to_array(),
            fov_y_radians: lens.fov_y_degrees.to_radians(),
            light_dir: self.sun.direction().to_array(),
        };
        // Sway only what the main view sways (in view, or a nearby off-camera caster), so it merges with the main
        // draw. Off-screen scenery stays at rest: its transform stays bit-identical and keeps the TLAS reusable.
        let sway = blackbox_scenery::sway::SwayFrame {
            phase: blackbox_scenery::layout::MOST_WANTED.sway.phase(self.clock),
            axis: self.wind.axis(0, lens.position, lens.forward).to_array(),
        };
        let caster_distance = match self.shadow_feed.fed {
            true => 0.0,
            false => self.shadow_quality.sampling().2,
        };
        let reach = options.road_reflection_range.max(options.ray_car_range) + 80.0;
        visibility::collect_around(
            self.residency.cull_tiles(),
            &camera,
            &blackbox_scenery::layout::MOST_WANTED.lod,
            self.residency.props(),
            &self.scenery_groups,
            (reach, caster_distance),
            &mut self.detail,
            Some(sway),
            &mut self.wet_road.instances,
        );
        // Turning signs and blades stand as the main view draws them, not beside a second one at rest.
        self.residency.animate_simple_models(&mut self.wet_road.instances, self.clock);
        // Vehicle geometry is merged from the actual main draw, keeping wheel/damage transforms.
        super::super::local_lights::set_instance_emission(&mut self.wet_road.instances, &self.fixture_emission);
        renderer.set_ray_reflection_instances(&self.wet_road.instances);
    }
}
