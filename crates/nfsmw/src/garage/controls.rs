//! The flame pages of the F6 panel: the nitrous flame and the backfire. Their shape is shared by every car.

use super::Model;
use super::exhaust::ExhaustSelection;
use crate::devtools::kit::{self, Fmt};
use crate::settings::{FlameKind, Settings, StreetFlame};

pub(super) fn exhaust(ui: &mut egui::Ui, model: &mut Model, settings: &mut Settings) {
    kit::heading(ui, "Nitrous flame");
    if !settings.enhanced_exhaust {
        kit::toggle(ui, "Enhanced exhaust", &mut settings.enhanced_exhaust, None, "This page needs it.");
    }
    kit::needs(ui, settings.enhanced_exhaust, "Turn on Enhanced exhaust first.", |ui| {
        let help = "Burns at the tailpipes while this page is open. Driving forces do not bend it here.";
        kit::toggle(ui, "Preview", &mut model.exhaust_preview, None, help);
    });
    flame(ui, &mut model.draft.exhaust);
    let style = model.draft.exhaust.style();
    if style != settings.exhaust_style {
        settings.exhaust_style = style;
        model.exhaust_style_dirty = true;
    }
}

fn flame(ui: &mut egui::Ui, value: &mut ExhaustSelection) {
    let kinds = [FlameKind::Jet, FlameKind::Fireball];
    let kind = |kind: &FlameKind| match kind {
        FlameKind::Jet => "Jet".to_owned(),
        FlameKind::Fireball => "Street race".to_owned(),
    };
    let help = "A thin, steady jet, or a stream that flares and tears apart. Each keeps its own settings below.";
    kit::pick_named(ui, "Flame type", &mut value.kind, &kinds, FlameKind::Jet, kind, help);
    match value.kind {
        FlameKind::Jet => jet(ui, value),
        FlameKind::Fireball => street(ui, &mut value.street),
    }
}

fn jet(ui: &mut egui::Ui, value: &mut ExhaustSelection) {
    let d = ExhaustSelection { kind: value.kind, street: value.street, ..Default::default() };
    let looks = [
        ("Default", ExhaustSelection::default()),
        ("Compact", ExhaustSelection::compact()),
        ("Aggressive", ExhaustSelection::aggressive()),
    ]
    .map(|(name, look)| (name, ExhaustSelection { kind: d.kind, street: d.street, ..look }));
    let name = |look: &ExhaustSelection| {
        looks.iter().find(|(_, known)| known == look).map_or("Custom", |(name, _)| *name).to_owned()
    };
    let all = looks.clone().map(|(_, look)| look);
    kit::pick_named(ui, "Flame look", value, &all, d.clone(), name, "Sets the rows below.");
    kit::colour(ui, "Colour at the pipe", &mut value.root, d.root, "Kept with the car.");
    kit::colour(ui, "Colour at the tip", &mut value.tail, d.tail, "Kept with the car.");
    for (label, field, default) in [
        ("Length", &mut value.length, d.length),
        ("Width", &mut value.width, d.width),
        ("Brightness", &mut value.brightness, d.brightness),
        ("Density", &mut value.density, d.density),
    ] {
        kit::slider(ui, label, field, 0..=200, default, Fmt::PERCENT, "The same for every car.");
    }
    kit::group(ui, "Motion", |ui| {
        for (label, field, default) in [
            ("Flow speed", &mut value.flow, d.flow),
            ("Turbulence", &mut value.turbulence, d.turbulence),
            ("Upward curl", &mut value.curl, d.curl),
            ("Follows the car", &mut value.response, d.response),
        ] {
            kit::slider(ui, label, field, 0..=200, default, Fmt::PERCENT, "The same for every car.");
        }
    });
}

fn street(ui: &mut egui::Ui, value: &mut StreetFlame) {
    let d = StreetFlame::default();
    let sets = StreetFlame::COLOURS;
    let name = |colours: &[[u8; 3]; 3]| {
        sets.iter().find(|(_, known)| known == colours).map_or("Custom", |(name, _)| *name).to_owned()
    };
    let mut colours = value.colours();
    kit::pick_named(
        ui,
        "Flame colours",
        &mut colours,
        &sets.map(|(_, set)| set),
        d.colours(),
        name,
        "Sets the three colours below.",
    );
    value.set_colours(colours);
    kit::colour(ui, "Colour at the pipe", &mut value.root, d.root, "The stream as it leaves the pipe.");
    kit::colour(ui, "Colour of the fire", &mut value.body, d.body, "The fire it bursts into, and most of its light.");
    kit::colour(ui, "Colour of the tips", &mut value.tips, d.tips, "The last wisps that tear off.");
    let rows = [
        ("Length", &mut value.length, StreetFlame::SIZE, "How far the flame reaches."),
        (
            "Width",
            &mut value.width,
            StreetFlame::SIZE,
            "How wide the fire flares. The stream in the pipe stays as wide as the pipe.",
        ),
        ("Brightness", &mut value.brightness, StreetFlame::BRIGHTNESS, "How bright the flame itself is."),
        (
            "Core heat",
            &mut value.core,
            StreetFlame::AMOUNT,
            "How white the hottest part burns. At 0% only your colours are left.",
        ),
        (
            "Light on the road",
            &mut value.glow,
            StreetFlame::AMOUNT,
            "How much light it throws on the car and the road.",
        ),
        (
            "Sparks",
            &mut value.sparks,
            StreetFlame::AMOUNT,
            "Fly out as it lights and with the hardest bursts. Seen while driving.",
        ),
        (
            "Smoke puffs",
            &mut value.smoke,
            StreetFlame::AMOUNT,
            "As it lights, with bursts and as it goes out. Seen while driving.",
        ),
    ];
    for (label, field, range, help) in rows {
        kit::slider(ui, label, field, range, 100, Fmt::PERCENT, help);
    }
    kit::slider(
        ui,
        "Dynamic",
        &mut value.dynamic,
        StreetFlame::AMOUNT,
        100,
        Fmt::PERCENT,
        "How much the flame varies by itself: it grows while you hold the nitrous, stretches with speed and sputters when the bottle runs out. At 0% it always burns as set here.",
    );
    kit::group(ui, "Motion", |ui| {
        let rows = [
            ("Speed", &mut value.speed, StreetFlame::SPEED, "How fast the gas shoots out and flickers."),
            (
                "Sputter",
                &mut value.sputter,
                StreetFlame::AMOUNT,
                "How unevenly it burns: a steady torch at 0%, wild bursts and gaps at 200%.",
            ),
            (
                "Torn edges",
                &mut value.ragged,
                StreetFlame::AMOUNT,
                "How far the fire tears into tongues: smooth at 0%.",
            ),
            (
                "Ignition blast",
                &mut value.blast,
                StreetFlame::AMOUNT,
                "How much it flares up as it lights. Seen while driving.",
            ),
            (
                "Rise",
                &mut value.rise,
                StreetFlame::AMOUNT,
                "How far the end of the flame climbs. It always leaves straight from the pipe.",
            ),
            (
                "Wind and turns",
                &mut value.wind,
                StreetFlame::AMOUNT,
                "How far the passing air and turns bend it, most of all from side pipes. Seen while driving.",
            ),
        ];
        for (label, field, range, help) in rows {
            kit::slider(ui, label, field, range, 100, Fmt::PERCENT, help);
        }
    });
}
