//! Bounds of the render experiment controls and what they imply.

use super::RenderExperiments;

impl RenderExperiments {
    pub fn sanitized(self) -> Self {
        Self {
            city_sky_glow: finite(self.city_sky_glow, 1.0).clamp(0.0, 2.0),
            night_sky_brightness: finite(self.night_sky_brightness, 0.18).clamp(0.05, 0.4),
            moonlight: finite(self.moonlight, 0.2).clamp(0.0, 1.0),
            moon_cloud_block: finite(self.moon_cloud_block, 0.9).clamp(0.0, 1.0),
            local_light_distance: finite(self.local_light_distance, 160.0).clamp(80.0, 1000.0),
            local_headlight_strength: finite(self.local_headlight_strength, 1.15).clamp(0.0, 5.0),
            local_traffic_headlight_strength: finite(self.local_traffic_headlight_strength, 1.15).clamp(0.0, 5.0),
            local_player_beam_reach: finite(self.local_player_beam_reach, 1.55).clamp(0.75, 2.0),
            local_player_beam_lift: finite(self.local_player_beam_lift, 0.55).clamp(-1.0, 1.5),
            local_emergency_strength: finite(self.local_emergency_strength, 1.0).clamp(0.0, 5.0),
            heli_searchlight_strength: finite(self.heli_searchlight_strength, 1.0).clamp(0.0, 3.0),
            local_city_strength: finite(self.local_city_strength, 1.0).clamp(0.0, 3.0),
            local_light_limit: self.local_light_limit.clamp(8, super::MAX_LOCAL_LIGHTS as u32),
            local_traffic_limit: self.local_traffic_limit.min(8),
            local_shadow_count: self.local_shadow_count.min(super::MAX_LOCAL_SHADOWS as u32),
            local_shadow_resolution: match self.local_shadow_resolution {
                0..=512 => 512,
                513..=1024 => 1024,
                _ => 2048,
            },
            local_shadow_distance: finite(self.local_shadow_distance, 80.0).clamp(20.0, 400.0),
            local_specular_strength: finite(self.local_specular_strength, 0.15).clamp(0.0, 1.0),
            local_shadow_filter: finite(self.local_shadow_filter, 1.0).clamp(0.0, 3.0),
            local_light_strength: finite(self.local_light_strength, 1.0).clamp(0.0, 5.0),
            local_street_strength: finite(self.local_street_strength, 1.5).clamp(0.0, 5.0),
            local_street_glow: finite(self.local_street_glow, 1.0).clamp(0.0, 2.0),
            sun_shaft_strength: finite(self.sun_shaft_strength, 1.0).clamp(0.0, 4.0),
            local_light_fog: finite(self.local_light_fog, 0.5).clamp(0.0, 4.0),
            local_light_fog_distance: finite(self.local_light_fog_distance, 200.0).clamp(80.0, 600.0),
            local_light_fog_quality: self.local_light_fog_quality.clamp(1, 3),
            local_street_haze_count: self.local_street_haze_count.min(64),
            local_light_fog_count: self.local_light_fog_count.min(64),
            local_street_range: finite(self.local_street_range, 35.0).clamp(10.0, 120.0),
            world_skylight_strength: finite(self.world_skylight_strength, 0.65).clamp(0.0, 1.0),
            parallax_depth: finite(self.parallax_depth, 4.0).clamp(0.0, 15.0),
            parallax_steps: self.parallax_steps.clamp(4, 64),
            parallax_distance: finite(self.parallax_distance, 40.0).clamp(5.0, 200.0),
            road_detail_strength: finite(self.road_detail_strength, 1.5).clamp(0.0, 3.0),
            road_detail_scale: finite(self.road_detail_scale, 1.0).clamp(0.25, 4.0),
            road_detail_distance: finite(self.road_detail_distance, 30.0).clamp(5.0, 120.0),
            road_paint_retroreflection: finite(self.road_paint_retroreflection, 1.0).clamp(0.0, 3.0),
            road_variation_strength: finite(self.road_variation_strength, 0.75).clamp(0.0, 2.0),
            road_variation_scale: finite(self.road_variation_scale, 40.0).clamp(10.0, 120.0),
            puddle_coverage: finite(self.puddle_coverage, 0.7).clamp(0.0, 1.0),
            puddle_scale: finite(self.puddle_scale, 7.0).clamp(2.0, 30.0),
            road_reflection_range: finite(self.road_reflection_range, 320.0).clamp(80.0, 800.0),
            road_reflection_fade: finite(self.road_reflection_fade, 0.65).clamp(0.1, 0.9),
            ray_shadow_samples: match self.ray_shadow_samples {
                2 => 2,
                0..=4 => 4,
                5..=8 => 8,
                _ => 16,
            },
            ray_shadow_resolution: match self.ray_shadow_resolution {
                0..=50 => 50,
                _ => 100,
            },
            far_shadow_scale: finite(self.far_shadow_scale, 3.0).clamp(1.0, 5.0),
            bounce_light_strength: finite(self.bounce_light_strength, 1.0).clamp(0.0, 1.0),
            bounce_light_sun: finite(self.bounce_light_sun, 3.0).clamp(0.0, 8.0),
            diffuse_paths: self.diffuse_paths.clamp(1, 8),
            diffuse_bounces: self.diffuse_bounces.clamp(1, 3),
            bounce_light_floor: finite(self.bounce_light_floor, 0.5).clamp(0.0, 1.0),
            ray_shadow_filter: finite(self.ray_shadow_filter, 0.75).clamp(0.0, 2.0),
            ray_shadow_range: finite(self.ray_shadow_range, 100.0).clamp(10.0, 240.0),
            ray_shadow_length: finite(self.ray_shadow_length, 300.0).clamp(40.0, 800.0),
            ray_shadow_bias: finite(self.ray_shadow_bias, 0.006).clamp(0.001, 0.05),
            ray_texture_quality: self.ray_texture_quality.min(3),
            ray_car_range: finite(self.ray_car_range, 320.0).clamp(40.0, 800.0),
            ray_car_blend: finite(self.ray_car_blend, 1.0).clamp(0.0, 1.0),
            ray_road_blend: finite(self.ray_road_blend, 1.0).clamp(0.0, 1.0),
            ray_road_screen_reuse: finite(self.ray_road_screen_reuse, 1.0).clamp(0.0, 1.0),
            water_ripples: finite(self.water_ripples, 0.5).clamp(0.0, 2.0),
            wet_sheen: finite(self.wet_sheen, 0.6).clamp(0.0, 1.0),
            wet_light_strength: finite(self.wet_light_strength, 2.0).clamp(0.0, 5.0),
            car_night_reflections: finite(self.car_night_reflections, 2.0).clamp(0.25, 3.0),
            car_light_strength: finite(self.car_light_strength, 2.0).clamp(0.0, 5.0),
            car_lamp_size: finite(self.car_lamp_size, 0.25).clamp(0.0, 1.0),
            sky_wind_speed: finite(self.sky_wind_speed, 2.0).clamp(0.0, 12.0),
            sky_sun_size: finite(self.sky_sun_size, 2.0).clamp(0.5, 3.0),
            sky_sun_brightness: finite(self.sky_sun_brightness, 1.0).clamp(0.0, 3.0),
            sky_brightness: finite(self.sky_brightness, 1.0).clamp(0.25, 2.0),
            sky_sunset_warmth: finite(self.sky_sunset_warmth, 1.0).clamp(0.0, 2.0),
            shadow_resolution: self.shadow_resolution.clamp(512, 8192).next_power_of_two(),
            shadow_detail_resolution: self
                .shadow_detail_resolution
                .clamp(512, 8192)
                .next_power_of_two()
                .max(self.shadow_resolution.clamp(512, 8192).next_power_of_two()),
            indirect_strength: finite(self.indirect_strength, 1.0).clamp(0.0, 2.0),
            sky_strength: finite(self.sky_strength, 0.8).clamp(0.0, 2.0),
            ground_strength: finite(self.ground_strength, 0.5).clamp(0.0, 2.0),
            world_ambient_share: finite(self.world_ambient_share, 0.6).clamp(0.35, 0.9),
            world_ambient_tint: finite(self.world_ambient_tint, 0.35).clamp(0.0, 1.0),
            sun_angle: finite(self.sun_angle, 0.27).clamp(0.0, 2.0),
            shadow_distance: finite(self.shadow_distance, 160.0).clamp(40.0, 320.0),
            shadow_caster_min_radius: finite(self.shadow_caster_min_radius, 0.0).clamp(0.0, 5.0),
            shadow_filter: finite(self.shadow_filter, 1.0).clamp(0.0, 3.0),
            contact_length: finite(self.contact_length, 0.35).clamp(0.05, 0.8),
            ..self
        }
    }

    pub fn caster_distance(self) -> f32 {
        if !self.sun_shadows {
            return 0.0;
        }
        if let Some(projection) = self.shadow_projection {
            return projection.frustum[1];
        }
        self.shadow_distance
            * match self.far_shadows {
                true => finite(self.far_shadow_scale, 3.0).clamp(1.0, 5.0),
                false => 1.0,
            }
    }
}

fn finite(value: f32, fallback: f32) -> f32 {
    if value.is_finite() {
        return value;
    }
    fallback
}
