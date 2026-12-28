//! The surroundings of a menu room (a garage, the car lot, the safe house, the showroom): its own fixed ones, whatever hour,
//! weather or chase the world was left in. Every scene that is not the world gets them, so a car looks the same in a room at
//! noon and at midnight. The world sets its own again before its next frame.
use blackbox_gfx::RenderBackend;

/// Clears what the last scene left in the renderer. Call it before the room uploads: the picture of the room its car reflects
/// is taken once, in the light set by then.
pub(crate) fn enter(renderer: &mut dyn RenderBackend) {
    hold(renderer);
    renderer.set_focus_filter(Default::default());
    renderer.set_motion_blur(None);
    renderer.set_local_lights(&[]);
    renderer.set_ray_reflection_instances(&[]);
    // Particles and the drops on the lens.
    renderer.set_effects(&blackbox_gfx::EffectLayer::default());
}

/// Dry, no night, no weather, no chase and no grade by the hour, every frame. The same values again cost nothing.
pub(crate) fn hold(renderer: &mut dyn RenderBackend) {
    renderer.set_surface_water(Default::default());
    renderer.set_projected_reflection_scene(None);
    // Not `None`: that is the "Always night" option.
    renderer.set_night_blend(Some(0.0));
    renderer.set_sky_state(Default::default());
    renderer.set_sun_glare(None);
    renderer.set_colour_look(Default::default());
    renderer.set_colour_grade(None);
}
