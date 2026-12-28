//! The console panel: the log, the command line and what can be typed next, drawn from [`Console`] and the log buffer.

use egui::{Color32, Event, Key, Modifiers, RichText, ScrollArea, TextEdit};

use super::Console;
use super::parse;
use super::suggest::{self, Words};
use crate::devtools::kit::{Dock, Look, Shell};
use crate::devtools::logbuf::{self, Kind};
use crate::devtools::panels::Panel;

/// So many suggestions are named under the command line.
const NAMED: usize = 12;

fn colour(kind: Kind, look: &Look) -> Color32 {
    match kind {
        Kind::Log(log::Level::Error) | Kind::Error => Look::BAD,
        Kind::Log(log::Level::Warn) => Look::WARN,
        Kind::Log(log::Level::Info) => look.text.gamma_multiply(0.8),
        Kind::Log(_) => look.faint,
        Kind::Output => Look::GOOD,
        Kind::Input => look.text,
    }
}

pub fn show(ctx: &egui::Context, console: &mut Console) {
    if !console.open {
        return;
    }
    let shell = Shell { panel: Panel::Console, sections: &[], status: String::new(), message: None, dock: Dock::Top };
    shell.show(ctx, &mut 0, |_| {}, |ui, _| rows(ui, console));
}

fn rows(ui: &mut egui::Ui, console: &mut Console) {
    let look = Look::of(ui.visuals());
    let below = ui.text_style_height(&egui::TextStyle::Monospace) * 3.0 + 22.0;
    ScrollArea::vertical()
        .stick_to_bottom(true)
        .auto_shrink([false, false])
        .max_height((ui.available_height() - below).max(40.0))
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 1.0;
            for line in logbuf::lines() {
                ui.label(RichText::new(line.text).monospace().color(colour(line.kind, &look)));
            }
        });
    command_line(ui, console);
    suggestions(ui, console, &look);
}

/// What the command being typed takes, and the words that fit.
fn suggestions(ui: &mut egui::Ui, console: &Console, look: &Look) {
    if console.input.trim().is_empty() {
        return;
    }
    let found = candidates(console);
    let mut words = found.iter().take(NAMED).cloned().collect::<Vec<_>>().join("  ");
    if found.len() > NAMED {
        words.push_str(&format!("  +{}", found.len() - NAMED));
    }
    let name = console.input.split_whitespace().next().unwrap_or_default();
    let usages = parse::described(name, console.scene_commands);
    let (usage, what) = match usages.as_slice() {
        [] => return drop(ui.label(RichText::new(words).monospace().color(look.muted))),
        [(usage, what), ..] => (*usage, *what),
    };
    ui.horizontal(|ui| {
        ui.label(RichText::new(usage).monospace().color(look.accent));
        ui.add(egui::Label::new(RichText::new(what).small().color(look.muted)).truncate());
    });
    if !words.is_empty() {
        ui.add(egui::Label::new(RichText::new(words).monospace().color(look.muted)).truncate());
    }
}

fn command_line(ui: &mut egui::Ui, console: &mut Console) {
    // Tab completes instead of moving focus; Up and Down walk the history.
    let tab = ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Tab));
    let up = ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::ArrowUp));
    let down = ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::ArrowDown));
    let changed = match (tab, up, down) {
        (true, ..) => tab_complete(console),
        (_, true, _) => history_step(console, true),
        (_, _, true) => history_step(console, false),
        _ => false,
    };
    let id = egui::Id::new("devtools_console_line");
    if changed {
        end_of_line(ui, id, console.input.chars().count());
    }
    let edit = TextEdit::singleline(&mut console.input).id(id).font(egui::TextStyle::Monospace);
    let response = ui.add(edit.desired_width(f32::INFINITY).hint_text("Type a command, or part of one"));
    let entered = response.lost_focus()
        && ui.input(|i| i.events.iter().any(|e| matches!(e, Event::Key { key: Key::Enter, pressed: true, .. })));
    if entered {
        let line = std::mem::take(&mut console.input).trim().to_owned();
        if !line.is_empty() {
            if console.history.last() != Some(&line) {
                console.history.push(line.clone());
            }
            console.pending.push((line, false));
        }
        console.history_at = None;
    }
    // The console always owns the keyboard while it is open.
    response.request_focus();
}

/// Put the cursor behind a line that was filled in.
fn end_of_line(ui: &egui::Ui, id: egui::Id, length: usize) {
    let mut state = egui::text_edit::TextEditState::load(ui.ctx(), id).unwrap_or_default();
    let end = egui::text::CCursor::new(length);
    state.cursor.set_char_range(Some(egui::text::CCursorRange::one(end)));
    state.store(ui.ctx(), id);
}

/// Whether the line changed.
fn history_step(console: &mut Console, older: bool) -> bool {
    if console.history.is_empty() {
        return false;
    }
    let last = console.history.len() - 1;
    let at = match (console.history_at, older) {
        (None, true) => last,
        (None, false) => return false,
        (Some(i), true) => i.saturating_sub(1),
        (Some(i), false) if i < last => i + 1,
        (Some(_), false) => {
            console.history_at = None;
            console.input.clear();
            return true;
        }
    };
    console.history_at = Some(at);
    console.input.clone_from(&console.history[at]);
    true
}

/// The words that fit where the line is being typed: command names, then what the command takes.
fn candidates(console: &Console) -> Vec<String> {
    let line = console.input.trim_start();
    if !line.contains(char::is_whitespace) {
        return parse::complete(line, console.scene_commands);
    }
    let name = line.split_whitespace().next().unwrap_or_default();
    let usages: Vec<&str> =
        parse::described(name, console.scene_commands).into_iter().map(|(usage, _)| usage).collect();
    let words = Words { cars: &console.cars, settings: &parse::SET_SHORTHANDS };
    suggest::arguments(line, &usages, &words)
}

/// Complete the word being typed; list the choices if there are several. Whether the line changed.
fn tab_complete(console: &mut Console) -> bool {
    let found = candidates(console);
    if found.is_empty() {
        return false;
    }
    let from = console.input.rfind(char::is_whitespace).map_or(0, |at| at + 1);
    let typed = console.input.len() - from;
    if let [only] = found.as_slice() {
        console.input.replace_range(from.., &format!("{only} "));
        return true;
    }
    let prefix = common_prefix(&found);
    if prefix.len() > typed {
        console.input.replace_range(from.., &prefix);
        return true;
    }
    logbuf::output(&found.join("  "));
    false
}

fn common_prefix(words: &[String]) -> String {
    let first = &words[0];
    let len =
        (0..first.len()).take_while(|&i| words.iter().all(|w| w.as_bytes().get(i) == first.as_bytes().get(i))).count();
    first.get(..len).unwrap_or_default().to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn console_with(history: &[&str]) -> Console {
        Console { history: history.iter().map(|s| (*s).to_owned()).collect(), ..Console::default() }
    }

    #[test]
    fn history_walks_back_and_forth() {
        let mut c = console_with(&["a", "b", "c"]);
        history_step(&mut c, false);
        assert_eq!(c.input, "", "down with nothing selected does nothing");
        history_step(&mut c, true);
        assert_eq!(c.input, "c");
        history_step(&mut c, true);
        history_step(&mut c, true);
        history_step(&mut c, true);
        assert_eq!(c.input, "a", "stops at the oldest");
        history_step(&mut c, false);
        assert_eq!(c.input, "b");
        history_step(&mut c, false);
        history_step(&mut c, false);
        assert_eq!(c.input, "", "past the newest clears the line");
    }

    fn completed(input: &str) -> String {
        let scene_commands = &[("car <x>", ""), ("cars", ""), ("drive [car]", "")];
        let mut console = Console { input: input.into(), scene_commands, ..Console::default() };
        console.cars = vec!["COPSUV".into(), "COPSUVL".into(), "VAN".into()];
        tab_complete(&mut console);
        console.input
    }

    #[test]
    fn tab_completes_a_unique_name_and_the_common_prefix() {
        let _guard = logbuf::TEST_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        assert_eq!(completed("resol"), "resolution ");
        assert_eq!(completed("c"), "c", "car, cars and clear share only c");
        assert_eq!(completed("ca"), "car");
        assert_eq!(completed("drive v"), "drive VAN ", "an argument too");
        assert_eq!(completed("drive cop"), "drive COPSUV");
    }
}
