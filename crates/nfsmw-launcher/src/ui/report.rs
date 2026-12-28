//! The preview is the only source for both the clipboard and the saved file.
use super::{
    frame, theme,
    widgets::{self, Mark, Tone},
};
use crate::{
    app::App,
    job::Job,
    report::{self, Report},
};
use eframe::egui::{Context, Key, RichText, ScrollArea, Ui, vec2};
use std::path::PathBuf;

#[derive(Default)]
pub struct View {
    loading: Option<Job<Report>>,
    ready: Option<Report>,
    failed: bool,
    saving: Option<Job<(Mark, &'static str)>>,
    message: Option<(Mark, &'static str)>,
}

pub fn guide(ui: &mut Ui) {
    frame::name(ui);
    ui.add_space(18.);
    ui.set_max_width(264.);
    widgets::section(ui, "Before you share");
    widgets::text(ui, "Check the report for personal details. Nothing is sent automatically.");
    ui.add_space(8.);
    widgets::quiet(ui, "Open GitHub sends the first two lines to GitHub and copies the full report to your clipboard.");
    widgets::quiet(ui, "Paste it under Diagnostics. Add what happened and the steps to repeat it.");
    ui.add_space(8.);
    widgets::quiet(ui, "GitHub issues are public. Keep game files, saves and raw logs private.");
}

impl App {
    pub fn collect_report(&mut self, ctx: &Context) {
        let Some(view) = &self.report else { return };
        if view.ready.is_none() && !view.failed && view.loading.is_none() && self.reading.is_none() {
            let collect = report::collect(self);
            if let Some(view) = &mut self.report {
                view.loading = Some(Job::start(ctx, move |_| collect()));
            }
        }
        let Some(view) = &mut self.report else { return };
        if let Some(result) = view.loading.as_ref().and_then(Job::poll) {
            view.loading = None;
            view.failed = result.is_none();
            view.ready = result;
        }
        if let Some(result) = view.saving.as_ref().and_then(Job::poll) {
            view.saving = None;
            view.message = result.or(Some((Mark::Bad, "Could not save the report.")));
        }
    }

    pub fn show_report(&mut self, ui: &mut Ui) {
        let shot = self.is_shot();
        let pick = self.shot_pick();
        if let Some(view) = &mut self.report
            && view.show(ui, shot, pick)
        {
            self.report = None;
        }
    }
}

impl View {
    pub fn busy(&self) -> bool {
        (self.ready.is_none() && !self.failed) || self.saving.is_some()
    }

    fn show(&mut self, ui: &mut Ui, shot: bool, pick: Option<PathBuf>) -> bool {
        widgets::title(ui, "Report a bug");
        ui.set_max_width(ui.available_width().min(820.));
        let Some(report) = &self.ready else {
            match self.failed {
                true => widgets::marked(ui, Mark::Bad, "Could not prepare the report. Try again."),
                false => widgets::quiet(ui, "Reading system details…"),
            }
            return widgets::button(ui, Tone::Plain, "Back").clicked();
        };
        widgets::section(ui, "Report preview");
        let height = (ui.available_height() - 136.).max(96.);
        widgets::card(ui, |ui| {
            ScrollArea::vertical().id_salt("report").max_height(height).auto_shrink([false, false]).show(ui, |ui| {
                let pressed = |key| ui.input_mut(|input| input.consume_key(Default::default(), key));
                if pressed(Key::PageDown) {
                    ui.scroll_with_delta(vec2(0., -height * 0.85));
                }
                if pressed(Key::PageUp) {
                    ui.scroll_with_delta(vec2(0., height * 0.85));
                }
                ui.label(RichText::new(&report.text).font(theme::body(16.)).color(theme::TEXT));
            });
        });
        let action = actions(ui);
        match action {
            Some(Action::Copy | Action::GitHub) if !shot => {
                ui.ctx().copy_text(report.text.clone());
                self.message = Some((Mark::Good, "Report copied."));
                if action == Some(Action::GitHub) {
                    crate::actions::open(&report.url());
                    self.message = Some((Mark::Good, "Report copied. Paste it under Diagnostics on GitHub."));
                }
            }
            Some(Action::Save) if self.saving.is_none() => {
                let text = report.text.clone();
                self.saving = Some(Job::start(ui.ctx(), move |_| save(shot, pick, &text)));
            }
            Some(Action::Back) => return true,
            _ => {}
        }
        if let Some((mark, text)) = self.message {
            widgets::marked(ui, mark, text);
        }
        widgets::quiet(ui, "Scroll with the mouse, Page Up and Page Down, or the shoulder buttons.");
        false
    }
}

fn save(shot: bool, pick: Option<PathBuf>, text: &str) -> (Mark, &'static str) {
    let path = match shot {
        true => pick,
        false => rfd::FileDialog::new()
            .set_title("Save bug report")
            .add_filter("Text", &["txt"])
            .set_file_name("nfsmw-report.txt")
            .save_file(),
    };
    let Some(path) = path else { return (Mark::Caution, "Save canceled.") };
    match std::fs::write(path, text) {
        Ok(()) => (Mark::Good, "Report saved."),
        Err(_) => (Mark::Bad, "Could not save the report. Choose a different location."),
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Action {
    Copy,
    Save,
    GitHub,
    Back,
}

fn actions(ui: &mut Ui) -> Option<Action> {
    ui.horizontal_wrapped(|ui| {
        let copy = widgets::button(ui, Tone::Plain, "Copy");
        if ui.ctx().memory(|m| m.focused().is_none()) {
            copy.request_focus();
        }
        let save = widgets::button(ui, Tone::Plain, "Save to file");
        let github = widgets::button(ui, Tone::Main, "Open GitHub");
        let back = widgets::button(ui, Tone::Plain, "Back");
        [(copy, Action::Copy), (save, Action::Save), (github, Action::GitHub), (back, Action::Back)]
            .into_iter()
            .find_map(|(button, action)| button.clicked().then_some(action))
    })
    .inner
}

#[test]
fn the_keyboard_and_controller_can_reach_all_actions_in_order() {
    use eframe::egui::{Event, Modifiers, Pos2, RawInput, Rect};
    let ctx = Context::default();
    theme::install(&ctx);
    let frame = |key: Option<Key>| {
        let mut input =
            RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(688., 592.))), ..Default::default() };
        if let Some(key) = key {
            for pressed in [true, false] {
                input.events.push(Event::Key {
                    key,
                    physical_key: None,
                    pressed,
                    repeat: false,
                    modifiers: Modifiers::NONE,
                });
            }
        }
        let mut result = None;
        ctx.run_ui(input, |ui| result = actions(ui)).textures_delta.clear();
        result
    };
    assert_eq!(frame(None), None);
    assert_eq!(frame(Some(Key::Enter)), Some(Action::Copy));
    for action in [Action::Save, Action::GitHub, Action::Back] {
        assert_eq!(frame(Some(Key::ArrowRight)), None);
        frame(None);
        assert_eq!(frame(Some(Key::Enter)), Some(action));
    }
}
