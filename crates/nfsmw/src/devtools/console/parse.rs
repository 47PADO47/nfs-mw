//! Turning a typed line into a [`Command`]. Pure text in, plain data out.

use super::dev_parse::{self, DEV_COMMANDS, DevCommand};
use super::net_parse::{self, NET_COMMANDS, NetCommand};
use super::shortcuts::SHORTCUTS;

/// A console command. Scene-specific ones (`car`, `freecam`…) are passed on by name.
#[derive(Debug, Clone, PartialEq)]
pub enum Command {
    /// A `net.*` command of LAN play (`net_parse.rs`).
    Net(NetCommand),
    /// A `vehicle`, `gear` or `devtools` command (`dev_parse.rs`).
    Dev(DevCommand),
    /// The commands; with a word, only those that say it.
    Help(String),
    Clear,
    Quit,
    /// Actual window mode, size, position and focus (as opposed to requested preferences).
    Window,
    Monitors,
    /// The renderer, its capabilities and the graphics settings requested vs in effect.
    Gfx,
    /// Every key, button and stick binding.
    Keys,
    /// The mods the game loaded or refused; one of them; or who changes something.
    Mods(Vec<String>),
    Bindings {
        name: String,
        args: Vec<String>,
    },
    /// Show one setting, or all of them.
    Get(Option<String>),
    Set {
        key: String,
        value: String,
    },
    /// Resize the window to `width` × `height` pixels.
    Resolution {
        width: u32,
        height: u32,
    },
    /// Not built in: offered to the scene.
    Scene {
        name: String,
        args: Vec<String>,
    },
}

/// Names of the built-in commands, for `help` and tab completion.
pub const BUILT_IN: [(&str, &str); 86] = [
    ("trace start [seconds]|stop|mark [label]|status", "performance trace; F9 record/stop, F10 bookmark"),
    ("bind <action> <input>", "replace one device family's action assignments; keys lists action names"),
    ("addbind <action> <input>", "add another physical input to an action"),
    ("unbind <action> [keyboard|mouse|gamepad|all]", "remove action assignments"),
    ("bind-reset [action]", "restore default assignments for one action or all"),
    ("bind-save", "save the live assignments to the config file"),
    ("help [text]", "list the commands, or only those about something"),
    ("clear", "empty the console"),
    ("quit", "close the game"),
    ("get [setting]", "show a setting, or all"),
    ("set <setting> <value>", "change a setting (get lists the keys)"),
    ("fps <number|unlocked>", "frame-rate cap (same as set fps)"),
    ("renderer <blackbox|bevy>", "choose the renderer (applies after restart)"),
    ("resolution <width> <height>|native", "window size or exclusive video mode (also WIDTHxHEIGHT)"),
    ("window_mode <windowed|borderless|exclusive>", "change the window mode (Alt+Enter toggles fullscreen)"),
    ("monitor <current|primary|index>", "select a monitor, indices start at zero"),
    ("window", "show the actual window size, mode, DPI and focus"),
    ("monitors", "list available monitors and their indices"),
    ("gfx", "show the renderer, graphics API, capabilities and requested vs effective graphics settings"),
    ("keys", "list every key, button and stick binding"),
    ("mods", "list the mods: id, version and state, then the ones refused and why"),
    ("mods <id>", "one mod: what it needs, its settings, what it changes, and its files another mod's are used for"),
    ("mods <id> on|off", "switch a mod on or off"),
    ("mods <id> <setting> <value>", "change a setting of a mod: a number, on or off"),
    ("mods who <name>", "which mods change a file, a model or a texture, and which of them the game uses"),
    ("graphics_preset <custom|low|medium|high|ultra>", "set the graphics settings a preset stands for"),
    (
        "car_shading <simple|glossy|original|original-unshadowed>",
        "car shading: original PC families, custom glossy or simple",
    ),
    ("smoke_quality <standard|high>", "change tire smoke presentation quality"),
    ("smoke_color_mode <off|solid|rainbow|speed|slip>", "color the tire smoke (off: white)"),
    (
        "smoke_color <name|#rrggbb>",
        "the color of the tire smoke: red, orange, yellow, green, cyan, blue, purple, pink or hex",
    ),
    ("hud-layout <pc|classic|xbox360>", "change HUD placement and scale"),
    ("auto_exposure <on|off>", "adapt exposure in dark scenes"),
    ("physical_bloom <0..100>", "bloom strength"),
    ("sun_glare <0..100>", "enhanced sun glare strength"),
    ("film_grain <0..100>", "film grain strength"),
    ("lens_bend <0..100>", "bend of the lens"),
    ("colour_fringe <0..100>", "red and blue drifting apart at the edge of the picture"),
    ("colour_look <name>", "the visual treatment of the picture: original, subtle, untouched, natural, modern or film"),
    ("colour_look_strength <0..100>", "strength of the visual treatment"),
    ("brighter_nights <on|off>", "lift the dark parts of a night"),
    ("highlight_roll_off <on|off>", "keep the detail in bright parts with the original and subtle looks"),
    ("layered_car_paint <on|off>", "car paint, metal and glass in physical layers, or the enhanced paint from before"),
    (
        "upscale_quality <auto|native|quality|balanced|performance|ultra_performance>",
        "render size of the temporal upscalers",
    ),
    ("ray_tracing <off|low|medium|high>", "ray-traced lighting (bevy renderer; off to on needs a restart)"),
    ("post_aa <off|fxaa|smaa|taa>", "anti-aliasing of the 3D scene (smaa, taa: bevy renderer)"),
    ("motion_blur <on|off>", "motion blur at high speed"),
    ("motion_blur_style <off|original|modern>", "the original's blur at the edges, or the modern one of what moves"),
    ("motion_blur_modern <0-1>", "strength of the modern motion blur"),
    ("motion_blur_strength <0-2>", "strength of the high-speed motion blur; 1 is the default"),
    ("grading_strength <0-1>", "how far a mod's color grading goes from the frame's own color; 1 is the default"),
    ("visual_treatment <off|low|high>", "installed midday color look (native renderer)"),
    ("reflections <off|low|medium|high>", "local car reflections; off restores the static sky"),
    ("reflection_cube_size <auto|25%-400%|pixels>", "size of the car reflection capture"),
    ("reflection_pow2 <on|off>", "round the car reflection capture to a power-of-two size"),
    ("reflection_mirror_size <auto|25%-400%|pixels>", "size of the mirror reflection picture"),
    ("mirror_tint <off|on|#rrggbb|r g b>", "tint of the mirror reflection: none, the stock tint or a color"),
    ("reflection_distance <unlimited|original>", "how far the reflections reach"),
    ("reflection_lod <capture|view>", "what size the detail of reflected scenery is chosen for"),
    ("reflection_content <original|restored>", "restored adds the traffic to the car reflections"),
    ("vehicle_reflection_brightness <0%-300%>", "brightness of the car's glossy reflections"),
    ("shadows <off|low|medium|high>", "dynamic soft sun shadows (Bevy renderer)"),
    ("fe_shadows <on|off>", "sun shadows in the menu backdrop (Bevy renderer; off matches the original)"),
    ("fe_shadows_cars <on|off>", "the car casts and takes the menu's sun shadows"),
    ("fe_shadows_bias <0.25-4>", "bias multiplier of the menu's sun shadows"),
    ("fe_shadows_divider <1|2|4>", "divides the menu's shadow map edge"),
    ("ao <off|low|medium|high>", "experimental contact occlusion; off releases its resources"),
    ("ao_intensity <0-100>", "contact occlusion strength"),
    ("ao_compare <on|off>", "same-frame comparison: left off, right on"),
    ("ao_depth_mips <on|off>", "depth-prefiltered AO or direct-depth reference"),
    ("ao_method <gtao|ssao|xegtao>", "select GTAO, hemisphere SSAO or XeGTAO spatial AO"),
    ("collision_sparks <on|off>", "change collision sparks"),
    ("spark_style <original-pc|restored-experimental|enhanced>", "select collision particle style"),
    ("speed_trails <on|off>", "change experimental high-speed effect"),
    ("speed_trail_style <streaks|car>", "choose the high-speed effect: view streaks or the car only"),
    ("exhaust_flames <on|off>", "change the tail-pipe flames (shift blow-off, lift-off backfire)"),
    ("cop_health_bars <on|off>", "health bars above the police cars"),
    ("custom_fonts <on|off>", "FEng fonts from the custom fonts folder (off matches the original)"),
    ("hd_fonts <on|off>", "HD font glyphs keep the stock texture's layout"),
    ("hd_cursor <on|off>", "the pointer's hotspot follows an HD cursor texture"),
    ("hd_fmv <on|off>", "film movies keep the stock 1024 x 512 framing"),
    ("volume <0-100>", "master volume (same as set volume)"),
    ("sound [bank [index]]", "list the sounds of a bank (IG_GLOBAL/Siren_MB.abk) or play one"),
    ("engine <car> [percent] | off", "hold a car's engine sound at a share of its RPM range"),
    ("radio [list|next|play <n>|on|off|shuffle|ordered]", "the radio: show what plays, skip, switch it"),
    (
        "speech [list|say <event>|play <event>|bank <n> [take]|stop]",
        "the police dispatch's lines: queue an event, play one now",
    ),
    ("music [pursuit <1-4> [0-100]|intensity <0-100>|clear]", "the pursuit music: show it, force a chase to test it"),
];

/// Further shorthands for `set`: `vsync off` is `set vsync off`.
pub(super) const SET_SHORTHANDS: [&str; 58] = [
    "fps",
    "renderer",
    "vsync",
    "metrics",
    "volume",
    "readout",
    "window_mode",
    "monitor",
    "tire_smoke",
    "skid_marks",
    "collision_sparks",
    "spark_style",
    "speed_trails",
    "speed_trail_style",
    "exhaust_flames",
    "smoke_quality",
    "smoke_color_mode",
    "smoke_color",
    "car_shading",
    "graphics_preset",
    "hud_layout",
    "hud-layout",
    "ui_style",
    "ui-style",
    "speed_units",
    "speed-units",
    "riding_style",
    "riding-style",
    "riding_style_road",
    "riding_style_motard",
    "riding_style_offroad",
    "brake_fingers",
    "clutch_fingers",
    "bike_steering",
    "bike-steering",
    "radio_hud",
    "radio-hud",
    "auto_exposure",
    "physical_bloom",
    "sun_glare",
    "film_grain",
    "lens_bend",
    "colour_fringe",
    "colour_look",
    "colour_look_strength",
    "brighter_nights",
    "highlight_roll_off",
    "layered_car_paint",
    "post_aa",
    "visual_treatment",
    "upscale_quality",
    "ray_tracing",
    "reflections",
    "shadows",
    "ao",
    "ao_intensity",
    "ao_compare",
    "ao_depth_mips",
];

/// Parse one line. `Ok(None)` for an empty line.
pub fn parse(line: &str) -> Result<Option<Command>, String> {
    let mut words = line.split_whitespace();
    let Some(name) = words.next() else { return Ok(None) };
    let args: Vec<&str> = words.collect();
    let name = name.to_ascii_lowercase();
    if matches!(name.as_str(), "bind" | "addbind" | "unbind" | "bind-reset" | "bind-save") {
        return Ok(Some(Command::Bindings { name, args: args.iter().map(|a| (*a).to_owned()).collect() }));
    }
    if let Some(net) = net_parse::parse(&name, &args) {
        return net.map(|command| Some(Command::Net(command)));
    }
    if let Some(dev) = dev_parse::parse(&name, &args) {
        return dev.map(|command| Some(Command::Dev(command)));
    }
    Ok(Some(match name.as_str() {
        "help" | "?" => Command::Help(args.join(" ").to_lowercase()),
        "clear" | "cls" => Command::Clear,
        "quit" | "exit" => Command::Quit,
        "window" => Command::Window,
        "monitors" => Command::Monitors,
        "gfx" => Command::Gfx,
        "keys" | "bindings" | "controls" => Command::Keys,
        "mods" => Command::Mods(args.iter().map(|word| (*word).to_owned()).collect()),
        "get" => match args.as_slice() {
            [] => Command::Get(None),
            [key] => Command::Get(Some((*key).to_owned())),
            _ => return Err("usage: get [setting]".into()),
        },
        "set" => match args.as_slice() {
            // No value: a switch flips, any other setting says what it takes (an empty value).
            [key] => Command::Set { key: key.to_ascii_lowercase(), value: String::new() },
            [key, value] => Command::Set { key: key.to_ascii_lowercase(), value: (*value).to_owned() },
            _ => return Err("usage: set <setting> [value] (get lists the settings)".into()),
        },
        "tire-effects" if matches!(args.as_slice(), ["smoke" | "marks", _]) => {
            let key = match args[0] {
                "smoke" => "tire_smoke",
                _ => "skid_marks",
            };
            Command::Set { key: key.to_owned(), value: args[1].to_owned() }
        }
        shorthand if SET_SHORTHANDS.contains(&shorthand) => {
            if args.len() > 1 {
                return Err(format!("usage: {shorthand} <value>"));
            }
            Command::Set {
                key: shorthand.to_owned(),
                value: args.first().map_or_else(String::new, |v| (*v).to_owned()),
            }
        }
        "resolution" | "res" => {
            let usage = "resolution <width> <height> (or WIDTHxHEIGHT)";
            if args.is_empty() {
                return Ok(Some(Command::Set { key: "resolution".into(), value: String::new() }));
            }
            if args.as_slice() == ["native"] {
                return Ok(Some(Command::Set { key: "resolution".into(), value: "native".into() }));
            }
            let (w, h) = match args.as_slice() {
                [both] => both.split_once(['x', 'X']).ok_or_else(|| format!("usage: {usage}"))?,
                [w, h] => (*w, *h),
                _ => return Err(format!("usage: {usage}")),
            };
            let size = |s: &str| s.parse::<u32>().ok().filter(|n| (160..=16384).contains(n));
            match (size(w), size(h)) {
                (Some(width), Some(height)) => Command::Resolution { width, height },
                _ => return Err("the width and height must be between 160 and 16384".into()),
            }
        }
        _ => Command::Scene { name, args: args.iter().map(|a| (*a).to_owned()).collect() },
    }))
}

/// Every command with its description: the console's own, then the scene's.
pub fn listed<'a>(scene: &'a [(&'a str, &'a str)]) -> impl Iterator<Item = (&'a str, &'a str)> {
    BUILT_IN.iter().chain(&NET_COMMANDS).chain(&DEV_COMMANDS).chain(&SHORTCUTS).chain(scene).copied()
}

fn first_word(usage: &str) -> &str {
    usage.split_whitespace().next().unwrap_or("")
}

/// The usages and descriptions of the command `name`.
pub fn described<'a>(name: &str, scene: &'a [(&'a str, &'a str)]) -> Vec<(&'a str, &'a str)> {
    listed(scene).filter(|(usage, _)| first_word(usage).eq_ignore_ascii_case(name)).collect()
}

/// The built-in and scene command names that start with `prefix`, for Tab.
pub fn complete(prefix: &str, scene_commands: &[(&str, &str)]) -> Vec<String> {
    let mut names: Vec<String> = listed(scene_commands).map(|(usage, _)| first_word(usage).to_owned()).collect();
    names.retain(|n| n.starts_with(&prefix.to_ascii_lowercase()));
    names.sort();
    names.dedup();
    names
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ok(line: &str) -> Command {
        parse(line).unwrap().unwrap()
    }

    #[test]
    fn built_ins() {
        assert_eq!(parse("   ").unwrap(), None);
        assert_eq!(ok("HELP"), Command::Help(String::new()));
        assert_eq!(ok("help Rain"), Command::Help("rain".into()));
        assert_eq!(ok("exit"), Command::Quit);
        assert_eq!(ok("get"), Command::Get(None));
        assert_eq!(ok("get fps"), Command::Get(Some("fps".into())));
        assert_eq!(ok("set Vsync off"), Command::Set { key: "vsync".into(), value: "off".into() });
        assert_eq!(ok("mods"), Command::Mods(Vec::new()));
        assert_eq!(ok("mods who walls"), Command::Mods(vec!["who".into(), "walls".into()]));
    }

    #[test]
    fn shorthands_are_sets() {
        assert_eq!(ok("fps 60"), Command::Set { key: "fps".into(), value: "60".into() });
        assert_eq!(ok("metrics advanced"), Command::Set { key: "metrics".into(), value: "advanced".into() });
        assert_eq!(ok("readout full"), Command::Set { key: "readout".into(), value: "full".into() });
        assert!(parse("fps 1 2").is_err());
    }

    #[test]
    fn set_without_a_value_asks_for_its_usage_or_flips() {
        let bare = |key: &str| Command::Set { key: key.into(), value: String::new() };
        assert_eq!(ok("set fps"), bare("fps"));
        assert_eq!(ok("SET Vsync"), bare("vsync"));
        assert_eq!(ok("fps"), bare("fps"));
        assert_eq!(ok("resolution"), bare("resolution"));
        assert!(parse("set").is_err() && parse("set a b c").is_err());
    }

    #[test]
    fn resolution_forms() {
        let want = Command::Resolution { width: 1920, height: 1080 };
        assert_eq!(ok("resolution 1920 1080"), want);
        assert_eq!(ok("res 1920x1080"), want);
        assert!(parse("resolution 1920").is_err());
        assert!(parse("resolution 10 10").is_err());
        assert!(parse("resolution a b").is_err());
        assert_eq!(ok("resolution native"), Command::Set { key: "resolution".into(), value: "native".into() });
        assert_eq!(
            ok("window_mode borderless"),
            Command::Set { key: "window_mode".into(), value: "borderless".into() }
        );
        assert_eq!(ok("monitor primary"), Command::Set { key: "monitor".into(), value: "primary".into() });
        assert_eq!(ok("window"), Command::Window);
        assert_eq!(ok("monitors"), Command::Monitors);
    }

    #[test]
    fn keys_has_three_names() {
        for name in ["keys", "bindings", "CONTROLS"] {
            assert_eq!(ok(name), Command::Keys);
        }
    }

    #[test]
    fn unknown_commands_go_to_the_scene() {
        assert_eq!(ok("car BMWM3GTR"), Command::Scene { name: "car".into(), args: vec!["BMWM3GTR".into()] });
        assert_eq!(ok("FreeCam"), Command::Scene { name: "freecam".into(), args: vec![] });
    }

    #[test]
    fn completion() {
        let scene = [("car <folder>", "change the car"), ("cars", "list the cars")];
        assert_eq!(
            complete("c", &scene),
            [
                "car",
                "car_shading",
                "cars",
                "clear",
                "collision_sparks",
                "colour_fringe",
                "colour_look",
                "colour_look_strength",
                "cop_health_bars",
                "custom_fonts"
            ]
        );
        assert_eq!(
            complete("re", &scene),
            [
                "reflection_content",
                "reflection_cube_size",
                "reflection_distance",
                "reflection_lod",
                "reflection_mirror_size",
                "reflection_pow2",
                "reflections",
                "renderer",
                "resolution"
            ]
        );
        assert_eq!(complete("hd_", &scene), ["hd_cursor", "hd_fmv", "hd_fonts"]);
        assert_eq!(complete("vo", &scene), ["volume"]);
        assert!(complete("zzz", &scene).is_empty());
        assert_eq!(
            complete("net.s", &scene),
            ["net.say", "net.scan", "net.servers", "net.sim", "net.stats", "net.status"]
        );
    }

    #[test]
    fn net_commands_are_parsed_here_and_their_errors_reported() {
        assert_eq!(ok("NET.Lead"), Command::Net(NetCommand::Lead));
        assert_eq!(ok("net.kick 2"), Command::Net(NetCommand::Kick(2)));
        assert!(parse("net.kick").is_err());
    }
}
