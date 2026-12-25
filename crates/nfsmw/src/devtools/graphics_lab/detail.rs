//! Main-view detail; other render views keep their own budgets. And the replacement content in use.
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
    kit::pick_named(ui, "World detail", &mut detail.world, &WorldDetail::ALL, d.world, name, help);
    let help = "Sets the rows below: how far away full models and small things are drawn.";
    draw_distance(ui, settings, help);
    let detail = &mut settings.detail;
    kit::needs(ui, !detail.world.coarse(), "Needs a higher World detail.", |ui| {
        let help = "Never swaps scenery for simpler models and never drops small things.";
        kit::toggle(ui, "Always full scenery", &mut detail.highest_world, d.highest_world, help);
    });
    kit::needs(ui, !detail.highest_world || detail.world.coarse(), "Always full scenery is on.", |ui| {
        let name = |range: &DetailRange| range.label().to_owned();
        let all = &DetailRange::ALL;
        kit::pick_named(
            ui,
            "Full models",
            &mut detail.geometry_range,
            all,
            d.geometry_range,
            name,
            "How far they reach.",
        );
        let help = "How far they stay in view.";
        kit::pick_named(ui, "Small things", &mut detail.visibility_range, all, d.visibility_range, name, help);
    });
    kit::heading(ui, "Cars");
    let name = |car: &CarGeometry| car.label().to_owned();
    kit::pick_named(ui, "Car detail", &mut detail.car, &CarGeometry::ALL, d.car, name, "The models of all cars.");
    kit::toggle(ui, "Your car at full detail", &mut detail.highest_player, d.highest_player, "");
    content(ui, settings, &all);
}

/// How far scenery is drawn, as one choice.
pub(super) fn draw_distance(ui: &mut egui::Ui, settings: &mut Settings, help: &str) {
    let usual = super::profiles::defaults(settings).detail.draw_distance();
    let mut distance = settings.detail.draw_distance();
    let name = |distance: &Option<DrawDistance>| match distance {
        Some(DrawDistance::Range(DetailRange::Original)) => "Original".to_owned(),
        Some(DrawDistance::Range(range)) => range.label().to_owned(),
        Some(DrawDistance::Full) => "Full".to_owned(),
        None => "Own mix".to_owned(),
    };
    let all = DrawDistance::ALL.map(Some);
    if kit::pick_named(ui, "Draw distance", &mut distance, &all, usual.map(Some), name, help)
        && let Some(distance) = distance
    {
        settings.detail.set_draw_distance(distance);
    }
}

fn content(ui: &mut egui::Ui, settings: &mut Settings, d: &Settings) {
    kit::heading(ui, "Replacement content");
    let help = "Applies at the next load.";
    kit::toggle(ui, "Custom fonts", &mut settings.custom_fonts.enabled, d.custom_fonts.enabled, help);
    kit::toggle(ui, "HD fonts", &mut settings.hd_content.fonts, d.hd_content.fonts, help);
    kit::toggle(ui, "HD cursor", &mut settings.hd_content.cursor, d.hd_content.cursor, "");
    kit::toggle(ui, "HD movies", &mut settings.hd_content.fmv, d.hd_content.fmv, "");
    texture_packs(ui);
}

/// The replacement texture sources in force: read-only, since they are indexed once at start-up.
fn texture_packs(ui: &mut egui::Ui) {
    use nfsmw_data::texture_packs;
    let Some(packs) = texture_packs::active().filter(|packs| !packs.sources().is_empty()) else {
        kit::stat(ui, "Replacement textures", "none");
        return;
    };
    let used = texture_packs::replaced();
    kit::stat(ui, "Replacement textures", &format!("{used} of {} used", packs.len()));
    kit::group(ui, "Texture sources", |ui| {
        for source in packs.sources() {
            let count = format!("{} of {} used", source.replaced(), source.file_count());
            kit::stat(ui, &source.spec.id.to_string(), &count);
        }
        if packs.held_back() > 0 {
            kit::stat(ui, "Kept by a mod higher up", &packs.held_back().to_string());
        }
        if packs.max_size() > 0 {
            kit::stat(ui, "Largest size", &format!("{} px", packs.max_size()));
        }
    });
}
