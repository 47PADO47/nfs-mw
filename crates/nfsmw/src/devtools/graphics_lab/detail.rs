//! Main-view detail; other render views keep their own budgets.
use super::kit;
use crate::settings::{
    CarGeometry, Settings, WorldDetail,
    detail::{DetailRange, DrawDistance},
};

pub(super) fn show(ui: &mut egui::Ui, settings: &mut Settings) {
    let all = super::profiles::defaults(settings);
    let d = all.detail;
    let detail = &mut settings.detail;
    kit::heading(ui, "World");
    let name = |world: &WorldDetail| world.label().to_owned();
    let help = "Which models and textures the world uses. Textures change at the next load.";
    kit::pick_named(ui, "World level of detail", &mut detail.world, &WorldDetail::ALL, d.world, name, help);
    let help = "Sets the rows below: how far away full models and small things are drawn.";
    draw_distance(ui, settings, help);
    let detail = &mut settings.detail;
    kit::needs(ui, !detail.world.coarse(), "Needs a higher World level of detail.", |ui| {
        let help = "Never swaps scenery for simpler models and never drops small things.";
        kit::toggle(ui, "Highest world LOD", &mut detail.highest_world, d.highest_world, help);
    });
    kit::needs(ui, !detail.highest_world || detail.world.coarse(), "Highest world LOD is on.", |ui| {
        let name = |range: &DetailRange| range.label().to_owned();
        let all = &DetailRange::ALL;
        kit::pick_named(
            ui,
            "Full model distance",
            &mut detail.geometry_range,
            all,
            d.geometry_range,
            name,
            "How far they reach.",
        );
        let help = "How far they stay in view.";
        kit::pick_named(ui, "Small object distance", &mut detail.visibility_range, all, d.visibility_range, name, help);
    });
    kit::heading(ui, "Cars");
    let name = |car: &CarGeometry| car.label().to_owned();
    kit::pick_named(
        ui,
        "Car geometry detail",
        &mut detail.car,
        &CarGeometry::ALL,
        d.car,
        name,
        "The models of all cars.",
    );
    kit::toggle(ui, "Highest player car LOD", &mut detail.highest_player, d.highest_player, "");
}

/// How far scenery is drawn, as one choice.
pub(super) fn draw_distance(ui: &mut egui::Ui, settings: &mut Settings, help: &str) {
    let usual = super::profiles::defaults(settings).detail.draw_distance();
    let mut distance = settings.detail.draw_distance();
    let name = |distance: &Option<DrawDistance>| match distance {
        Some(DrawDistance::Range(DetailRange::Original)) => "Original".to_owned(),
        Some(DrawDistance::Range(range)) => range.label().to_owned(),
        Some(DrawDistance::Full) => "Full".to_owned(),
        None => "Custom".to_owned(),
    };
    let all = DrawDistance::ALL.map(Some);
    if kit::pick_named(ui, "Draw distance", &mut distance, &all, usual.map(Some), name, help)
        && let Some(distance) = distance
    {
        settings.detail.set_draw_distance(distance);
    }
}
