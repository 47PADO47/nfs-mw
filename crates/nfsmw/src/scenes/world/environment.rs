//! Lighting comparison controls; no simulation step or asset reload on selection.

use super::{DayClock, WorldScene};
use crate::viewer::Environment;

/// Long enough for the air to fill with drops.
const SETTLE_SECONDS: f32 = 2.0;

impl WorldScene {
    pub(crate) fn restore_career_clock(&mut self, clock: DayClock) {
        self.day = clock;
        self.update_day(0.0, true);
        self.reflection_last = None;
    }

    pub(super) fn restore_roaming_weather(&mut self) {
        self.day.clear_story_overcast();
        self.rain.clear_nis_override();
        if !self.race.as_ref().is_some_and(|race| race.origin.race.story.dday) {
            self.rain.set_story_override(0.0);
        }
    }

    pub(super) fn environment_state(&self) -> Environment {
        Environment {
            cloud_override: self.atmosphere.override_amount(),
            cloud_intensity: self.visible_overcast(),
            cloud_target: self.atmosphere.target(self.focus(), self.rain.target()),
            rain_intensity: self.rain.intensity(),
            road_wetness_override: self.wet_road.override_amount,
            road_wetness: self.wet_road.amount(),
            authored_clouds: self.atmosphere.has_authored_map(),
            sun_direction: self.sun.visible().to_array(),
            dusk_blend: nfsmw_data::time_of_day::dusk_factor(self.sun.preset_height()),
            ..self.day.environment()
        }
    }

    pub(super) fn configure_environment(&mut self, value: Environment) {
        if !value.hour.is_finite()
            || !value.seconds_per_hour.is_finite()
            || !value.sun_phase.is_finite()
            || value.cloud_override.is_some_and(|amount| !amount.is_finite())
            || value.road_wetness_override.is_some_and(|amount| !amount.is_finite())
        {
            return;
        }
        if value.settle_clouds || value.road_wetness_override != self.wet_road.override_amount {
            self.settle_weather();
        }
        self.configure_day(value);
        self.wet_road.override_amount = value.road_wetness_override.map(|amount| amount.clamp(0.0, 1.0));
        self.atmosphere.configure(value.cloud_override, value.settle_clouds, self.focus(), self.rain.target());
        self.reflection_last = None;
    }

    pub(super) fn configure_rain(&mut self, always: bool, amount: f32) {
        let before = self.rain.setting();
        self.rain.configure(always, amount);
        if before != self.rain.setting() {
            self.settle_weather();
        }
    }

    /// Weather picked in a panel shows at once: the world may stand still under it, and then nothing would ease in.
    pub(super) fn settle_weather(&mut self) {
        if self.overlay_open {
            self.weather_settling = SETTLE_SECONDS;
        }
    }

    /// How far the rain and the wet of the road move this frame: `dt` of the world, or `real` time while new weather settles.
    pub(super) fn settled_weather_seconds(&mut self, dt: f32, real: f32) -> f32 {
        if self.weather_settling <= 0.0 {
            return dt;
        }
        self.weather_settling -= real;
        self.settle_city_weather();
        self.rain.settle();
        self.wet_road.settle(self.rain.intensity());
        let clouds = self.atmosphere.override_amount();
        self.atmosphere.configure(clouds, true, self.focus(), self.rain.target());
        dt.max(real)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::viewer::{Scene, SunMode};

    #[test]
    #[ignore = "needs installed world and weather attributes selected by NFSMW_GAME_DIR"]
    fn installed_comparison_controls_refresh_all_lighting_inputs_without_a_tick() {
        let dir = game_install::GameDir::open(std::env::var_os("NFSMW_GAME_DIR").expect("set NFSMW_GAME_DIR")).unwrap();
        let mut world = WorldScene::open(
            &dir,
            super::super::Options {
                at: Some([1945.0, 1850.0]),
                height: 2.0,
                heading: 0.0,
                pitch: 0.0,
                fog_distance: 1500.0,
                wait_for_load: false,
                drive: None,
            },
        )
        .unwrap();
        let before_clock = world.clock;
        let mut state = world.environment().unwrap();
        assert!(state.authored_clouds);
        state.sun_mode = SunMode::FixedPhase;
        state.sun_phase = 0.3;
        state.cloud_override = Some(1.0);
        world.set_environment(state);
        let overcast = world.environment().unwrap();
        assert_eq!((overcast.sun_phase, overcast.cloud_intensity, overcast.cloud_target), (0.3, 1.0, 1.0));
        assert_eq!(world.surface_light().unwrap().reflective_specular_scale, 0.0);
        assert!(world.scattering().is_some());
        world.car_shading = crate::settings::CarShading::Glossy;
        let mut renderer = crate::app::test_backend::NullBackend::new(crate::settings::test_caps::native());
        world.update_shadow_casters(&mut renderer);
        let cloudy_rig = renderer.lighting_rig.unwrap();
        assert!(
            cloudy_rig.lights[0]
                .color
                .abs_diff_eq(glam::Vec3::from_array(world.surface_light().unwrap().diffuse), 1e-6)
        );
        let old_sun = overcast.sun_direction;
        state.cloud_override = Some(0.0);
        state.sun_phase = 0.5;
        world.set_environment(state);
        let sunny = world.environment().unwrap();
        assert_eq!((sunny.cloud_intensity, sunny.cloud_target), (0.0, 0.0));
        assert_eq!(world.surface_light().unwrap().reflective_specular_scale, 1.0);
        world.update_shadow_casters(&mut renderer);
        let sunny_rig = renderer.lighting_rig.unwrap();
        assert_ne!(sunny_rig.lights, cloudy_rig.lights);
        assert!(
            sunny_rig.lights[0].color.abs_diff_eq(glam::Vec3::from_array(world.surface_light().unwrap().diffuse), 1e-6)
        );
        use blackbox_gfx::RenderBackend;
        let mut options = renderer.render_experiments();
        options.weather_car_lighting = false;
        renderer.set_render_experiments(options);
        world.update_shadow_casters(&mut renderer);
        assert_eq!(renderer.lighting_rig.unwrap(), crate::scenes::car::lighting::rig(world.sun.to_sun()));
        assert_ne!(sunny.sun_direction, old_sun);
        assert!(!sunny.settle_clouds);
        assert_eq!(world.clock, before_clock, "comparison changes must not advance simulation");
        state.cloud_override = Some(f32::NAN);
        world.set_environment(state);
        assert_eq!(world.environment().unwrap(), sunny, "invalid selections hold the last complete state");

        let snapshot = |s: &WorldScene| (s.surface_light(), s.scattering(), s.fog_colour(), s.car_specular_scale());
        let treated = snapshot(&world);
        let mut graphics = *renderer.graphics();
        for strength in [0.0, 0.34, 1.0] {
            graphics.post.colour_treatment = strength;
            renderer.apply_graphics(&graphics);
            world.prepare_frame(&mut renderer, 16.0 / 9.0);
            let actual = snapshot(&world);
            if strength == 0.0 {
                assert_ne!(actual.0.unwrap().ambient, treated.0.unwrap().ambient);
                assert_ne!(actual.1.unwrap().rayleigh, treated.1.unwrap().rayleigh);
                continue;
            }
            assert_eq!(actual, treated);
        }
    }
}

/// Reproducible comparisons use the same state as the Environment panel.
pub(super) fn command(world: &mut WorldScene, args: &[&str]) -> Result<String, String> {
    use crate::viewer::Scene;
    // `rain on` is the forced rain of the Weather page at full amount, a number that much of it, `rain off` the location's own
    // weather; the rain and the wet it leaves build up as the world runs.
    if let ["rain", amount] = args {
        let (forced, amount) = rain(amount)?;
        world.rain.configure(forced, amount);
        return Ok("Environment: rain set".into());
    }
    match args {
        ["lightning"] => return world.strike_lightning(),
        ["settle"] => {
            world.weather_settling = SETTLE_SECONDS;
            return Ok("Environment: the weather there will be, now".into());
        }
        _ => {}
    }
    let mut state = world.environment().ok_or("environment unavailable")?;
    apply(&mut state, args)?;
    world.set_environment(state);
    Ok(format!(
        "Environment: hour {:.2}, clouds {:.2}",
        world.environment().unwrap().hour,
        world.environment().unwrap().cloud_intensity
    ))
}

/// Whether the rain is forced, and how hard it rains then.
fn rain(amount: &str) -> Result<(bool, f32), String> {
    match amount {
        "on" => Ok((true, 1.0)),
        "off" => Ok((false, 1.0)),
        amount => Ok((true, share("rain", amount)?)),
    }
}

/// A number from 0 to 1.
fn share(name: &str, text: &str) -> Result<f32, String> {
    let amount: Option<f32> = text.parse().ok().filter(|amount| (0.0..=1.0).contains(amount));
    amount.ok_or_else(|| format!("{name} must be 0..1"))
}

fn apply(state: &mut crate::viewer::Environment, args: &[&str]) -> Result<(), String> {
    use crate::viewer::SunMode;
    match args {
        ["clouds", "location"] => {
            state.cloud_override = None;
            state.settle_clouds = true;
        }
        ["clouds", amount] => {
            state.cloud_override = Some(share("clouds", amount)?);
            state.settle_clouds = true;
        }
        ["wet", "rain"] => state.road_wetness_override = None,
        ["wet", amount] => state.road_wetness_override = Some(share("wet", amount)?),
        ["hour", hour] => {
            let hour: f32 = hour.parse().map_err(|_| "hour must be 0..24")?;
            if !hour.is_finite() || !(0.0..=24.0).contains(&hour) {
                return Err("hour must be 0..24".into());
            }
            state.sun_mode = SunMode::CustomClock;
            state.hour = hour;
        }
        _ => {
            return Err(
                "usage: environment clouds <0..1|location> | hour <0..24> | rain <on|off|0..1> | wet <rain|0..1> | lightning | settle"
                    .into(),
            );
        }
    }
    Ok(())
}

#[cfg(test)]
mod command_tests {
    use super::*;
    #[test]
    fn comparison_commands_reject_nonfinite_inputs_and_keep_rain_independent() {
        let mut state = Environment { rain_intensity: 0.7, ..Default::default() };
        let initial = state;
        for args in [["clouds", "NaN"], ["hour", "inf"], ["clouds", "2"], ["hour", "-1"], ["wet", "3"]] {
            assert!(apply(&mut state, &args).is_err());
            assert_eq!(state, initial);
        }
        apply(&mut state, &["clouds", "1"]).unwrap();
        apply(&mut state, &["hour", "18"]).unwrap();
        assert_eq!((state.cloud_override, state.hour, state.rain_intensity), (Some(1.0), 18.0, 0.7));
        apply(&mut state, &["clouds", "location"]).unwrap();
        apply(&mut state, &["wet", "0.4"]).unwrap();
        assert_eq!((state.cloud_override, state.road_wetness_override), (None, Some(0.4)));
        apply(&mut state, &["wet", "rain"]).unwrap();
        assert_eq!(state.road_wetness_override, None);
        assert_eq!((rain("off"), rain("0.5")), (Ok((false, 1.0)), Ok((true, 0.5))));
    }
}
