//! The pages of the graphics panel, and what each puts back when it is reset.
use super::*;
use crate::settings::{Partial, RendererKind, VisualStyle};

macro_rules! tabs {
    ($($(#[$meta:meta])* $name:ident),* $(,)?) => {
        /// The pages, in the order of the list at the left.
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
        pub(super) enum Tab { $($(#[$meta])* $name),* }

        impl Tab {
            pub(super) const ALL: [Self; 13] = [$(Self::$name),*];
            pub(super) const LABELS: [&str; 13] = [$(stringify!($name)),*];
        }
    };
}

tabs!(
    #[default]
    Overview,
    Video,
    Advanced,
    Look,
    Lighting,
    Shadows,
    Materials,
    Roads,
    Reflections,
    Detail,
    Effects,
    Sky,
    Diagnostics,
);

impl Tab {
    pub(super) fn label(self) -> &'static str {
        Self::LABELS[self as usize]
    }

    /// How many pages everyone sees; the ones after them hold every single value.
    pub(super) const SIMPLE: usize = 3;

    pub(super) fn for_developers(self) -> bool {
        self as usize >= Self::SIMPLE
    }

    /// The page called `name`, in any case; the sky's page was called `weather` and `environment` before.
    pub(super) fn parse(name: &str) -> Option<Self> {
        match name {
            "environment" | "weather" => Some(Self::Sky),
            _ => Self::ALL.into_iter().find(|tab| tab.label().eq_ignore_ascii_case(name)),
        }
    }
}

/// Copy fields of one value to another: what one page holds.
macro_rules! copy {
    ($from:expr => $to:expr; $($field:ident),* $(,)?) => { $($to.$field = $from.$field;)* };
}

pub(super) fn reset(lab: &mut GraphicsLab, settings: &mut Settings) {
    let everywhere = matches!(lab.tab, Tab::Video | Tab::Detail | Tab::Sky);
    if !everywhere && !super::view::blackbox(lab, settings) {
        super::bevy::reset(lab.tab, settings);
        return;
    }
    let d = defaults(settings);
    let (from, to) = (&d.appearance.lighting, &mut lab.options);
    match lab.tab {
        Tab::Video => super::video::reset(settings),
        Tab::Look => {
            copy!(d => settings; visual_treatment);
            copy!(d.appearance => settings.appearance; auto_exposure, optics, vignette, film, colour);
            settings.appearance.treatment_strength = d.appearance.treatment_strength;
        }
        Tab::Lighting => lighting(from, to, settings, &d),
        Tab::Shadows => shadows(from, to),
        Tab::Materials => {
            settings.texture_filtering = d.texture_filtering;
            copy!(from => to; enhanced_windows, original_world_materials, world_specular, world_specular_aa, texture_variation, surface_variation, surface_wear, surface_decals);
            copy!(from => to; parallax, parallax_depth, parallax_distance, parallax_steps);
        }
        Tab::Roads => roads(from, to, settings, &d),
        Tab::Reflections => {
            copy!(d => settings; reflections, reflection_cube_size, reflection_mirror_size, reflection_pow2);
            copy!(d => settings; mirror_tint, reflection_extra);
            copy!(from => to; cached_reflections, screen_reflections, ray_car_reflections, ray_car_range, ray_car_blend);
            copy!(from => to; ray_texture_quality, car_night_reflections, car_light_strength, car_rt_lamp_lighting);
            copy!(from => to; car_lamp_size);
        }
        Tab::Detail => settings.detail = d.detail,
        Tab::Effects => super::effects::reset(settings, &d),
        Tab::Sky => {
            super::environment::set_full_cycle(lab, from.full_day_night);
            let to = &mut lab.options;
            copy!(from => to; enhanced_sky, cloud_shadows, sky_wind_speed, sky_brightness, sky_sun_size);
            copy!(from => to; sky_sun_brightness, sky_sunset_warmth, night_sky_brightness, city_sky_glow, moonlight, moon_cloud_block);
            copy!(from => to; experimental_night, auto_player_lights);
            settings.rain_droplet_scale = 0.5;
        }
        Tab::Overview | Tab::Advanced | Tab::Diagnostics => {}
    }
}

/// The cars, the world's light, ambient occlusion and the lamps.
fn lighting(from: &RenderExperiments, to: &mut RenderExperiments, settings: &mut Settings, d: &Settings) {
    copy!(d => settings; car_shading, ao, ao_intensity, ao_depth_mips, ao_method);
    settings.ao_compare = false;
    copy!(from => to; paint_response, layered_paint, clearcoat, local_reflection_correction, weather_car_lighting, car_skylight);
    copy!(from => to; per_car_environment, indirect_strength, sky_strength, ground_strength);
    copy!(from => to; world_ambient, world_ambient_share, world_ambient_tint, world_skylight, world_skylight_strength);
    copy!(from => to; bounce_light, bounce_light_strength, bounce_light_sun, bounce_light_floor);
    copy!(from => to; diffuse_bounces, diffuse_paths, diffuse_artistic, diffuse_cache, diffuse_regeneration);
    copy!(from => to; sun_shafts, sun_shaft_strength, street_optics, vehicle_glare, moving_spill_shadows);
    copy!(from => to; local_lamps, local_street_lights, local_headlights, local_traffic_headlights, local_tail_lights);
    copy!(from => to; local_emergency_lights, local_emergency_strength, heli_searchlight, heli_searchlight_strength);
    copy!(from => to; local_city_lights, local_city_strength, local_street_variety);
    copy!(from => to; local_light_distance, local_light_strength, local_light_limit, local_traffic_limit);
    copy!(from => to; local_street_strength, local_street_range, local_street_glow, local_street_haze_count);
    copy!(from => to; local_light_fog, local_light_fog_distance, local_light_fog_quality, local_light_fog_count);
    copy!(from => to; local_headlight_strength, local_traffic_headlight_strength, local_specular_strength);
    copy!(from => to; local_player_beam_reach, local_player_beam_lift);
    copy!(from => to; local_shadow_count, local_shadow_resolution, local_shadow_filter, local_shadow_distance);
}

fn shadows(from: &RenderExperiments, to: &mut RenderExperiments) {
    copy!(from => to; sun_shadows, original_shadows, shadow_projection, cached_shadows, cascade_temporal);
    copy!(from => to; far_shadows, far_shadow_scale, near_shadow_focus, wide_shadow_detail, dense_shadow_filter);
    copy!(from => to; shadow_distance, shadow_resolution, shadow_detail_resolution, shadow_filter);
    copy!(from => to; shadow_caster_min_radius, soft_shadows, sun_angle);
    copy!(from => to; contact_shadows, contact_length, screen_space_shadows);
    copy!(from => to; ray_sun_shadows, ray_shadow_atlas_budget, ray_soft_shadows, ray_shadow_samples);
    copy!(from => to; ray_shadow_resolution, ray_shadow_temporal, ray_shadow_adaptive);
    copy!(from => to; ray_shadow_filter, ray_shadow_range, ray_shadow_length, ray_shadow_bias);
}

fn roads(from: &RenderExperiments, to: &mut RenderExperiments, settings: &mut Settings, d: &Settings) {
    copy!(d => settings; road_reflections, road_reflection_resolution);
    copy!(from => to; road_detail, road_detail_strength, road_detail_scale, road_detail_distance);
    copy!(from => to; road_paint, road_paint_retroreflection, road_paint_markers);
    copy!(from => to; road_variation, road_variation_strength, road_variation_scale, road_variation_wheel_paths);
    copy!(from => to; road_variation_paint, road_variation_stains, road_variation_leaves);
    copy!(from => to; enhanced_wet_surfaces, road_drainage, wet_road_detail, wet_sidewalk_detail, puddle_ripples, puddle_coverage, puddle_scale);
    copy!(from => to; water_ripples, wet_sheen, wet_light_strength);
    copy!(from => to; ray_road_reflections, ray_road_blend, ray_road_screen_reuse);
    copy!(from => to; road_reflection_range, road_reflection_fade);
}

pub(super) fn defaults(settings: &Settings) -> Settings {
    let mut defaults = match settings.renderer {
        RendererKind::Blackbox => crate::settings::look::standard(),
        RendererKind::Bevy => Settings::from(Partial::default()),
    };
    defaults.renderer = settings.renderer;
    defaults.appearance.quality = settings.appearance.quality;
    let style = match settings.appearance.style {
        VisualStyle::Custom => VisualStyle::Enhanced,
        v => v,
    };
    defaults.select_visual_style(style);
    defaults
}
