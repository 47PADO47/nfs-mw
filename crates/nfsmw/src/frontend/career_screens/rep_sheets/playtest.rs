//! Installed-package reproductions for the career sheet playtest reports (UI-029/030).

use std::sync::Arc;

use blackbox_feng::runtime::pad;
use blackbox_feng::{NodeKind, UiNode, UiTree, fe_hash_upper};
use game_install::GameDir;

use super::*;
use crate::frontend::logic::Env;
use crate::frontend::screens::Screens;
use crate::settings::{Partial, Settings, test_caps};
use crate::ui::{Catalog, SCREEN_FILES};

pub(in crate::frontend::career_screens) struct Harness {
    pub screens: Screens,
    settings: Settings,
    changed: Partial,
    pub commands: Vec<Command>,
}

impl Harness {
    pub fn installed() -> Self {
        let root = std::env::var_os("NFSMW_GAME_DIR").expect("NFSMW_GAME_DIR");
        let dir = GameDir::open(std::path::PathBuf::from(root)).unwrap();
        let assets = Arc::new(UiAssets::load(&dir).unwrap());
        let catalog = Catalog::load(&dir, &SCREEN_FILES);
        Self {
            screens: Screens::new(catalog, assets),
            settings: Settings::from(Partial::default()),
            changed: Partial::default(),
            commands: Vec::new(),
        }
    }

    /// The screens opened from now on are drawn in the Custom look.
    pub fn custom(mut self) -> Self {
        self.settings.ui_style = crate::settings::UiStyle::Custom;
        self.screens.set_list_geometry(crate::frontend::screens::ListGeometry::of(&self.settings));
        self
    }

    /// The list a look draws the top screen from.
    pub fn list(&self) -> crate::ui::theme::MenuList {
        let shown = self.screens.presented(&Default::default(), crate::input::InputDevice::Xbox);
        shown.last().and_then(|top| top.list.clone()).expect("the look draws a list")
    }

    /// Selects a row of the top screen's list and presses it, with the pad or with the mouse.
    pub fn choose(&mut self, row: usize, mouse: bool) {
        if mouse {
            let point = self.row_point(row);
            self.hover(point);
            self.click(point);
        } else {
            let from = self.list().selected;
            for _ in 0..from.abs_diff(row) {
                self.press(if from < row { pad::DOWN } else { pad::UP });
            }
            self.press(pad::ACCEPT);
        }
        self.run(0, 60);
    }

    /// A point on a row, where the look draws it.
    fn row_point(&self, row: usize) -> Vec2 {
        let (list, look) = (self.list(), crate::frontend::screens::ListGeometry::of(&self.settings));
        let points = (0..480 * 60).map(|i| Vec2::new((i / 480) as f32 * 14.0 - 420.0, (i % 480) as f32 - 240.0));
        let on: Vec<Vec2> = points.filter(|&at| look.row_at(at, &list, list.aspect) == Some(row)).collect();
        *on.get(on.len() / 2).unwrap_or_else(|| panic!("row {row} is not on the screen"))
    }

    pub fn hover(&mut self, point: Vec2) {
        let mut env =
            Env { settings: &mut self.settings, changed: &mut self.changed, caps: test_caps::native(), mods: None };
        self.screens.hover_row(Some(point), &mut env);
        self.run(0, 1);
    }

    pub fn open(&mut self, name: &str, logic: Box<dyn ScreenLogic>) {
        self.open_held(name, logic, 0);
    }

    pub fn open_held(&mut self, name: &str, logic: Box<dyn ScreenLogic>, mask: u32) {
        let mut env =
            Env { settings: &mut self.settings, changed: &mut self.changed, caps: test_caps::native(), mods: None };
        self.commands = self.screens.open_with(name, logic, true, &mut env);
        self.run(mask, 100);
    }

    pub fn run(&mut self, mask: u32, frames: usize) {
        for _ in 0..frames {
            let mut env =
                Env { settings: &mut self.settings, changed: &mut self.changed, caps: test_caps::native(), mods: None };
            self.commands.extend(self.screens.update(1.0 / 60.0, mask, &mut env));
        }
    }

    pub fn press(&mut self, mask: u32) {
        self.run(mask, 2);
        self.run(0, 30);
    }

    pub fn wheel(&mut self, steps: i32) {
        let mut env =
            Env { settings: &mut self.settings, changed: &mut self.changed, caps: test_caps::native(), mods: None };
        self.commands.extend(self.screens.scroll(steps, &mut env));
        self.run(0, 30);
    }

    pub fn tree(&self) -> UiTree {
        self.screens.trees().pop().expect("a visible package")
    }

    pub fn presented(&self, device: crate::input::InputDevice) -> UiTree {
        self.screens.presented_trees(&crate::input::Bindings::default(), device).pop().unwrap()
    }

    pub fn click(&mut self, point: Vec2) {
        let mut env =
            Env { settings: &mut self.settings, changed: &mut self.changed, caps: test_caps::native(), mods: None };
        self.commands.extend(self.screens.click(point, &mut env).expect("sheet owns the click"));
        self.run(0, 30);
    }

    pub fn node(&self, hash: u32) -> UiNode {
        self.tree().nodes.into_iter().find(|n| n.name_hash == hash).unwrap_or_else(|| panic!("{hash:#x}"))
    }
}

struct FixturePage;

impl Page for FixturePage {
    fn len(&self) -> usize {
        13
    }
    fn status(&self, at: usize) -> Status {
        match at {
            1 => Status::Locked,
            2 => Status::Done,
            _ => Status::Open,
        }
    }
    fn icon(&self, at: usize) -> Option<u32> {
        (at < self.len()).then(|| crate::frontend::quick_play::text::mode_icon(nfsmw_data::gameplay::RaceType::Sprint))
    }
    fn name(&self, at: usize) -> String {
        format!("row {at}")
    }
    fn card(&self, at: usize, _: bool) -> crate::ui::theme::PartCard {
        crate::ui::theme::PartCard { name: format!("details {at}"), ..Default::default() }
    }
    fn heading(&self) -> u32 {
        blackbox_text::label_hash("REP_SHEET_RACE_EVENTS")
    }
    fn fill(&self, cx: &mut Cx, at: usize) {
        cx.text_object(COUNTER_NOW, &(at + 1).to_string());
    }
    fn ask(&self, at: usize) -> Option<Ask> {
        (self.status(at) != Status::Locked).then(|| Ask {
            label: blackbox_text::label_hash("REP_SHEET_RACE_CONFIRM"),
            then: Command::LaunchEvent { event: format!("test-{at}") },
        })
    }
}

fn sheet(kind: Kind) -> Sheet {
    Sheet {
        moved: false,
        race_chosen: false,
        kind,
        bin: 15,
        page: Box::new(FixturePage),
        at: 0,
        icons: icons::Icons::default(),
        maps: Maps::default(),
        zoom: Zoom::at(Crop::WHOLE),
        shown_map: None,
        first: 0,
        metric: true,
        vertical: false,
        args: Args::default(),
    }
}

#[test]
#[ignore = "needs the game (set NFSMW_GAME_DIR)"]
fn career_playtest_sheet_icons_are_visible_on_each_page() {
    let mut h = Harness::installed();
    for (kind, name) in [
        (Kind::Race, screen::SAFE_HOUSE_RACE_SHEET),
        (Kind::Milestones, screen::SAFE_HOUSE_MILESTONES),
        (Kind::Bounty, screen::SAFE_HOUSE_BOUNTY),
    ] {
        h.open(name, Box::new(sheet(kind)));
        for slot in 1..=9 {
            let icon = h.node(fe_hash_upper(&format!("EVENT_ICON_{slot}")));
            assert!(icon.visible, "{name}: icon {slot} is hidden");
            assert!(matches!(icon.kind, NodeKind::Image { .. }));
            assert!(
                matches!(icon.kind, NodeKind::Image { texture: 0x2521_E5EB, .. }),
                "{name}: stale circuit placeholder"
            );
        }
        assert!(h.node(0x688A_1551).visible, "{name}: scrollbar backing");
        assert!(h.node(0x3FBB_7A4E).visible, "{name}: scrollbar handle");
        let lock = [0x7AD9_3592, 0xE636_228E]
            .into_iter()
            .find_map(|hash| h.tree().nodes.into_iter().find(|n| n.name_hash == hash))
            .unwrap();
        assert!(
            lock.visible && matches!(lock.kind, NodeKind::Image { texture: 0x0018_ED48, .. }),
            "{name}: locked row marker"
        );
        let done = [0x7AD9_3593, 0xE636_228F]
            .into_iter()
            .find_map(|hash| h.tree().nodes.into_iter().find(|n| n.name_hash == hash))
            .unwrap();
        assert!(
            done.visible && matches!(done.kind, NodeKind::Image { texture: 0x028F_EADD, .. }),
            "{name}: completed row marker"
        );
    }
}

#[test]
#[ignore = "needs the game (set NFSMW_GAME_DIR)"]
fn career_playtest_sheet_down_moves_one_authored_grid_row_and_scrolls() {
    let mut h = Harness::installed();
    h.open(screen::SAFE_HOUSE_MILESTONES, Box::new(sheet(Kind::Milestones)));
    h.press(pad::DOWN);
    assert_eq!(h.node(COUNTER_NOW).text.as_deref(), Some("4"), "the package has three columns");
    h.press(pad::DOWN);
    h.press(pad::DOWN);
    assert_eq!(h.node(COUNTER_NOW).text.as_deref(), Some("10"));
    assert!(h.node(fe_hash_upper("EVENT_ICON_7")).visible, "selected row stays in the window");
    h.wheel(-1);
    assert_eq!(h.node(COUNTER_NOW).text.as_deref(), Some("13"));
    let last = h.node(fe_hash_upper("EVENT_ICON_7"));
    let unused = h.node(fe_hash_upper("EVENT_ICON_8"));
    assert!(last.visible && !unused.visible, "unused slots leave the final window");
    h.open(screen::SAFE_HOUSE_MILESTONES, Box::new(sheet(Kind::Milestones)));
    assert_eq!(h.node(COUNTER_NOW).text.as_deref(), Some("13"), "reopening keeps selection");
    h.press(pad::ACCEPT);
    assert_eq!(h.screens.top(), Some(screen::DIALOG));
}

#[test]
#[ignore = "needs the game (set NFSMW_GAME_DIR)"]
fn career_playtest_sheet_click_selects_the_visible_entry_and_locked_rows_do_not_launch() {
    let mut h = Harness::installed();
    h.open(screen::SAFE_HOUSE_RACE_SHEET, Box::new(sheet(Kind::Race)));
    let locked = h.node(fe_hash_upper("EVENT_ICON_2")).position.truncate();
    h.click(locked);
    assert_eq!(h.screens.top(), Some(screen::SAFE_HOUSE_RACE_SHEET));
    assert_eq!(h.node(COUNTER_NOW).text.as_deref(), Some("2"));
    let open = h.node(fe_hash_upper("EVENT_ICON_4")).position.truncate();
    h.click(open);
    assert_eq!(h.screens.top(), Some(screen::DIALOG));
}

#[test]
#[ignore = "needs the game (set NFSMW_GAME_DIR)"]
fn career_playtest_sheet_footers_have_bound_keyboard_and_controller_icons() {
    use crate::input::InputDevice;
    let mut h = Harness::installed();
    for (kind, name) in [
        (Kind::Race, screen::SAFE_HOUSE_RACE_SHEET),
        (Kind::Milestones, screen::SAFE_HOUSE_MILESTONES),
        (Kind::Bounty, screen::SAFE_HOUSE_BOUNTY),
    ] {
        h.open(name, Box::new(sheet(kind)));
        for device in [InputDevice::Keyboard, InputDevice::Xbox] {
            let tree = h.presented(device);
            if device == InputDevice::Xbox {
                assert!(tree.nodes.iter().any(|n| n.visible && matches!(n.kind, NodeKind::Image { texture, .. } if texture == crate::ui::input_icons::ATLAS)), "{name} {device:?}: missing bound input icons");
            }
            if device == InputDevice::Keyboard {
                assert!(
                    tree.nodes.iter().any(|n| n.visible && n.text.as_deref() == Some("Esc")),
                    "{name}: missing keyboard Back"
                );
            }
            let back = crate::frontend::prompts::HintLabel::Back.text();
            assert_eq!(
                tree.nodes.iter().filter(|n| n.visible && n.text.as_deref() == Some(&back)).count(),
                1,
                "{name} {device:?}: duplicate Back"
            );
        }
    }
}

#[test]
#[ignore = "needs installed career sheets and their help packages"]
fn career_sheet_tips_use_the_bound_button_and_the_package_closes_to_the_same_sheet() {
    use crate::frontend::prompts::{HintLabel, sheets::TIPS};
    use crate::input::{Bindings, InputDevice};
    let mut h = Harness::installed();
    for (kind, name, help) in [
        (Kind::Race, screen::SAFE_HOUSE_RACE_SHEET, "SafehouseRaceSheet_HELP.fng"),
        (Kind::Milestones, screen::SAFE_HOUSE_MILESTONES, "SafehouseMilestones_HELP.fng"),
        (Kind::Bounty, screen::SAFE_HOUSE_BOUNTY, "SafeHouseBounty_HELP.fng"),
    ] {
        h.open(name, Box::new(sheet(kind)));
        for device in [InputDevice::Keyboard, InputDevice::Xbox] {
            let tree = h.presented(device);
            let tips = HintLabel::Game(TIPS).text();
            assert_eq!(
                tree.nodes.iter().filter(|n| n.visible && n.text.as_deref() == Some(&tips)).count(),
                1,
                "{name}"
            );
        }
        // The covered sheet can bring back its own Esc and Back during the help entrance.
        let back = HintLabel::Back.text();
        let bindings = Bindings::default();
        let tips = (pad::BUTTON0 << 1) | (pad::BUTTON0 << 5);
        for frame in 0..92 {
            h.run(if frame < 2 { tips } else { 0 }, 1);
            if !h.screens.top().is_some_and(|s| s.eq_ignore_ascii_case(help)) {
                continue;
            }
            for device in [InputDevice::Keyboard, InputDevice::Xbox] {
                let stack = h.screens.presented_trees(&bindings, device);
                let (_, covered) = stack.split_last().expect("help overlay");
                for sheet in covered {
                    assert!(
                        sheet.draw_order.iter().all(|&i| sheet.nodes[i].text.as_deref() != Some(&back)),
                        "{name} still shows Back under {help} on frame {frame} with {device:?}"
                    );
                }
            }
        }
        assert!(h.screens.top().is_some_and(|s| s.eq_ignore_ascii_case(help)));
        for device in [InputDevice::Xbox, InputDevice::Keyboard] {
            let stack = h.screens.presented_trees(&bindings, device);
            assert_eq!(
                stack.iter().flat_map(|t| &t.nodes).filter(|n| n.visible && n.text.as_deref() == Some(&back)).count(),
                1,
                "overlapping back hints on {help}"
            );
            let overlay = stack.last().unwrap();
            assert!(overlay.nodes.iter().any(|n| n.visible && n.text.as_deref() == Some(&back)));
        }
        h.press(pad::BACK);
        h.run(0, 90);
        assert_eq!(h.screens.top(), Some(name));
        for device in [InputDevice::Keyboard, InputDevice::Xbox] {
            let sheet = h.presented(device);
            assert!(sheet.draw_order.iter().any(|&i| sheet.nodes[i].text.as_deref() == Some(&back)));
        }
    }
}
