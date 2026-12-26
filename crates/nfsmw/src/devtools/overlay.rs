//! The overlays over the game: the performance card, the shot line, the car's readout and the short notices. Each stands in a corner,
//! and the ones that share a corner stand under each other. The readout and the notices stand where the HUD on screen has no part: at the
//! top left over the Custom HUD, whose own column there starts under them, and at the left edge between the heat shield's list and
//! the minimap over the Original and Remastered ones.

use egui::{Align, Color32, FontId, Frame, Layout, Margin, RichText, Sense, Shape, Stroke, Ui, pos2, vec2};

use super::kit::Look;
use super::metrics::{HISTORY, Metrics, ShowMetrics};
use super::notices::{Notice, Tone};
use super::prefs::{Corner, Prefs};
use super::shot::Shot;

/// The frame times the graph shows: up to a 30 fps frame.
const GRAPH_MAX_MS: f32 = 33.3;
/// The widest line of the detailed performance card.
const FACTS: f32 = 320.0;
const GRAPH: egui::Vec2 = vec2(HISTORY as f32, 44.0);
const MARGIN: f32 = 10.0;
/// Where the readout and the notices start over the Original and Remastered HUD, in window heights: under the heat shield with its
/// infractions, which end at 0.32, and above the heat level over the minimap, which starts at 0.62.
const BESIDE_HUD: f32 = 0.36;

/// Whether the overlay shows the session's `net` line (MP-82): at the advanced level, or at every level with
/// `net_show_stats` on; never without a session.
pub fn net_line_shown(level: ShowMetrics, show_stats: bool, line: Option<String>) -> Option<String> {
    line.filter(|_| show_stats || level == ShowMetrics::Advanced)
}

/// What there is to draw.
pub(super) struct View<'a> {
    pub level: ShowMetrics,
    pub metrics: &'a Metrics,
    pub prefs: &'a Prefs,
    /// What the picture is taken with; `None` when the line is off.
    pub shot: Option<&'a Shot>,
    /// The session's line when it is to be shown ([`net_line_shown`]).
    pub net: Option<&'a str>,
    /// How far in the left corners start: beside a docked panel.
    pub left: f32,
    /// How far down the top left corner starts: under the pursuit bar, where a docked panel pushes the corner below it.
    pub top: f32,
    /// The car's own line (`Scene::readout`); empty for none.
    pub readout: &'a str,
    /// The short notices.
    pub notices: &'a [Notice],
    /// The HUD on screen has its own parts at the top left and does not move them down: the readout and the notices stand under them.
    pub beside_hud: bool,
}

/// Draw everything that is on. Returns how far down the top left corner's stack reaches, in points; 0 with none there.
pub(super) fn show(ctx: &egui::Context, view: &View) -> f32 {
    let mut reach = 0.0;
    for corner in Corner::ALL {
        if !view.any_in(corner) {
            continue;
        }
        let right = matches!(corner, Corner::TopRight | Corner::BottomRight);
        let x = match right {
            true => -MARGIN,
            false => MARGIN + view.left,
        };
        let y = match corner {
            Corner::TopLeft => MARGIN + view.top,
            Corner::TopRight => MARGIN,
            _ => -MARGIN,
        };
        let align = match right {
            true => Align::Max,
            false => Align::Min,
        };
        let stack = area(corner.name(), corner.anchor(), vec2(x, y)).show(ctx, |ui| {
            ui.with_layout(Layout::top_down(align), |ui| {
                ui.spacing_mut().item_spacing.y = 6.0;
                ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Extend);
                view.stack(ui, corner);
            });
        });
        if corner == Corner::TopLeft {
            reach = stack.response.rect.bottom() * view.taken();
        }
    }
    if view.beside_hud && view.words() {
        let at = vec2(MARGIN + view.left, ctx.content_rect().height() * BESIDE_HUD);
        area("beside_hud", egui::Align2::LEFT_TOP, at).show(ctx, |ui| {
            ui.spacing_mut().item_spacing.y = 6.0;
            ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Extend);
            view.readout(ui);
            view.notices(ui);
        });
    }
    reach
}

/// A place for overlays: they take no input and stand under every panel.
fn area(name: &str, anchor: egui::Align2, offset: egui::Vec2) -> egui::Area {
    egui::Area::new(egui::Id::new(("devtools_overlay", name)))
        .anchor(anchor, offset)
        .order(egui::Order::Background)
        .interactable(false)
        .fade_in(false)
}

/// The shot line alone, for a picture without an interface.
pub(super) fn shot_only(ctx: &egui::Context, prefs: &Prefs, shot: &Shot) {
    let metrics = Metrics::default();
    let view = View {
        level: ShowMetrics::Off,
        metrics: &metrics,
        prefs,
        shot: Some(shot),
        net: None,
        left: 0.0,
        top: 0.0,
        readout: "",
        notices: &[],
        beside_hud: false,
    };
    show(ctx, &view);
}

impl View<'_> {
    fn metrics_up(&self) -> bool {
        self.level != ShowMetrics::Off || self.net.is_some()
    }

    fn any_in(&self, corner: Corner) -> bool {
        (corner == self.prefs.metrics_corner && self.metrics_up())
            || (corner == self.prefs.shot_corner && self.shot.is_some())
            || (corner == Corner::TopLeft && !self.beside_hud && self.words())
    }

    /// Whether the readout or a notice is up.
    fn words(&self) -> bool {
        !self.readout.is_empty() || !self.notices.is_empty()
    }

    /// How much of the top left corner is taken, 0 to 1: a notice that stands there alone gives it back as it fades.
    fn taken(&self) -> f32 {
        let metrics = self.prefs.metrics_corner == Corner::TopLeft && self.metrics_up();
        let shot = self.prefs.shot_corner == Corner::TopLeft && self.shot.is_some();
        match metrics || shot || !self.readout.is_empty() {
            true => 1.0,
            false => self.notices.iter().map(|notice| notice.strength).fold(0.0, f32::max),
        }
    }

    fn stack(&self, ui: &mut Ui, corner: Corner) {
        let metrics = corner == self.prefs.metrics_corner && self.metrics_up();
        let words = corner == Corner::TopLeft && !self.beside_hud;
        let notices = words && !self.notices.is_empty();
        match (metrics, notices) {
            (true, true) => _ = ui.horizontal_top(|ui| (card(ui, |ui| self.performance(ui)), self.notices(ui))),
            (true, false) => card(ui, |ui| self.performance(ui)),
            (false, _) => {}
        }
        if words {
            self.readout(ui);
        }
        // Last, so nothing moves when they go.
        if notices && !metrics {
            ui.horizontal_top(|ui| self.notices(ui));
        }
        if let Some(shot) = self.shot.filter(|_| corner == self.prefs.shot_corner) {
            card(ui, |ui| shot_line(ui, shot));
        }
    }

    fn readout(&self, ui: &mut Ui) {
        if self.readout.is_empty() {
            return;
        }
        card(ui, |ui| {
            for line in self.readout.lines() {
                ui.label(RichText::new(line).monospace().size(16.0));
            }
        });
    }

    fn notices(&self, ui: &mut Ui) {
        for notice in self.notices {
            let ink = match notice.tone {
                Tone::Plain => Look::of(ui.visuals()).text,
                Tone::Warn => Look::WARN,
                Tone::Recording => Look::BAD,
            };
            ui.scope(|ui| {
                ui.set_opacity(notice.strength);
                card(ui, |ui| ui.label(RichText::new(&notice.text).color(ink)));
            });
        }
    }

    fn performance(&self, ui: &mut Ui) {
        ui.spacing_mut().item_spacing.y = 2.0;
        let m = self.metrics;
        let look = Look::of(ui.visuals());
        if self.level != ShowMetrics::Off {
            rate(ui, m, &look);
        }
        if let Some(net) = self.net {
            ui.label(small(net, look.muted));
        }
        if self.level != ShowMetrics::Advanced {
            return;
        }
        ui.set_min_width(GRAPH.x);
        graph(ui, m, &look);
        pair(ui, "1% low", &format!("{:.0} FPS", m.low_1pct_fps()), "worst", &format!("{:.1} ms", m.worst_ms()), &look);
        let frame = m.average_ms().max(0.1);
        let work = &m.work;
        bar(ui, "CPU", Some(work.cpu_ms), frame, work.activity.main_thread_busy_percent, &look);
        bar(ui, "GPU", work.gpu_ms, frame, work.activity.gpu_busy_percent, &look);
        ui.label(small(m.limit, look.accent));
        let wait = work.acquire_ms + work.present_ms + work.sleep_ms;
        let ([ow, oh], [rw, rh]) = (m.output_size, m.render_size);
        pair(ui, "waiting", &format!("{wait:.1} ms"), "picture", &picture([rw, rh], [ow, oh]), &look);
        pair(ui, "meshes", &m.meshes.to_string(), "textures", &m.textures.to_string(), &look);
        // The scene's own lines can be long: they do not make the card wider.
        let lines = std::iter::once(m.adapter.clone()).chain(m.status.lines().filter_map(without_place));
        for line in lines.filter(|line| !line.is_empty()) {
            let wrap = ui.painter().layout(line, FontId::monospace(11.5), look.faint, FACTS);
            ui.label(wrap);
        }
    }
}

/// A line of the scene's status without the place in it, which the shot line says; `None` for one that says nothing else.
fn without_place(line: &str) -> Option<String> {
    if line.starts_with("cam ") {
        return None;
    }
    let Some((before, after)) = line.split_once(", at (") else { return Some(line.to_owned()) };
    let after = after.split_once(')').map_or("", |(_, after)| after);
    Some(format!("{before}{after}"))
}

fn picture([rw, rh]: [u32; 2], [ow, oh]: [u32; 2]) -> String {
    match (rw, rh) == (ow, oh) {
        true => format!("{ow}×{oh}"),
        false => format!("{rw}×{rh} → {ow}×{oh}"),
    }
}

fn small(text: &str, ink: Color32) -> RichText {
    RichText::new(text).font(FontId::monospace(11.5)).color(ink)
}

/// The dark plate every overlay stands on: it reads over a bright sky, and its text can be read from a screenshot.
fn card<R>(ui: &mut Ui, add: impl FnOnce(&mut Ui) -> R) {
    let radius = ui.visuals().widgets.inactive.corner_radius;
    Frame::new()
        .fill(Color32::from_rgba_unmultiplied(10, 12, 15, 205))
        .corner_radius(radius)
        .inner_margin(Margin::symmetric(9, 6))
        .show(ui, |ui| ui.with_layout(Layout::top_down(Align::Min), add));
}

/// Green at a steady 60, amber down to 30, red below.
fn rate_ink(fps: f32) -> Color32 {
    match fps {
        fps if fps >= 57.0 => Look::GOOD,
        fps if fps >= 29.0 => Look::WARN,
        _ => Look::BAD,
    }
}

/// The rate in large figures, the frame time, and the rate on the display when frames are generated.
fn rate(ui: &mut Ui, m: &Metrics, look: &Look) {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 5.0;
        let fps = m.fps();
        ui.label(RichText::new(format!("{fps:.0}")).font(FontId::monospace(23.0)).strong().color(rate_ink(fps)));
        ui.label(small("FPS", look.muted));
        ui.label(RichText::new(format!("{:.1} ms", m.average_ms())).monospace().color(look.text));
        if let Some(shown) = generated(fps, m.presented_fps(), m.generation_configured) {
            ui.label(small(&shown, look.accent));
        }
    });
}

/// What frame generation adds: nothing while it is off or the display shows the rendered rate.
fn generated(base: f32, presented: Option<f32>, configured: bool) -> Option<String> {
    match presented.filter(|shown| *shown > 0.0 && shown.round() != base.round()) {
        Some(shown) => Some(format!("{shown:.0} shown")),
        None => configured.then(|| "frame generation".to_owned()),
    }
}

/// Two small facts on one line, each a label and a value.
fn pair(ui: &mut Ui, a: &str, a_value: &str, b: &str, b_value: &str, look: &Look) {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 5.0;
        ui.label(small(a, look.muted));
        ui.label(small(a_value, look.text));
        ui.add_space(8.0);
        ui.label(small(b, look.muted));
        ui.label(small(b_value, look.text));
    });
}

/// The share of the frame a processor worked, as a bar, with its time and how busy it was.
fn bar(ui: &mut Ui, name: &str, ms: Option<f32>, frame: f32, busy: Option<f32>, look: &Look) {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 6.0;
        ui.label(small(name, look.muted));
        let (rect, _) = ui.allocate_exact_size(vec2(92.0, 7.0), Sense::hover());
        ui.painter().rect_filled(rect, 2.0, look.control);
        let share = (ms.unwrap_or(0.0) / frame).clamp(0.0, 1.0);
        let ink = match share {
            share if share > 0.95 => Look::WARN,
            _ => look.accent,
        };
        let filled = egui::Rect::from_min_size(rect.min, vec2(rect.width() * share, rect.height()));
        ui.painter().rect_filled(filled, 2.0, ink);
        let time = ms.map_or_else(|| "–".to_owned(), |ms| format!("{ms:4.1} ms"));
        let busy = busy.map_or_else(String::new, |busy| format!("  {busy:.0}% busy"));
        ui.label(small(&format!("{time}{busy}"), look.text));
    });
}

/// The frame times, newest at the right, each in the colour of its rate, with a line at 60 fps.
fn graph(ui: &mut Ui, m: &Metrics, look: &Look) {
    let (rect, _) = ui.allocate_exact_size(GRAPH, Sense::hover());
    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, 2.0, look.control);
    let y_of = |ms: f32| rect.bottom() - (ms / GRAPH_MAX_MS).min(1.0) * rect.height();
    let offset = HISTORY.saturating_sub(m.frame_ms.len());
    let bars = m.frame_ms.iter().enumerate().map(|(at, &ms)| {
        let x = rect.left() + (offset + at) as f32 + 0.5;
        let ink = rate_ink(1000.0 / ms.max(0.1)).gamma_multiply(0.75);
        Shape::line_segment([pos2(x, rect.bottom()), pos2(x, y_of(ms))], Stroke::new(1.0, ink))
    });
    painter.extend(bars);
    let y = y_of(1000.0 / 60.0);
    painter.hline(rect.x_range(), y, Stroke::new(1.0, look.muted));
    painter.text(pos2(rect.left() + 3.0, y - 1.0), egui::Align2::LEFT_BOTTOM, "60", FontId::monospace(9.0), look.muted);
}

/// The line that `shot` takes back, in figures large enough to read from a picture.
fn shot_line(ui: &mut Ui, shot: &Shot) {
    let ink = Look::of(ui.visuals()).text;
    let extras = shot.extras();
    if !extras.is_empty() {
        ui.label(RichText::new(extras).monospace().color(ink));
    }
    ui.label(RichText::new(shot.line()).font(FontId::monospace(14.0)).color(ink));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_net_line_shows_at_the_advanced_level_or_when_asked() {
        let line = || Some("net rtt 3 ms".to_owned());
        assert_eq!(net_line_shown(ShowMetrics::Advanced, false, line()), line());
        assert_eq!(net_line_shown(ShowMetrics::Basic, false, line()), None);
        assert_eq!(net_line_shown(ShowMetrics::Off, true, line()), line());
        assert_eq!(net_line_shown(ShowMetrics::Advanced, true, None), None, "no session, no line");
    }

    #[test]
    fn the_shown_rate_is_said_only_when_frames_are_generated() {
        assert_eq!(generated(144.0, None, false), None);
        assert_eq!(generated(144.0, Some(144.2), false), None, "the same after rounding");
        assert_eq!(generated(100.0, Some(200.0), true).unwrap(), "200 shown");
        assert_eq!(generated(60.0, None, true).unwrap(), "frame generation", "still being measured");
    }

    #[test]
    fn the_performance_card_leaves_the_place_to_the_shot_line() {
        let line = "zone C6, 12 props (0 knocked over), at (1, -2, 3), 4 contacts";
        assert_eq!(without_place(line).unwrap(), "zone C6, 12 props (0 knocked over), 4 contacts");
        assert_eq!(without_place("cam 1 2 3"), None);
        assert_eq!(without_place("menu").unwrap(), "menu");
    }

    #[test]
    fn a_corner_with_nothing_in_it_is_left_alone() {
        let (metrics, prefs) = (Metrics::default(), Prefs::default());
        let mut view = View {
            level: ShowMetrics::Basic,
            metrics: &metrics,
            prefs: &prefs,
            shot: None,
            net: None,
            left: 0.0,
            top: 0.0,
            readout: "",
            notices: &[],
            beside_hud: false,
        };
        let up = |view: &View| Corner::ALL.map(|corner| view.any_in(corner));
        assert_eq!(up(&view), [true, false, false, false]);
        view.level = ShowMetrics::Off;
        assert_eq!(up(&view), [false; 4]);
        let fading = [Notice { text: "on".into(), tone: Tone::Warn, strength: 0.5 }];
        view.notices = &fading;
        assert_eq!(up(&view), [true, false, false, false], "the Custom HUD moves its column down");
        assert_eq!(view.taken(), 0.5, "the corner comes back as the notice fades");
        view.readout = "BMWM3GTR";
        assert_eq!(up(&view), [true, false, false, false]);
        assert_eq!(view.taken(), 1.0);
        view.beside_hud = true;
        assert_eq!(up(&view), [false; 4], "the Original HUD has its heat shield there");
        assert!(view.words());
    }
}
