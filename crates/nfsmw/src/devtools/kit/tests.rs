//! The widgets through real egui passes: what the keys, the pointer and the search do to a page of rows.
use egui::{Event, Key, Modifiers, epaint::ClippedShape};

use super::{Asked, Dock, Entry, Fmt, Shell, driver, keys};
use crate::devtools::panels::{Panel, Request};

const WORDS: [&str; 8] = ["one", "two", "three", "four", "five", "six", "seven", "eight"];

/// A panel of two pages with one row of each kind.
#[derive(Default)]
struct Bench {
    ctx: egui::Context,
    page: usize,
    on: bool,
    amount: f32,
    word: usize,
    locked: bool,
    pressed: Option<usize>,
    twins: [bool; 2],
}

impl Bench {
    fn pass(&mut self, events: Vec<Event>) -> Vec<ClippedShape> {
        let ctx = self.ctx.clone();
        driver::pass(&ctx, events, |ctx| {
            let shell = Shell {
                panel: Panel::ExtraOptions,
                sections: &["Values", "More"],
                status: String::new(),
                message: None,
                dock: Dock::Left,
            };
            let mut page = self.page;
            shell.show(
                ctx,
                &mut page,
                |_| {},
                |ui, at| {
                    let search = super::searching(ui.ctx());
                    if search || at == 0 {
                        self.values(ui);
                    }
                    if search || at == 1 {
                        self.more(ui);
                    }
                },
            );
            self.page = page;
        })
    }

    fn values(&mut self, ui: &mut egui::Ui) {
        super::heading(ui, "First things");
        super::toggle(ui, "Switch", &mut self.on, false, "Turns it on.");
        super::slider(ui, "Amount", &mut self.amount, 0.0..=1.0, 0.0, Fmt::NUMBER, "");
        let all: Vec<usize> = (0..WORDS.len()).collect();
        super::pick_named(ui, "Word", &mut self.word, &all, 0, |at| WORDS[*at].to_owned(), "");
        super::needs(ui, false, "Never.", |ui| super::toggle(ui, "Locked", &mut self.locked, false, ""));
        if let Some(at) = super::buttons(ui, "Do", &["This", "That"], "") {
            self.pressed = Some(at);
        }
    }

    fn more(&mut self, ui: &mut egui::Ui) {
        super::heading(ui, "Second things");
        super::group(ui, "Folded", |ui| {
            for twin in &mut self.twins {
                super::toggle(ui, "Twin", twin, false, "");
            }
        });
    }

    fn press(&mut self, key: Key) {
        let event =
            |pressed| Event::Key { key, physical_key: Some(key), pressed, repeat: false, modifiers: Modifiers::NONE };
        self.pass(vec![event(true), event(false)]);
        // egui moves the focus at the end of a pass.
        self.pass(Vec::new());
    }

    fn keys(&mut self, keys: &[Key]) {
        keys.iter().for_each(|key| self.press(*key));
    }

    fn click(&mut self, label: &str) {
        driver::click(&mut |events| self.pass(events), label);
    }

    fn reads(&mut self, label: &str) -> bool {
        self.pass(Vec::new());
        let shapes = self.pass(Vec::new());
        driver::texts(&shapes).contains(&label)
    }

    fn search(&mut self, text: &str) {
        self.ctx.memory_mut(|memory| memory.request_focus(egui::Id::new("devtools_search")));
        self.pass(vec![Event::Text(text.to_owned())]);
    }
}

#[test]
fn the_arrows_walk_the_rows_and_change_the_one_in_focus() {
    let mut bench = Bench::default();
    bench.keys(&[Key::ArrowDown, Key::ArrowRight]);
    assert!(bench.on, "the first row takes the focus, right turns it on");
    bench.keys(&[Key::Enter]);
    assert!(!bench.on, "enter flips it");
    bench.keys(&[Key::ArrowDown, Key::ArrowRight, Key::ArrowRight]);
    assert_eq!(bench.amount, 0.05, "a fortieth of the range a press, shown as it is set");
    bench.keys(&[Key::ArrowDown, Key::ArrowRight]);
    assert_eq!(bench.word, 1);
    bench.keys(&[Key::ArrowDown, Key::ArrowRight, Key::Enter]);
    assert_eq!(bench.pressed, Some(1), "the locked row is passed over, and right moves to the second button");
    assert!(!bench.locked);
}

#[test]
fn backspace_and_the_controllers_x_put_the_default_back() {
    for key in [Key::Backspace, keys::RESET] {
        let mut bench = Bench { on: true, amount: 0.7, ..Default::default() };
        bench.keys(&[Key::ArrowDown, key]);
        assert!(!bench.on);
        assert_eq!(bench.amount, 0.7, "only the row in focus");
        bench.keys(&[Key::ArrowDown, key]);
        assert_eq!(bench.amount, 0.0);
    }
}

#[test]
fn a_long_choice_opens_a_list_that_the_keys_walk() {
    let mut bench = Bench::default();
    bench.keys(&[Key::ArrowDown, Key::ArrowDown, Key::ArrowDown, Key::Enter]);
    assert!(bench.reads("six"), "the list is open");
    bench.keys(&[Key::ArrowDown, Key::ArrowDown]);
    assert_eq!(bench.word, 0, "walking the list changes nothing yet");
    bench.keys(&[Key::Enter]);
    assert_eq!(bench.word, 2);
    assert!(!bench.reads("six"), "and closes it");
    bench.keys(&[Key::Enter, Key::ArrowDown, Key::Escape]);
    assert_eq!(bench.word, 2, "escape leaves it as it was");
    assert!(!bench.reads("six"));
}

#[test]
fn the_pointer_does_what_the_keys_do() {
    let mut bench = Bench::default();
    bench.click("Switch");
    assert!(bench.on, "the whole row is the switch");
    bench.click("Locked");
    assert!(!bench.locked);
    driver::choose(&mut |events| bench.pass(events), "Word", "seven");
    assert_eq!(bench.word, 6);
    driver::slide(&mut |events| bench.pass(events), "Amount", 0.5);
    assert_eq!(bench.amount, 0.5);
}

#[test]
fn searching_finds_rows_on_every_page_under_their_headings() {
    let mut bench = Bench::default();
    assert!(!bench.reads("Twin"));
    bench.search("twin");
    assert!(bench.reads("Twin") && bench.reads("Folded"), "a folded row is found, under its title");
    assert!(!bench.reads("Switch") && !bench.reads("First things"));
    bench.press(Key::Escape);
    assert!(bench.reads("Switch"));
    bench.search("turns");
    assert!(bench.reads("Switch") && !bench.reads("Amount"), "the help is searched too");
}

#[test]
fn the_page_of_the_changes_keeps_a_row_that_was_put_back() {
    let mut bench = Bench { on: true, twins: [false, true], ..Default::default() };
    bench.click("Changed");
    assert!(bench.reads("Switch") && bench.reads("First things") && bench.reads("Folded"));
    assert!(!bench.reads("Amount") && !bench.reads("Do") && !bench.reads("Second things"));
    bench.keys(&[Key::ArrowDown, Key::Backspace]);
    assert!(!bench.on);
    assert!(bench.reads("Switch"), "it stays until the page is left");
    bench.click("Values");
    assert!(bench.reads("Amount"));
    bench.click("Changed");
    assert!(!bench.reads("Switch") && bench.reads("Twin"));
    bench.search("amount");
    assert!(bench.reads("Amount") && !bench.reads("Twin"), "a search looks at everything again");
}

#[test]
fn rows_with_the_same_label_are_still_two_rows() {
    let mut bench = Bench { page: 1, ..Default::default() };
    bench.click("Folded");
    bench.keys(&[Key::ArrowDown]);
    bench.keys(&[Key::ArrowDown, Key::ArrowDown, Key::ArrowRight]);
    assert_eq!(bench.twins.iter().filter(|on| **on).count(), 1);
}

#[test]
fn the_bumpers_turn_the_page_and_the_triggers_ask_for_the_next_panel() {
    let mut bench = Bench::default();
    bench.press(keys::NEXT_SECTION);
    assert_eq!(bench.page, 1);
    bench.press(keys::NEXT_SECTION);
    assert!(bench.reads("Everything is at its default."), "the page of the changes comes last");
    bench.press(keys::NEXT_SECTION);
    assert_eq!(bench.page, 0, "round the end");
    assert!(bench.reads("Switch"));
    assert_eq!(super::take_request(&bench.ctx), None);
    bench.press(keys::NEXT_PANEL);
    assert_eq!(super::take_request(&bench.ctx), Some(Request::Open { panel: Panel::Garage, from_menu: false }));
}

#[test]
fn the_arrows_go_past_the_filter_of_a_long_list_and_come_back() {
    let ctx = egui::Context::default();
    let entries: Vec<Entry> =
        (0..20).map(|at| Entry { name: format!("Car {at}"), varies: at == 1, ..Default::default() }).collect();
    let mut asked = Vec::new();
    let mut on = false;
    let mut press = |key: Key| {
        let event =
            |pressed| Event::Key { key, physical_key: Some(key), pressed, repeat: false, modifiers: Modifiers::NONE };
        for events in [vec![event(true), event(false)], Vec::new()] {
            driver::pass(&ctx, events, |ctx| {
                egui::Area::new("page".into()).show(ctx, |ui| {
                    super::toggle(ui, "Switch", &mut on, false, "");
                    asked.extend(super::list(ui, "cars", &entries, ""));
                });
            });
        }
    };
    // egui only measures an area in its first pass.
    press(Key::F1);
    for key in [Key::Tab, Key::ArrowDown, Key::ArrowDown, Key::ArrowDown, Key::ArrowRight, Key::Enter] {
        press(key);
    }
    for key in [Key::ArrowUp, Key::ArrowUp, Key::ArrowUp, Key::Enter] {
        press(key);
    }
    assert_eq!(asked, [Asked::Vary { at: 1, forward: true }, Asked::Take(1)]);
    assert!(on, "up again, past the filter");
}
