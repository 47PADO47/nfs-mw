//! `known.toml` of `nfsmw-config` tells the launcher what this game does by itself and what its quality choices stand for. It is written
//! from the game's own code by the first test here: `NFSMW_WRITE_KNOWN=1 cargo test -p nfsmw known_toml`.

use std::collections::BTreeSet;

use nfsmw_config::settings::{known, look, quality};
use toml::{Table, Value};

use super::launcher_tests::{OLD, all, listed, load};
use super::levels::{Group, Level, RayMode};
use super::{CarShading, GraphicsPreset, GraphicsQuality as Quality, Partial, Settings, VisualStyle, write};

const HEAD: &str = "# What the game does by itself, what its older presets stand for, and the values of every quality choice, from Performance\n\
    # to Ultra. A test writes this file from the game's own code, so do not edit it: docs/launcher.md.\n\n";
/// What decides whether a quality choice counts, besides the settings the launcher shows.
const ALSO: [&str; 3] = ["appearance.quality", "appearance.style", "car_shading"];

fn group(name: &str) -> Group {
    let is_named = |group: &Group| format!("{group:?}").eq_ignore_ascii_case(name);
    Group::ALL.into_iter().find(is_named).expect("a group of the game")
}

fn text(table: &Table) -> String {
    toml::to_string(table).unwrap()
}

/// The standard look with every switch the other way and every number a little lower.
fn tuned() -> Table {
    fn tune(value: &mut Value) {
        match value {
            Value::Boolean(on) => *on = !*on,
            Value::Integer(number) if *number > 1 => *number -= 1,
            Value::Float(number) => *number *= 0.9,
            Value::Table(table) => {
                table.iter_mut().filter(|(key, _)| *key != "version").for_each(|(_, value)| tune(value))
            }
            _ => {}
        }
    }
    let mut table = look::table().clone();
    for key in ["appearance", "detail"] {
        tune(&mut table[key]);
    }
    look::mark(&mut table);
    table
}

/// Settings to try a choice on: between them they show every key it sets.
fn starts() -> Vec<Settings> {
    let mut starts: Vec<_> = [OLD.parse().unwrap(), Table::new(), tuned()].iter().map(load).collect();
    for start in &mut starts {
        start.appearance.style = VisualStyle::Enhanced;
        start.car_shading = CarShading::Glossy;
        assert!(start.has_levels());
    }
    assert_ne!(starts[1].appearance.lighting.parallax, starts[2].appearance.lighting.parallax, "the tuned one is read");
    starts
}

/// What the choices set: every key that one of them changes, with its value for each.
fn choices(choices: &[&dyn Fn(&mut Settings)]) -> Table {
    let done = |start: &Settings, choose: &&dyn Fn(&mut Settings)| {
        let mut settings = *start;
        choose(&mut settings);
        listed(&settings)
    };
    let mut keys = BTreeSet::new();
    for start in starts() {
        let before = listed(&start);
        for after in choices.iter().map(|choose| done(&start, choose)) {
            keys.extend(after.into_iter().filter(|(key, value)| before.get(key) != Some(value)).map(|(key, _)| key));
        }
    }
    let results: Vec<_> = choices.iter().map(|choose| done(&starts()[0], choose)).collect();
    keys.into_iter()
        .map(|key| {
            let values = results.iter().map(|result| result[&key].clone()).collect();
            (key, Value::Array(values))
        })
        .collect()
}

fn known_now() -> Table {
    let silent = load(&OLD.parse().unwrap());
    let (mut qualities, mut off) = (Table::new(), Table::new());
    for quality in quality::all() {
        let group = group(quality.name);
        let steps = Quality::ALL.map(|step| move |s: &mut Settings| s.select_level(group, Some(step)));
        let steps: Vec<&dyn Fn(&mut Settings)> = steps.iter().map(|step| step as _).collect();
        qualities.insert(quality.name.into(), choices(&steps).into());
        assert_eq!(quality.off.is_some(), group.has_off(), "{group:?}");
        if group.has_off() {
            let set = choices(&[&|s| s.select_level(group, None)]);
            let first = |(key, values): (String, Value)| (key, values.as_array().unwrap()[0].clone());
            off.insert(quality.name.into(), Value::Table(set.into_iter().map(first).collect()));
        }
    }
    let modes = RayMode::ALL.map(|mode| move |s: &mut Settings| s.select_rays(mode));
    let modes: Vec<&dyn Fn(&mut Settings)> = modes.iter().map(|mode| mode as _).collect();
    let rays = choices(&modes);

    let listed = listed(&silent);
    let keys = qualities.values().chain(off.values()).filter_map(Value::as_table).flat_map(Table::keys);
    let keys = keys.chain(rays.keys()).map(String::as_str).chain(ALSO);
    let mut usual: Table = keys.filter_map(|key| Some((key.to_owned(), listed.get(key)?.clone()))).collect();
    for setting in all() {
        let is_usual = |table: &Table| load(table) == silent;
        let tables = setting.choices.iter().map(|choice| {
            let mut table: Table = OLD.parse().unwrap();
            setting.put(&mut table, choice);
            table
        });
        let found: Vec<_> = tables.filter(is_usual).collect();
        assert_eq!(found.len(), 1, "one choice of {} is what the game does by itself", setting.key);
        usual.insert(setting.key.into(), known::at(&found[0], setting.key).unwrap().clone());
    }
    let older = GraphicsPreset::ALL.into_iter().filter(|preset| *preset != GraphicsPreset::Custom);
    let presets = older.map(|preset| {
        let table: Table = write::merge("", &preset.layer()).unwrap().parse().unwrap();
        (preset.to_string(), Value::Table(table))
    });
    let parts =
        [("usual", usual), ("presets", presets.collect()), ("off", off), ("quality", qualities), ("rays", rays)];
    parts.into_iter().map(|(name, part)| (name.to_owned(), Value::Table(part))).collect()
}

#[test]
fn known_toml_is_what_the_game_does() {
    let now = known_now();
    if std::env::var_os("NFSMW_WRITE_KNOWN").is_some() {
        let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../nfsmw-config/src/settings/known.toml");
        std::fs::write(path, format!("{HEAD}{}", text(&now))).unwrap();
        return;
    }
    let same = known::TEXT.parse::<Table>().unwrap() == now;
    assert!(same, "write it again: NFSMW_WRITE_KNOWN=1 cargo test -p nfsmw known_toml");
}

/// Settings files as players have them.
fn files() -> Vec<Table> {
    let mut simple = look::table().clone();
    simple.insert("car_shading".into(), "simple".into());
    let mut files: Vec<Table> = [
        "",
        OLD,
        "graphics_look = 1\nvsync = false",
        "graphics_look = 2\nmax_fps = \"60\"",
        "graphics_look = 2\ngraphics_preset = \"high\"",
        "master_volume = 40\n[appearance]\nstyle = \"enhanced\"\nquality = \"balanced\"",
        "graphics_preset = \"high\"\n[appearance]\nstyle = \"enhanced\"",
        "graphics_look = 1\ngraphics_preset = \"low\"",
        "graphics_look = 1\n[appearance]\nstyle = \"original-pc\"",
        "renderer = \"bevy\"",
    ]
    .iter()
    .map(|text| text.parse().unwrap())
    .collect();
    files.extend([tuned(), simple]);
    files
}

fn place(quality: Quality) -> usize {
    Quality::ALL.iter().position(|one| *one == quality).unwrap()
}

#[track_caller]
fn assert_shown(table: &Table, settings: &Settings) {
    for quality in quality::all() {
        let level = match settings.level(group(quality.name)) {
            Level::Off => quality::Level::Off,
            Level::At(step) => quality::Level::At(place(step)),
            Level::Changed => quality::Level::Changed,
        };
        assert_eq!(quality.level(table), level, "{} of {}", quality.name, text(table));
    }
    assert_eq!(quality::preset(table), settings.overall_quality().map(place), "{}", text(table));
}

#[track_caller]
fn assert_same(table: &Table, expected: &Settings) {
    let (now, mut expected) = (load(table), *expected);
    // An older preset with one of its settings changed is called custom, as loading does.
    expected.settle_preset();
    let (a, b) = (listed(&now), listed(&expected));
    let differs: Vec<_> = b.iter().filter(|(key, value)| a.get(*key) != Some(value)).collect();
    assert!(now == expected, "{differs:?} in {}", text(table));
}

#[test]
fn a_quality_choice_in_the_launcher_is_the_one_in_the_game() {
    for file in files() {
        let before = load(&file);
        assert_eq!(quality::is_used(&file), before.has_levels(), "{}", text(&file));
        if !before.has_levels() {
            continue;
        }
        assert_shown(&file, &before);
        for quality in quality::all() {
            let off = quality.off.map(|_| None);
            for step in off.into_iter().chain(Quality::ALL.map(Some)) {
                let (mut table, mut expected) = (file.clone(), before);
                quality.put(&mut table, step.map(place));
                expected.select_level(group(quality.name), step);
                assert_same(&table, &expected);
                assert_shown(&table, &expected);
            }
        }
        for (at, step) in Quality::ALL.into_iter().enumerate() {
            let (mut table, mut expected) = (file.clone(), before);
            quality::put_preset(&mut table, at);
            expected.select_overall_quality(step);
            assert_same(&table, &expected);
            assert_eq!(quality::preset(&table), Some(at));
            assert_eq!(quality::PRESETS[at].0, step.to_string());
        }
    }
}

#[test]
fn ray_tracing_in_the_launcher_is_the_one_in_the_game() {
    let mode = |settings: &Settings, asked| {
        settings.ray_mode(asked).map(|mode| RayMode::ALL.iter().position(|one| *one == mode).unwrap())
    };
    for file in files() {
        let before = load(&file);
        for asked in [false, true] {
            assert_eq!(quality::rays(&file, asked), mode(&before, asked), "{}", text(&file));
        }
        for (at, one) in RayMode::ALL.into_iter().enumerate() {
            let (mut table, mut expected) = (file.clone(), before);
            quality::put_rays(&mut table, at);
            expected.select_rays(one);
            assert_same(&table, &expected);
            assert_eq!(quality::rays(&table, false), Some(at));
        }
    }
}

/// The launcher shows what a new profile and one from before the look really have.
#[test]
fn what_the_launcher_shows_is_what_the_game_loads() {
    for file in files() {
        let settings = listed(&load(&file));
        for setting in all() {
            let Some(loaded) = settings.get(setting.key) else { continue };
            let shown = known::now(&file, setting.key).unwrap();
            assert!(known::same(shown, loaded), "{}: {shown} for {loaded} in {}", setting.key, text(&file));
        }
    }
    assert_eq!(quality::preset(&Table::new()), Some(3), "a new profile starts at Ultra");
    assert_ne!(Settings::from(Partial::default()), super::look::standard());
}
