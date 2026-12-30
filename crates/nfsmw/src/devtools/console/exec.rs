//! Running parsed commands, and applying the settings they changed.

use bevy_app::AppExit;
use bevy_ecs::prelude::*;
use bevy_time::Time;
use bevy_window::{PrimaryWindow, Window};

use super::dev_parse::DevCommand;
use super::parse::{self, Command};
use super::{Console, dev_cmd, gfx_cmd, net_cmd, settings_cmd};
use crate::app::Host;
use crate::app::pacing::FrameLimiter;
use crate::app::window::WindowModes;
use crate::audio::Audio;
use crate::devtools::logbuf;
use crate::input::Bindings;
use crate::settings::{RendererKind, Settings, WorldTuning, availability};

/// Run the lines typed since last frame and print what they say.
#[allow(clippy::too_many_arguments)]
pub fn execute(
    mut console: ResMut<Console>,
    time: Res<Time>,
    mut settings: ResMut<Settings>,
    mut host: NonSendMut<Host>,
    mut audio: Option<NonSendMut<Audio>>,
    mut window: Single<&mut Window, With<PrimaryWindow>>,
    (modes, mut bindings): (Res<WindowModes>, ResMut<Bindings>),
    mut exit: MessageWriter<AppExit>,
    mods: Option<NonSend<crate::modding::Mods>>,
    mut lab: Option<ResMut<crate::devtools::GraphicsLab>>,
    mut lan: Option<NonSendMut<crate::frontend::lan::LanBackend>>,
    mut dev: ResMut<crate::devtools::panels::DevPanels>,
) {
    let _trace = blackbox_trace::scope("Console: execute commands");
    let host = &mut *host;
    console.scene_commands = host.scene.commands();
    // Scene commands need the renderer; keep the lines for when it exists.
    if host.renderer.is_none() {
        return;
    }
    if console.open && console.cars.is_empty() {
        let dir = host.scene.vehicle().and_then(|scene| scene.install_dir());
        console.cars = dir.map(nfsmw_data::car::list).unwrap_or_default();
    }
    // The lines after `screenshot` wait until it is taken.
    if host.picture.is_some() {
        return;
    }
    if let Some(until) = console.wait_until {
        if time.elapsed_secs() < until {
            return;
        }
        console.wait_until = None;
    }
    let mut lines = std::mem::take(&mut console.pending).into_iter();
    while let Some((line, scripted)) = lines.next() {
        // `wait ready` holds itself and the lines after it until the scene has what its first view needs (the world
        // streamed in, the driven car on the road): the moment a screenshot waits for.
        if line.trim() == "wait ready" {
            if host.scene.ready() {
                continue;
            }
            console.pending = std::iter::once((line, scripted)).chain(lines).collect();
            return;
        }
        // `wait <seconds>` holds the lines after it until that many seconds have passed since start.
        if let Some(seconds) = line.trim().strip_prefix("wait ")
            && let Ok(seconds) = seconds.trim().parse::<f32>()
        {
            console.wait_until = Some(time.elapsed_secs() + seconds.max(0.0));
            console.pending = lines.collect();
            return;
        }
        logbuf::input(&format!("> {line}"));
        let result = match parse::parse(&line) {
            Ok(None) => continue,
            Ok(Some(Command::Keys)) => Ok(bindings.describe()),
            Ok(Some(Command::Mods(words))) => crate::modding::answer(mods.as_deref(), &words),
            Ok(Some(Command::Help(about))) => {
                Ok(help(host.scene.commands(), &crate::modding::help_entries(mods.as_deref()), &about))
            }
            #[cfg(feature = "flicker")]
            Ok(Some(Command::Scene { name, args })) if name == "flicker" => {
                let [label, count] = args.as_slice() else {
                    logbuf::error("usage: flicker <label> <frames>");
                    continue;
                };
                blackbox_render::Renderer::record_frames(label, count.parse().unwrap_or_default())
                    .map(|()| format!("recording {count} frames in {label}"))
            }
            Ok(Some(Command::Scene { name, args })) if name == "trace" => lab
                .as_deref_mut()
                .ok_or_else(|| "Trace recorder is unavailable".to_owned())
                .and_then(|lab| lab.recorder.command(&args)),
            // A mod command is consulted after the built-ins and before the scene's own commands.
            Ok(Some(Command::Scene { name, args })) if crate::modding::has_command(mods.as_deref(), &name) => {
                let args: Vec<&str> = args.iter().map(String::as_str).collect();
                crate::modding::run_command(mods.as_deref(), &name, &args)
            }
            Ok(Some(Command::Bindings { name, args })) => {
                crate::input::commands::run(&mut bindings, &settings, &name, &args)
            }
            Ok(Some(Command::Dev(DevCommand::Surfaces { walls, decals }))) => {
                let lighting = &mut settings.appearance.lighting;
                (lighting.surface_variation, lighting.surface_decals) = (walls, decals);
                Ok(format!("varied surfaces {walls}, decals {decals}"))
            }
            Ok(Some(Command::Dev(DevCommand::Rays(parts)))) => {
                settings.appearance.lighting.ray_parts = parts;
                Ok(format!("{parts:?}"))
            }
            Ok(Some(Command::Dev(DevCommand::Night { signs, lamps, glow, road, walks }))) => {
                let lighting = &mut settings.appearance.lighting;
                (lighting.local_city_lights, lighting.local_street_variety) = (signs, lamps);
                (lighting.wet_road_detail, lighting.wet_sidewalk_detail) = (road, walks);
                lighting.city_sky_glow = f32::from(u8::from(glow));
                Ok(format!(
                    "sign and window lights {signs}, varied street lights {lamps}, city sky glow {glow}, wet roads {road}, wet sidewalks {walks}"
                ))
            }
            Ok(Some(Command::Dev(command))) => {
                let mut then = Vec::new();
                let result = dev_cmd::run(command, host, &mut dev, &mut then);
                let then = then.into_iter().map(|line| (line, scripted));
                lines = then.chain(lines).collect::<Vec<_>>().into_iter();
                result
            }
            Ok(Some(Command::Net(command))) => {
                let net = lan.as_deref_mut().and_then(crate::frontend::lan::LanBackend::get);
                net_cmd::run(command, net, &settings)
            }
            Ok(Some(command)) => {
                run(command, &mut settings, host, audio.as_deref_mut(), &mut window, &modes, &mut exit)
            }
            Err(e) => Err(e),
        };
        if scripted {
            print_reply(&line, &result);
        }
        match result {
            Ok(text) if text.is_empty() => {}
            Ok(text) => logbuf::output(&text),
            Err(e) => logbuf::error(&e),
        }
        if host.picture.is_some() {
            console.pending = lines.collect();
            return;
        }
    }
}

fn run(
    command: Command,
    settings: &mut Settings,
    host: &mut Host,
    audio: Option<&mut Audio>,
    window: &mut Window,
    modes: &WindowModes,
    exit: &mut MessageWriter<AppExit>,
) -> Result<String, String> {
    match command {
        Command::Help(_) => Err("help is answered by the console before commands run".into()),
        Command::Clear => {
            logbuf::clear();
            Ok(String::new())
        }
        Command::Quit => {
            exit.write(AppExit::Success);
            Ok("bye".into())
        }
        Command::Get(None) => Ok(settings_cmd::get_all(settings)),
        Command::Get(Some(key)) => settings_cmd::get(settings, &key),
        Command::Window => Ok(WindowModes::status(window)),
        Command::Monitors => Ok(modes.monitors.clone()),
        Command::Gfx => gfx(settings, host),
        Command::Keys => Err("keys is answered by the console before commands run".into()),
        Command::Mods(_) => Err("mods is answered by the console before commands run".into()),
        Command::Bindings { .. } => Err("bindings are answered by the console before commands run".into()),
        Command::Net(_) => Err("net commands are answered by the console before commands run".into()),
        Command::Dev(_) => {
            Err("vehicle, gear and devtools commands are answered by the console before commands run".into())
        }
        Command::Set { key, value } => set_live(settings, host, &key, &value),
        Command::Resolution { width, height } => {
            if host.screenshot.is_some() {
                return Err("screenshot runs keep a hidden window at their fixed resolution".into());
            }
            settings_cmd::set(settings, "resolution", &format!("{width}x{height}"))
        }
        Command::Scene { name, args } if crate::audio::commands::handles(&name) => {
            let args: Vec<&str> = args.iter().map(String::as_str).collect();
            crate::audio::commands::run(audio, &name, &args)
        }
        Command::Scene { name, args } => {
            let renderer = host.renderer.as_mut().ok_or("the renderer is not ready")?;
            let args: Vec<&str> = args.iter().map(String::as_str).collect();
            host.scene
                .command(renderer.as_mut(), &name, &args)
                .unwrap_or_else(|| Err(format!("unknown command {name:?} (type help)")))
        }
    }
}

/// Apply console settings immediately, so later commands in the same frame see their scene effects.
pub(super) fn set_live(settings: &mut Settings, host: &mut Host, key: &str, value: &str) -> Result<String, String> {
    if host.screenshot.is_some() && matches!(key, "window_mode" | "monitor" | "resolution") {
        return Err("screenshot runs keep a hidden window at their fixed resolution".into());
    }
    let before = *settings;
    let mut text = settings_cmd::set(settings, key, value)?;
    if let Some(renderer) = host.renderer.as_ref() {
        let caps = renderer.capabilities();
        if let Err(e) = availability::check(key, settings, caps) {
            *settings = before;
            return Err(e);
        }
        if availability::needs_restart(caps, &before.graphics(), &settings.graphics()) {
            text.push_str(" (applies after restart)");
        }
    }
    if key == "renderer" && settings.renderer == RendererKind::Bevy && !crate::app::BEVY_COMPILED {
        text.push_str("; this build has no bevy renderer, so blackbox will be used");
    }
    if matches!(key, "tire_smoke" | "skid_marks") {
        host.set_tire_effects(settings.tire_smoke, settings.skid_marks);
    }
    if matches!(key, "car_shading" | "enhanced_lamps") {
        host.set_car_shading(settings.effective_car_shading());
    }
    if key == "graphics_preset" {
        host.set_tire_effects(settings.tire_smoke, settings.skid_marks);
        host.set_smoke_quality(settings.smoke_quality);
        host.set_vehicle_effects(settings.collision_sparks, settings.speed_trails);
        host.set_car_shading(settings.effective_car_shading());
    }
    if key == "smoke_quality" {
        host.set_smoke_quality(settings.smoke_quality);
    }
    if matches!(key, "collision_sparks" | "speed_trails") {
        host.set_vehicle_effects(settings.collision_sparks, settings.speed_trails);
    }
    if key == "spark_style" {
        host.set_spark_style(settings.spark_style);
    }
    if key == "speed_trail_style" {
        host.set_speed_trail_style(settings.speed_trail_style);
    }
    if key == "exhaust_flames" {
        host.set_exhaust_flames(settings.exhaust_flames);
    }
    Ok(text)
}

/// The `gfx` report: the renderer, what it can do and the graphics settings as requested and in effect.
pub(super) fn gfx(settings: &Settings, host: &mut Host) -> Result<String, String> {
    host.apply_graphics(settings);
    let renderer = host.renderer.as_ref().ok_or("the renderer is not ready")?;
    let resolved = host.graphics.resolved().ok_or("the graphics settings are not applied yet")?;
    Ok(gfx_cmd::report(settings, renderer.info(), renderer.capabilities(), resolved, crate::app::BEVY_COMPILED))
}

/// The widest usage that still has its description beside it; a longer one has it on the next line.
const USAGE_WIDTH: usize = 46;

/// The lines of `help`: the built-in commands, then the scene's and the mods' (usage, description) pairs, all of them or those
/// that say `about`.
fn help(scene: &[(&str, &str)], mods: &[(String, String)], about: &str) -> String {
    let mods = mods.iter().map(|(usage, what)| (usage.as_str(), what.as_str()));
    let says = |text: &str| text.to_lowercase().contains(about);
    let lines: Vec<String> = parse::listed(scene)
        .chain(mods)
        .filter(|(usage, what)| says(usage) || says(what))
        .map(|(usage, what)| match usage.len() > USAGE_WIDTH {
            true => format!("  {usage}\n  {:USAGE_WIDTH$}  {what}", ""),
            false => format!("  {usage:<USAGE_WIDTH$}  {what}"),
        })
        .collect();
    match lines.is_empty() {
        true => format!("no command says {about:?}"),
        false => lines.join("\n"),
    }
}

impl Console {
    /// Queue lines for the next frames, as `--exec` does. The mods' `bb.commands.run` uses this.
    pub(crate) fn queue_lines(&mut self, lines: Vec<String>) {
        self.pending.extend(lines.into_iter().map(|line| (line, true)));
    }
}

/// A script's line and the console's reply go to stdout too, as the screenshot's `wrote` line does: a headless run
/// (`--exec` with a screenshot) has no console to read them in, and release builds drop info-level log lines.
fn print_reply(line: &str, result: &Result<String, String>) {
    match result {
        Ok(text) if text.is_empty() => println!("console> {line}"),
        Ok(text) => println!("console> {line}: {text}"),
        Err(e) => println!("console> {line}: error: {e}"),
    }
}

/// Push changed settings into the parts that hold them: the frame limiter and the swapchain.
pub fn sync_settings(settings: Res<Settings>, mut host: NonSendMut<Host>, mut applied: Local<Option<Settings>>) {
    let _trace = blackbox_trace::scope("Settings: synchronize scene");
    if applied.as_ref().is_none_or(|before| {
        before.always_rain != settings.always_rain
            || before.rain_amount != settings.rain_amount
            || before.enhanced_weather.mode != settings.enhanced_weather.mode
    }) {
        host.set_rain(settings.always_rain, settings.rain_amount.amplitude());
    }
    host.set_world_tuning(WorldTuning::from(&*settings));
    settings.speed_units.make_current();
    crate::garage::rider_gear::set_enabled(settings.rider_gear);
    crate::scenes::world::bike_assist::set_easy_wheelie(settings.easy_wheelie);
    crate::scenes::world::bike_assist::set_air_control(settings.air_control);
    crate::scenes::world::bike_assist::set_live_dash(settings.live_dash);
    crate::scenes::world::drive::rider::set_choices(&settings);
    if applied.as_ref().is_none_or(|before| before.spark_style != settings.spark_style) {
        host.set_spark_style(settings.spark_style);
    }
    if applied.as_ref().is_none_or(|before| before.speed_trail_style != settings.speed_trail_style) {
        host.set_speed_trail_style(settings.speed_trail_style);
    }
    if applied.as_ref().is_none_or(|before| before.exhaust_flames != settings.exhaust_flames) {
        host.set_exhaust_flames(settings.exhaust_flames);
    }
    if applied.as_ref().is_none_or(|before| {
        before.collision_sparks != settings.collision_sparks || before.speed_trails != settings.speed_trails
    }) {
        host.set_vehicle_effects(settings.collision_sparks, settings.speed_trails);
    }
    if applied.as_ref().is_none_or(|before| before.effective_car_shading() != settings.effective_car_shading()) {
        host.set_car_shading(settings.effective_car_shading());
    }
    if applied.as_ref().is_none_or(|before| before.smoke_quality != settings.smoke_quality) {
        host.set_smoke_quality(settings.smoke_quality);
    }
    if applied
        .as_ref()
        .is_none_or(|before| before.tire_smoke != settings.tire_smoke || before.skid_marks != settings.skid_marks)
    {
        host.set_tire_effects(settings.tire_smoke, settings.skid_marks);
    }
    let Some(before) = applied.replace(*settings) else { return };
    if before == *settings {
        return;
    }
    if before.max_fps != settings.max_fps {
        host.limiter = FrameLimiter::new();
    }
    if before.vsync != settings.vsync
        && let Some(renderer) = host.renderer.as_mut()
    {
        renderer.set_vsync(settings.vsync);
    }
    host.apply_graphics(&settings);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn help_lists_built_in_and_scene_commands_aligned() {
        let mods = [("bump".to_owned(), "bump the day (mod example.bump)".to_owned())];
        let text = help(&[("car <folder>", "change the car")], &mods, "");
        assert!(text.contains("quit"));
        assert!(text.contains("car <folder>"));
        assert!(text.contains("bump the day (mod example.bump)"));
        let scene = [("car <folder>", "change the car")];
        let columns: Vec<usize> = parse::BUILT_IN
            .iter()
            .chain(&scene)
            .map(|(_, what)| text.lines().find(|l| l.ends_with(what)).and_then(|l| l.rfind(what)).unwrap())
            .collect();
        assert!(columns.windows(2).all(|w| w[0] == w[1]), "descriptions line up: {columns:?}");
    }

    #[test]
    fn help_about_a_word_lists_only_what_says_it() {
        let text = help(&[("car <folder>", "change the vehicle on show")], &[], "folder");
        assert!(text.contains("car <folder>") && !text.contains("quit"));
        assert!(help(&[], &[], "no such thing").starts_with("no command"));
    }
}
