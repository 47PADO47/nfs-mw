use super::*;
use crate::devtools::kit::driver;

struct Bench {
    ctx: egui::Context,
    state: State,
    view: View,
    asked: Vec<Ask>,
}

fn row(id: &str, loaded: bool, enabled: bool) -> Row {
    Row { id: id.into(), title: format!("The {id}"), loaded, enabled, ..Row::default() }
}

fn setting(handle: u64, label: &str, kind: MenuKind, value: f32) -> RowInfo {
    RowInfo { handle, owner: "walls".into(), label: label.into(), kind, value, default: value, help: String::new() }
}

impl Bench {
    fn new() -> Self {
        let mut waiting = row("canyon", false, true);
        waiting.reason = Some("needs Another Game: say where it is installed".into());
        let choices = vec!["Old".to_owned(), "Neon".to_owned()];
        let view = View {
            rows: vec![row("walls", true, true), waiting, row("trees", false, false)],
            settings: vec![
                setting(7, "Graffiti", MenuKind::Toggle, 1.0),
                setting(8, "Style", MenuKind::List { choices }, 0.0),
            ],
            ..View::default()
        };
        Self { ctx: egui::Context::default(), state: State::default(), view, asked: Vec::new() }
    }

    fn pass(&mut self, events: Vec<egui::Event>) -> Vec<egui::epaint::ClippedShape> {
        driver::pass(&self.ctx, events, |ctx| self.asked.extend(show(ctx, &mut self.state, &self.view)))
    }

    fn click(&mut self, label: &str) {
        driver::click(&mut |events| self.pass(events), label);
    }

    fn reads(&mut self, text: &str) -> bool {
        self.pass(Vec::new());
        let shapes = self.pass(Vec::new());
        driver::texts(&shapes).iter().any(|shown| shown.contains(text))
    }
}

#[test]
fn the_list_says_why_a_mod_is_not_running_and_opens_it() {
    let mut bench = Bench::new();
    assert!(bench.reads("1 of 3 running") && bench.reads("needs Another Game"));
    bench.click("The walls");
    assert_eq!((bench.state.page, bench.state.chosen.as_deref()), (ONE, Some("walls")));
    assert!(bench.reads("Graffiti"));
}

#[test]
fn back_leaves_a_mod_for_where_it_was_opened_and_then_the_panel() {
    let mut bench = Bench::new();
    bench.click("The walls");
    assert!(bench.state.back());
    assert_eq!(bench.state.page, LIST);
    assert!(bench.reads("The trees"), "the list is up again");
    assert!(!bench.state.back(), "the list closes");
    kit::search_for(&bench.ctx, "wal");
    bench.click("The walls");
    assert!(kit::searched(&bench.ctx).is_empty());
    bench.click("Back");
    assert_eq!(bench.state.page, LIST);
    bench.pass(Vec::new());
    assert_eq!(kit::searched(&bench.ctx), "wal", "the search is still there");
}

#[test]
fn the_list_switches_a_mod_without_opening_it_and_a_controller_returns_to_its_row() {
    let mut bench = Bench::new();
    bench.click("The trees");
    assert!(bench.state.back());
    driver::arrive(&bench.ctx);
    bench.pass(Vec::new());
    let key = |pressed| egui::Event::Key {
        key: egui::Key::ArrowRight,
        physical_key: None,
        pressed,
        repeat: false,
        modifiers: egui::Modifiers::NONE,
    };
    bench.pass(vec![key(true), key(false)]);
    assert_eq!(bench.asked, [Ask::Switch(2)]);
    bench.view.rows[2].enabled = true;
    assert!(bench.reads("On after a restart"));
    assert_eq!(bench.state.page, LIST);
}

#[test]
fn the_page_of_a_mod_flips_its_switch_and_its_settings() {
    let mut bench = Bench::new();
    bench.click("The walls");
    bench.click("Enabled");
    bench.click("Graffiti");
    driver::choose(&mut |events| bench.pass(events), "Style", "Neon");
    assert_eq!(bench.asked, [Ask::Switch(0), Ask::Set(7, 0.0), Ask::Set(8, 1.0)]);
}

#[test]
fn every_page_draws_with_nothing_to_show() {
    let mut bench = Bench::new();
    bench.view = View::default();
    for page in 0..PAGES.len() {
        bench.state.page = page;
        bench.pass(Vec::new());
    }
    assert!(bench.asked.is_empty());
}

#[test]
fn the_console_goes_to_a_page_or_a_mod() {
    let mut bench = Bench::new();
    assert!(bench.state.go_to("other GAMES", &bench.view.rows).is_some());
    assert_eq!(bench.state.page, 3);
    assert!(bench.state.go_to("Canyon", &bench.view.rows).is_some());
    assert_eq!((bench.state.page, bench.state.chosen.as_deref()), (ONE, Some("canyon")));
    assert!(bench.state.go_to("nothing", &bench.view.rows).is_none());
}

#[test]
fn filters_keep_manager_indices_and_the_dependency_button_targets_the_needed_mod() {
    let mut bench = Bench::new();
    bench.state.filters.status = nfsmw_config::modding::catalog::Filter::Off;
    assert!(!bench.reads("The walls") && bench.reads("The trees"));
    bench.click("The trees");
    bench.click("Enabled");
    assert_eq!(bench.asked, [Ask::Switch(2)]);
    bench.state.back();
    bench.state.go_to("problems", &bench.view.rows).unwrap();
    assert!(bench.reads("The canyon") && !bench.reads("The trees"));
    bench.click("The canyon");
    bench.view.needs.push(Need {
        text: "Needs trees".into(),
        met: false,
        fix: Some(crate::modding::manager::Fix { id: "trees".into(), enable: true }),
    });
    bench.click("Turn on");
    assert_eq!(bench.asked, [Ask::Switch(2), Ask::Switch(2)]);
}

#[test]
fn the_list_switch_is_a_separate_mouse_target_and_technical_details_start_closed() {
    let mut bench = Bench::new();
    bench.pass(Vec::new());
    let shapes = bench.pass(Vec::new());
    let y = shapes
        .iter()
        .find_map(|s| match &s.shape {
            egui::Shape::Text(t) if t.galley.text() == "The trees" => Some(t.pos.y + t.galley.rect.center().y),
            _ => None,
        })
        .expect("tree row");
    let knob = shapes
        .iter()
        .find_map(|s| match &s.shape {
            egui::Shape::Circle(c) if (c.center.y - y).abs() < 4. => Some(c.center),
            _ => None,
        })
        .expect("switch");
    driver::click_at(&mut |events| bench.pass(events), knob);
    assert_eq!(bench.asked, [Ask::Switch(2)]);
    assert_eq!(bench.state.page, LIST);
    bench.click("The trees");
    assert!(bench.reads("Enabled") && !bench.reads("Priority"));
    bench.click("Technical");
    assert!(bench.reads("Priority"));
}
