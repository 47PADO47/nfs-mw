//! The colours and faces of the launcher. The colours are those of the game's modern interface (`docs/HUD_DESIGN_SYSTEM.md`): dark ink,
//! light text and one amber. The faces come from the system, as in the game; no font is bundled for them.

use std::path::PathBuf;
use std::sync::Arc;

use eframe::egui::epaint::text::{FontTweak, VariationCoords};
use eframe::egui::{Color32, Context, CornerRadius, FontData, FontDefinitions, FontFamily, FontId, Stroke, Visuals};

pub const SIGNAL: Color32 = Color32::from_rgb(0xFF, 0xB2, 0x1E);
/// The far end of an amber bar.
pub const EMBER: Color32 = Color32::from_rgb(0xF2, 0x7A, 0x1A);
pub const INK: Color32 = Color32::from_rgb(0x08, 0x0A, 0x0E);
pub const TEXT: Color32 = Color32::from_rgb(0xF4, 0xF6, 0xF8);
pub const QUIET: Color32 = Color32::from_rgb(0xB4, 0xBE, 0xC8);
pub const GOOD: Color32 = Color32::from_rgb(0x7D, 0xCE, 0xA0);
pub const CAUTION: Color32 = Color32::from_rgb(0xE8, 0x87, 0x3A);
pub const DANGER: Color32 = Color32::from_rgb(0xF0, 0x44, 0x52);

/// A row, field or card.
pub fn raised() -> Color32 {
    Color32::from_rgba_unmultiplied(0x1C, 0x25, 0x2F, 0xD0)
}

pub fn rule() -> Color32 {
    Color32::from_rgba_unmultiplied(0x7C, 0x89, 0x95, 0x48)
}

/// Condensed and heavy: headings, the menu, buttons.
pub fn display(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("display".into()))
}

/// Text that stands out in a line.
pub fn strong(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("strong".into()))
}

pub fn body(size: f32) -> FontId {
    FontId::new(size, FontFamily::Proportional)
}

/// The first of `files` in the system's font folder that is there.
fn system_font(files: &[&str]) -> Option<Vec<u8>> {
    let windows = std::env::var_os("WINDIR").map(PathBuf::from).unwrap_or_else(|| PathBuf::from(r"C:\Windows"));
    files.iter().find_map(|file| std::fs::read(windows.join("Fonts").join(file)).ok())
}

/// A width and a weight for a font file that has both as axes.
type Cut = [(&'static [u8; 4], f32); 2];

fn install_fonts(ctx: &Context) {
    let mut fonts = FontDefinitions::default();
    // Bahnschrift, in Windows since version 10, is one file with a width and a weight axis.
    let faces: [(&str, FontFamily, Cut, f32, &str); 3] = [
        ("display", FontFamily::Name("display".into()), [(b"wdth", 75.0), (b"wght", 700.0)], 0.13, "arialnb.ttf"),
        ("strong", FontFamily::Name("strong".into()), [(b"wdth", 90.0), (b"wght", 600.0)], 0.09, "segoeuib.ttf"),
        ("body", FontFamily::Proportional, [(b"wdth", 92.0), (b"wght", 380.0)], 0.09, "segoeui.ttf"),
    ];
    for (name, family, axes, down, other) in faces {
        let mut behind = fonts.families.get(&FontFamily::Proportional).cloned().unwrap_or_default();
        behind.retain(|known| known != "body");
        if let Some(bytes) = system_font(&["bahnschrift.ttf", other, "segoeui.ttf"]) {
            // Its letters sit high in their line; `down` puts them in the middle of a bar.
            let coords = VariationCoords::new(axes);
            let tweak = FontTweak { coords, y_offset_factor: down, ..FontTweak::default() };
            fonts.font_data.insert(name.to_owned(), Arc::new(FontData::from_owned(bytes).tweak(tweak)));
            behind.insert(0, name.to_owned());
        }
        fonts.families.insert(family, behind);
    }
    ctx.set_fonts(fonts);
}

/// Dress the window.
pub fn install(ctx: &Context) {
    install_fonts(ctx);
    ctx.set_theme(eframe::egui::Theme::Dark);
    ctx.global_style_mut(|style| {
        let mut visuals = Visuals::dark();
        visuals.override_text_color = Some(TEXT);
        visuals.selection.bg_fill = SIGNAL.gamma_multiply(0.45);
        visuals.selection.stroke = Stroke::new(1.0, SIGNAL);
        visuals.extreme_bg_color = Color32::from_rgb(0x12, 0x18, 0x20);
        visuals.panel_fill = INK;
        visuals.window_fill = INK;
        visuals.slider_trailing_fill = true;
        for widget in [
            &mut visuals.widgets.inactive,
            &mut visuals.widgets.hovered,
            &mut visuals.widgets.active,
            &mut visuals.widgets.open,
            &mut visuals.widgets.noninteractive,
        ] {
            widget.corner_radius = CornerRadius::ZERO;
        }
        visuals.widgets.inactive.bg_fill = Color32::from_rgb(0x2A, 0x35, 0x41);
        visuals.widgets.inactive.bg_stroke = Stroke::new(1.0, rule());
        visuals.widgets.hovered.bg_stroke = Stroke::new(1.0, SIGNAL);
        style.visuals = visuals;
        style.spacing.item_spacing = [10.0, 8.0].into();
        style.spacing.slider_width = 220.0;
        style.interaction.selectable_labels = false;
    });
}
