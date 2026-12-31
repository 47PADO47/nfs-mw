//! Session-only rendering experiments, deliberately separate from persistent graphics settings.

mod debug;
mod nights;
mod rays;
mod sanitize;
pub use debug::LightingDebug;
pub use rays::RayParts;

/// The most local lights (lamps, headlights) a frame may shade, and the most of them with a shadow map.
pub const MAX_LOCAL_LIGHTS: usize = 256;
pub const MAX_LOCAL_SHADOWS: usize = 64;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RenderExperiments {
    /// Procedural atmosphere and sun-lit cloud volume in the native sky pass.
    pub enhanced_sky: bool,
    /// Cloud sunlight attenuation, independent of geometry shadows.
    pub cloud_shadows: bool,
    /// Scale dynamic object environment lighting by local shelter.
    pub per_car_environment: bool,
    /// Spatial wet-film and pooled-water response on eligible reflective surfaces.
    pub enhanced_wet_surfaces: bool,
    /// Layered glow and haze around powered outdoor fixtures.
    pub street_optics: bool,
    /// Directional camera glare on vehicle lights.
    pub vehicle_glare: bool,
    /// Lane-aware pooling and slower runoff on wet roads.
    pub road_drainage: bool,
    /// With drainage: water gathers unevenly along the street, and damp asphalt between the pools is dark at night.
    pub wet_road_detail: bool,
    /// Small puddles and soft lamp streaks on wet sidewalks. Needs `road_drainage`.
    pub wet_sidewalk_detail: bool,
    pub puddle_ripples: bool,
    pub puddle_coverage: f32,
    /// World-space patch size in metres.
    pub puddle_scale: f32,
    pub water_ripples: f32,
    /// How much a continuous water film smooths and polishes wet surfaces outside the pools: 0 a damp film, 1 close
    /// to standing water.
    pub wet_sheen: f32,
    /// Brightness of lights in wet surfaces: lamp glints and bright reflected sources (1 = unboosted).
    pub wet_light_strength: f32,
    /// At night, the brightness of a clear coat's sharp reflection relative to the night world it mirrors (1 = as
    /// bright); chrome, bare metal and rough lobes take its square root.
    pub car_night_reflections: f32,
    /// Brightness of lights in car paint at night: lamp glints and bright reflected sources (1 = unboosted).
    pub car_light_strength: f32,
    /// RT car reflections light what they hit as the world is lit: the night tint and the local lamps.
    pub car_rt_lamp_lighting: bool,
    /// Radius in metres of a street lamp's emitter mirrored in car paint (headlights half of it); 0 a point.
    pub car_lamp_size: f32,
    /// Use hardware geometry queries when the renderer was started with RT support.
    pub ray_road_reflections: bool,
    /// Parts of the hardware reflections that can be compared from the console; never saved.
    pub ray_parts: RayParts,
    /// Hardware reflections on custom glossy materials; rough lobes keep their filtered probe.
    pub ray_car_reflections: bool,
    /// Reflection-only texture cache budget: Low, Balanced, High, Very High.
    pub ray_texture_quality: u32,
    pub ray_car_range: f32,
    pub ray_car_blend: f32,
    /// RT hit contribution relative to the environment fallback.
    pub ray_road_blend: f32,
    /// Reuse fully shaded screen colour at an exact visible RT hit.
    pub ray_road_screen_reuse: f32,
    /// Maximum reflection ray length in metres.
    pub road_reflection_range: f32,
    /// Fraction of the ray range used to blend into the environment fallback.
    pub road_reflection_fade: f32,
    pub sky_wind_speed: f32,
    pub sky_sun_size: f32,
    pub sky_sun_brightness: f32,
    pub sky_brightness: f32,
    pub sky_sunset_warmth: f32,
    /// Reconstructed authored world material families instead of legacy prelit fallback.
    pub original_world_materials: bool,
    /// Reflect the directional sky and horizon on world glazing.
    pub enhanced_windows: bool,
    pub sun_shadows: bool,
    pub local_lamps: bool,
    /// Recognized streetlight fixtures, illuminated at night.
    pub local_street_lights: bool,
    pub local_headlights: bool,
    pub local_traffic_headlights: bool,
    /// Maximum traffic cars contributing physical headlights.
    pub local_traffic_limit: u32,
    pub experimental_night: bool,
    /// Optional continuous, clock-driven day and night.
    pub full_day_night: bool,
    /// Automatically switch the player lights at dusk and dawn.
    pub auto_player_lights: bool,
    /// Player tail and brake lights illuminate nearby surfaces.
    pub local_tail_lights: bool,
    /// Allow moving rear and emergency spill lights to use local shadow maps.
    pub moving_spill_shadows: bool,
    /// Flashing emergency light bars of nearby vehicles illuminate the surfaces around them.
    pub local_emergency_lights: bool,
    /// Brightness of the emergency light-bar spill.
    pub local_emergency_strength: f32,
    /// A police helicopter lights the car it chases with a searchlight at night.
    pub heli_searchlight: bool,
    /// Brightness of that searchlight.
    pub heli_searchlight_strength: f32,
    /// Street lamps differ: warm in side streets, cool on main roads, a few weak or failing. Needs `street_optics`.
    pub local_street_variety: bool,
    /// Signals, signs and shop windows cast their light on the street at night.
    pub local_city_lights: bool,
    /// Brightness of that light.
    pub local_city_strength: f32,
    /// Enhanced sky brightness during the experimental night mode.
    pub night_sky_brightness: f32,
    /// How much the lamps of the cities light the enhanced sky at night. 0 switches it off.
    pub city_sky_glow: f32,
    /// At night the sun's direct light becomes moonlight: the share of it kept on a clear night (shadows and
    /// highlights); the rest turns into soft ambient light.
    pub moonlight: f32,
    /// How much a full overcast takes away of that moonlight (1 = all of it).
    pub moon_cloud_block: f32,
    pub local_light_distance: f32,
    pub local_light_strength: f32,
    /// Streetlight brightness and physical reach, independent of tunnel fixtures.
    pub local_street_strength: f32,
    pub local_street_range: f32,
    /// Apparent bulb glow, independent of the light cast on the world.
    pub local_street_glow: f32,
    /// Shared weather-dependent light scattering from local fixtures.
    pub local_light_fog: f32,
    /// Scatter directional light in the shared fog volume.
    pub sun_shafts: bool,
    /// Directional scattering multiplier.
    pub sun_shaft_strength: f32,
    /// View distance of the shared local-light fog in metres.
    pub local_light_fog_distance: f32,
    /// Shared fog-grid resolution, from 1 (low) to 3 (high).
    pub local_light_fog_quality: u32,
    /// Street haze volumes budget. Kept for saved profiles; the fog budget is `local_light_fog_count`.
    pub local_street_haze_count: u32,
    /// Maximum number of local lights contributing to the shared light fog (0 to 64).
    pub local_light_fog_count: u32,
    pub local_headlight_strength: f32,
    pub local_traffic_headlight_strength: f32,
    /// Scale of the player vehicle's own lamp reach.
    pub local_player_beam_reach: f32,
    /// Aim trim in degrees above the vehicle's normal low-beam setting.
    pub local_player_beam_lift: f32,
    pub local_light_limit: u32,
    pub local_shadow_count: u32,
    pub local_shadow_resolution: u32,
    pub local_shadow_filter: f32,
    pub local_shadow_distance: f32,
    pub local_specular_strength: f32,
    /// Deterministic near-field Vulkan sun visibility, with cascades at distance.
    pub ray_sun_shadows: bool,
    /// Allow a smaller pair of near raster maps when RT covers their main receivers.
    pub ray_shadow_atlas_budget: bool,
    /// Finite sun-disc visibility; hard rays remain an independent comparison.
    pub ray_soft_shadows: bool,
    pub ray_shadow_samples: u32,
    /// Linear mask resolution percentage. 50 traces one quarter as many pixels.
    pub ray_shadow_resolution: u32,
    /// Blend two adjacent spatial estimates without recursive accumulation.
    pub ray_shadow_temporal: bool,
    /// Trace at full resolution, with the full ray count on shadow edges only.
    pub ray_shadow_adaptive: bool,
    /// Trace the light surfaces send to each other in place of an even ambient light (Vulkan ray tracing).
    pub bounce_light: bool,
    /// How much of the traced light replaces the even one, 0 to 1.
    pub bounce_light_strength: f32,
    /// Gain on the sun and lamp light that surfaces pass on.
    pub bounce_light_sun: f32,
    /// The darkest a closed-in surface gets, as a share of its even ambient light.
    pub bounce_light_floor: f32,
    /// One uses the original gather. Two or three trace diffuse paths through the scene.
    pub diffuse_bounces: u32,
    /// Independent paths per half-resolution cell and frame in the multi-bounce modes.
    pub diffuse_paths: u32,
    /// Bounced light keeps more of the shade painted into the art.
    pub diffuse_artistic: bool,
    /// Paths end in light that earlier frames brought to the place.
    pub diffuse_cache: bool,
    /// Bounced light is smoothed by AMD Ray Regeneration, where this machine has it.
    pub diffuse_regeneration: bool,
    pub ray_shadow_filter: f32,
    pub ray_shadow_range: f32,
    pub ray_shadow_length: f32,
    pub ray_shadow_bias: f32,
    /// Reuse exact static depth while redrawing moving casters every frame.
    pub cached_shadows: bool,
    /// Reuse local probes within a bounded time and movement budget.
    pub cached_reflections: bool,
    /// Trace current scene colour only on glossy materials, with probe fallback.
    pub screen_reflections: bool,
    /// None uses custom cascades; Some fits one perspective shadow projection.
    pub shadow_projection: Option<crate::ShadowProjection>,
    /// Short motion-reprojected stabilization of cascaded visibility.
    pub cascade_temporal: bool,
    pub far_shadows: bool,
    /// Outer cascade coverage relative to the detailed range.
    pub far_shadow_scale: f32,
    pub contact_shadows: bool,
    /// With contact shadows: long screen-space sun shadows (60 depth samples towards the sun) in place of the
    /// short contact march.
    pub screen_space_shadows: bool,
    pub clearcoat: bool,
    /// Opt-in surfaces use calibrated highlights and filtered environment reflections.
    pub paint_response: bool,
    /// With `paint_response`: paint, metal and glass as layers of clear coat, flakes and body colour with physical
    /// reflectance (docs/specs/layered-car-paint.md). Off keeps the response from before.
    pub layered_paint: bool,
    /// Reproject current local capture depth for nearby custom surfaces.
    pub local_reflection_correction: bool,
    /// The game may match custom car lights to authored world lighting.
    pub weather_car_lighting: bool,
    pub car_skylight: bool,
    pub world_ambient: bool,
    /// Minimum ambient share of authored prelit illumination; dark baked art receives a larger share.
    pub world_ambient_share: f32,
    /// Strength of the scene ambient colour in additional shaded regions.
    pub world_ambient_tint: f32,
    /// Replace a portion of authored ambient with directional sky/ground illumination.
    pub world_skylight: bool,
    pub world_skylight_strength: f32,
    /// Break up the repetition of tiled terrain, cliff and concrete textures the game flags
    /// (`RenderBackend::set_texture_variation`). Off keeps every texture as authored.
    pub texture_variation: bool,
    /// Vary the same textures with the picture in place (variation maps, wear), instead of `texture_variation`.
    pub surface_variation: bool,
    /// Strength of the wear that comes with it.
    pub surface_wear: f32,
    /// Draw the decals the game placed on world surfaces (`RenderBackend::set_surface_layers`).
    pub surface_decals: bool,
    /// Parallax occlusion mapping on normal-mapped scenery whose normal map carries a height in alpha (a texture mod's
    /// DXT5 normal map). Maps without alpha read as flat and keep their look.
    pub parallax: bool,
    /// Relief depth of a full alpha swing, in centimetres.
    pub parallax_depth: f32,
    /// Most height samples per pixel; grazing views take the most.
    pub parallax_steps: u32,
    /// Distance over which parallax fades out, in metres.
    pub parallax_distance: f32,
    /// World-space close-range slope and roughness detail on road asphalt (`RoadSurface`), high-passed so the
    /// authored colour, cracks and markings stay as they are. Off keeps every road as authored.
    pub road_detail: bool,
    /// Detail slope and roughness scale; 1 keeps the source field's (whose 4 mm texels hold less than half the slope of the
    /// photographed surface at 1 mm), 1.5 the default.
    pub road_detail_strength: f32,
    /// World size of one repeat of the detail field, in metres.
    pub road_detail_scale: f32,
    /// Distance in metres at which the detail has faded out.
    pub road_detail_distance: f32,
    /// Road paint as its own material on painted asphalt: no aggregate detail, smoother, a wet film and a
    /// retroreflection of lights seen from near their own direction (headlights).
    pub road_paint: bool,
    /// Brightness of that retroreflection; 1 is a typical dry glass-bead marking.
    pub road_paint_retroreflection: f32,
    /// Raised retroreflective markers (Botts' dots) on the yellow centre lines.
    pub road_paint_markers: bool,
    /// World-anchored, zero-mean tone, grime, gloss and paint-wear variation on road materials, so repeated strips differ.
    pub road_variation: bool,
    pub road_variation_strength: f32,
    /// Largest noise size in metres (smaller octaves at a third and a ninth of it).
    pub road_variation_scale: f32,
    /// Polished wheel paths and a darker lane centre on the lane strips.
    pub road_variation_wheel_paths: bool,
    /// Paint worn where tyres roll and in stretches, dirty towards the gutter, cracked through, with faint ghost lines.
    pub road_variation_paint: bool,
    /// Oil drips, tar-sealed cracks, tyre rubber where cars wait, skid marks, and an oil sheen when wet.
    pub road_variation_stains: bool,
    /// Fallen leaves along kerbs, gutters and lane edges, out of the wheel paths.
    pub road_variation_leaves: bool,
    /// Use roughness-based direct highlights for normal-mapped scenery.
    pub world_specular: bool,
    /// Widen unresolved world highlights before raster output.
    pub world_specular_aa: bool,
    /// Steer the directional world ambient light with XeGTAO.
    pub bent_normal_ao: bool,
    pub freeze_sun: bool,
    pub lighting_debug: LightingDebug,
    /// Overall indirect lighting multiplier, independent of hemisphere calibration.
    pub indirect_strength: f32,
    pub sky_strength: f32,
    pub ground_strength: f32,
    pub soft_shadows: bool,
    /// Integrate wide penumbras with a dense tent footprint; independent of blocker search.
    pub dense_shadow_filter: bool,
    /// Double the nearest cascade's density by reducing its coverage, retaining the other cascades.
    pub near_shadow_focus: bool,
    /// Broader near coverage with independently sized first and second cascade maps.
    pub wide_shadow_detail: bool,
    pub shadow_detail_resolution: u32,
    pub original_shadows: bool,
    /// Directional light angular radius in degrees.
    pub sun_angle: f32,
    pub shadow_resolution: u32,
    pub shadow_distance: f32,
    /// Skip static scenery smaller than this radius in separate shadow feeds.
    /// Zero preserves every caster. Vehicles and dynamic props are unaffected.
    pub shadow_caster_min_radius: f32,
    pub shadow_filter: f32,
    pub contact_length: f32,
}

impl Default for RenderExperiments {
    fn default() -> Self {
        Self {
            enhanced_sky: true,
            cloud_shadows: false,
            per_car_environment: false,
            enhanced_wet_surfaces: false,
            street_optics: false,
            vehicle_glare: false,
            road_drainage: false,
            wet_road_detail: true,
            wet_sidewalk_detail: true,
            puddle_ripples: false,
            puddle_coverage: 0.7,
            puddle_scale: 7.0,
            water_ripples: 0.5,
            wet_sheen: 0.6,
            wet_light_strength: 2.0,
            car_night_reflections: 2.0,
            car_light_strength: 2.0,
            car_rt_lamp_lighting: true,
            car_lamp_size: 0.25,
            road_reflection_range: 320.0,
            road_reflection_fade: 0.65,
            ray_road_reflections: true,
            ray_sun_shadows: false,
            ray_shadow_atlas_budget: true,
            ray_soft_shadows: false,
            ray_shadow_samples: 4,
            ray_shadow_resolution: 50,
            ray_shadow_temporal: false,
            ray_shadow_adaptive: true,
            bounce_light: false,
            bounce_light_strength: 1.0,
            bounce_light_sun: 3.0,
            bounce_light_floor: 0.5,
            diffuse_bounces: 1,
            diffuse_paths: 1,
            diffuse_artistic: false,
            diffuse_cache: true,
            diffuse_regeneration: false,
            ray_shadow_filter: 0.75,
            ray_shadow_range: 100.0,
            ray_shadow_length: 300.0,
            ray_shadow_bias: 0.006,
            ray_car_reflections: false,
            ray_texture_quality: 1,
            ray_car_range: 320.0,
            ray_car_blend: 1.0,
            ray_road_blend: 1.0,
            ray_parts: RayParts::default(),
            ray_road_screen_reuse: 1.0,
            sky_wind_speed: 2.0,
            sky_sun_size: 2.0,
            sky_sun_brightness: 1.0,
            sky_brightness: 1.0,
            sky_sunset_warmth: 1.0,
            original_world_materials: false,
            enhanced_windows: false,
            sun_shadows: false,
            local_lamps: false,
            local_street_lights: false,
            local_headlights: false,
            local_traffic_headlights: false,
            local_traffic_limit: 4,
            experimental_night: false,
            full_day_night: false,
            auto_player_lights: true,
            local_tail_lights: false,
            moving_spill_shadows: false,
            local_emergency_lights: false,
            local_emergency_strength: 1.0,
            heli_searchlight: true,
            heli_searchlight_strength: 1.0,
            local_street_variety: true,
            local_city_lights: true,
            local_city_strength: 1.0,
            night_sky_brightness: 0.18,
            city_sky_glow: 1.0,
            moonlight: 0.2,
            moon_cloud_block: 0.9,
            local_light_distance: 160.0,
            local_light_strength: 1.0,
            local_street_strength: 1.5,
            local_street_range: 35.0,
            local_street_glow: 1.0,
            local_light_fog: 0.5,
            sun_shafts: false,
            sun_shaft_strength: 1.0,
            local_light_fog_distance: 200.0,
            local_light_fog_quality: 2,
            local_street_haze_count: 8,
            local_light_fog_count: 8,
            local_headlight_strength: 1.15,
            local_traffic_headlight_strength: 1.15,
            local_player_beam_reach: 1.55,
            local_player_beam_lift: 0.55,
            local_light_limit: 128,
            local_shadow_count: 8,
            local_shadow_resolution: 1024,
            local_shadow_filter: 1.0,
            local_shadow_distance: 80.0,
            local_specular_strength: 0.15,
            cached_shadows: false,
            cached_reflections: false,
            screen_reflections: false,
            shadow_projection: None,
            cascade_temporal: false,
            far_shadows: false,
            far_shadow_scale: 3.0,
            contact_shadows: false,
            screen_space_shadows: false,
            clearcoat: false,
            paint_response: true,
            layered_paint: false,
            local_reflection_correction: true,
            weather_car_lighting: true,
            car_skylight: false,
            world_ambient: false,
            world_ambient_share: 0.6,
            world_ambient_tint: 0.35,
            world_skylight: false,
            world_skylight_strength: 0.65,
            texture_variation: false,
            surface_variation: true,
            surface_wear: 1.0,
            surface_decals: true,
            parallax: false,
            parallax_depth: 4.0,
            parallax_steps: 24,
            parallax_distance: 40.0,
            road_detail: false,
            road_detail_strength: 1.5,
            road_detail_scale: 1.0,
            road_detail_distance: 30.0,
            road_paint: false,
            road_paint_retroreflection: 1.0,
            road_paint_markers: true,
            road_variation: false,
            road_variation_strength: 0.75,
            road_variation_scale: 40.0,
            road_variation_wheel_paths: true,
            road_variation_paint: true,
            road_variation_stains: true,
            road_variation_leaves: true,
            world_specular: false,
            world_specular_aa: false,
            bent_normal_ao: false,
            freeze_sun: false,
            lighting_debug: LightingDebug::Off,
            indirect_strength: 1.0,
            sky_strength: 0.8,
            ground_strength: 0.5,
            soft_shadows: true,
            dense_shadow_filter: false,
            near_shadow_focus: false,
            wide_shadow_detail: false,
            shadow_detail_resolution: 4096,
            original_shadows: true,
            sun_angle: 0.27,
            shadow_resolution: 2048,
            shadow_distance: 160.0,
            shadow_caster_min_radius: 0.0,
            shadow_filter: 1.0,
            contact_length: 0.35,
        }
    }
}

#[derive(Debug, Clone, Copy, Default)]
pub struct ExperimentStats {
    pub supported: bool,
    /// CPU command preparation only, not GPU elapsed time.
    pub shadow_cpu_ms: f32,
    pub shadow_draws: u32,
    pub shadow_cached_cascades: u32,
    pub shadow_instances: u32,
    pub cascades: u32,
    pub map_mib: u32,
    pub gpu_frame_ms: Option<f32>,
    pub gpu_shadow_ms: Option<f32>,
    pub gpu_contact_ms: Option<f32>,
    pub gpu_ao_ms: Option<f32>,
}

#[cfg(test)]
mod tests;
