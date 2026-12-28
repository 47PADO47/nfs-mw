//! Authored projected road captures. This is separate from car environment cubes.
pub(super) mod cull;
#[cfg(test)]
mod fast_spray_tests;
pub(super) mod geometry;
#[cfg(test)]
mod installed_tests;
#[cfg(test)]
mod pop_in_tests;
#[cfg(test)]
mod rain_drive_tests;
mod ray_scene;
mod roofs;
mod state;
#[cfg(test)]
mod tests;
pub(in crate::scenes::world) mod vehicles;
pub(super) use state::WetRoad;

use super::{WorldScene, visibility};
use crate::settings::RoadReflections;
use blackbox_gfx::{FrameParams, ProjectedReflectionScene, RenderBackend};

impl WorldScene {
    pub(super) fn update_wet_reflections(&mut self, renderer: &mut dyn RenderBackend, aspect: f32) {
        self.update_ray_scene(renderer, aspect);
        renderer.set_surface_water(self.surface_water());
        renderer.set_sheltered_roads(&self.wet_road.roofs_near(self.gameplay_lens(aspect).position));
        renderer.set_rain_roofs(self.rain_roofs(aspect));
        renderer.set_road_looks(&crate::modding::content::roads::looks());
        let options = renderer.render_experiments();
        let active = renderer.capabilities().projected_reflections
            && options.original_world_materials
            && self.wet_road.eligible();
        if !active || options.enhanced_wet_surfaces {
            renderer.set_projected_reflection_scene(None);
            self.wet_road.instances.clear();
            return;
        }
        let lens = self.gameplay_lens(aspect);
        // Match the playable reference's corrected projection. Stock target-aspect correction is
        // documented separately; resolution enhancements must not change the framing.
        let frame = FrameParams {
            view: lens.view,
            projection: lens.projection,
            camera_position: lens.position,
            light_dir: self.sun.direction(),
            clear_color: self.fog_colour(),
            fog: Some(self.city_weather.distance_fog(self.fog_distance)),
            scattering: self.scattering(),
            surface_light: self.surface_light(),
            camera_cut: true,
            shadow_tuning: None,
        };
        let camera = visibility::Camera {
            view_proj: frame.view_proj(),
            position: lens.position.to_array(),
            forward: lens.forward.to_array(),
            fov_y_radians: lens.fov_y_degrees.to_radians(),
            light_dir: self.sun.direction().to_array(),
        };
        // Enhanced captures retain small sources and cull their reflected mesh bounds.
        geometry::scenery_sets(
            self.residency.reflection_sets(),
            &camera,
            self.residency.props(),
            self.wet_road.resolution.size()[1] as f32,
            &mut self.wet_road.instances,
        );
        if options.original_world_materials {
            self.residency.sky.place(
                &self.residency.shared,
                &mut self.wet_road.instances,
                lens.position,
                super::sky::View::RoadReflection,
            );
        }
        self.append_wet_vehicles();
        visibility::sort_by_mesh(&mut self.wet_road.instances);
        renderer.set_projected_reflection_scene(Some(ProjectedReflectionScene {
            frame,
            instances: &self.wet_road.instances,
            size: self.wet_road.resolution.size(),
            // Enhanced receivers filter the film themselves, preserving sharp puddle detail.
            blur: self.wet_road.quality == RoadReflections::Blurred && !options.enhanced_wet_surfaces,
        }));
    }

    fn append_wet_vehicles(&mut self) {
        if !matches!(self.wet_road.quality, RoadReflections::Vehicles | RoadReflections::Blurred) {
            return;
        }
        if let Some(drive) = self.players.lead() {
            drive.road_reflection_instances(&mut self.wet_road.instances);
        }
        if let Some(traffic) = &self.traffic {
            traffic.road_reflection_instances(&mut self.wet_road.instances);
        }
    }
}
