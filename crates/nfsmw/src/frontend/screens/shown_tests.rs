//! The decorated trees across frames, against the packages of the install (skipped without `NFSMW_GAME_DIR`).

use std::sync::Arc;

use bevy_input::keyboard::KeyCode;
use blackbox_feng::runtime::pad;
use game_install::GameDir;

use super::Screens;
use crate::frontend::ids::screen;
use crate::frontend::logic::{Args, Env};
use crate::input::{Action, Bindings, InputDevice};
use crate::settings::{Partial, Settings, test_caps};
use crate::ui::{Catalog, SCREEN_FILES, UiAssets};

const FRAME: f32 = 1.0 / 60.0;

struct Rig {
    screens: Screens,
    settings: Settings,
    changed: Partial,
}

impl Rig {
    fn open(name: &str) -> Option<Self> {
        let root = std::env::var_os("NFSMW_GAME_DIR")?;
        let dir = GameDir::open(std::path::PathBuf::from(root)).unwrap();
        let assets = Arc::new(UiAssets::load(&dir).unwrap());
        let catalog = Catalog::load(&dir, &SCREEN_FILES);
        let mut rig = Self {
            screens: Screens::new(catalog, assets),
            settings: Settings::from(Partial::default()),
            changed: Partial::default(),
        };
        let mut env =
            Env { settings: &mut rig.settings, changed: &mut rig.changed, caps: test_caps::native(), mods: None };
        let _ = rig.screens.open(name, Args::default(), true, &mut env);
        Some(rig)
    }

    fn frames(&mut self, mask: u32, count: usize) {
        for _ in 0..count {
            let mut env =
                Env { settings: &mut self.settings, changed: &mut self.changed, caps: test_caps::native(), mods: None };
            let _ = self.screens.update(FRAME, mask, &mut env);
        }
    }
}

#[test]
fn an_unchanged_screen_hands_on_the_same_tree() {
    let Some(mut rig) = Rig::open(screen::MAIN_MENU) else { return };
    rig.frames(0, 120);
    let (bindings, device) = (Bindings::default(), InputDevice::Keyboard);
    let first = rig.screens.presented(&bindings, device);
    let builds = rig.screens.tree_builds();
    assert!(builds > 0, "the first frame builds");
    let second = rig.screens.presented(&bindings, device);
    assert_eq!(rig.screens.tree_builds(), builds, "a second frame of the same package builds nothing");
    assert!(Arc::ptr_eq(&first[0].tree, &second[0].tree), "the tree is handed on");
    assert_eq!(first[0].serial, second[0].serial);
}

#[test]
fn a_changed_package_builds_the_tree_again() {
    let Some(mut rig) = Rig::open(screen::MAIN_MENU) else { return };
    rig.frames(0, 120);
    let (bindings, device) = (Bindings::default(), InputDevice::Keyboard);
    let before = rig.screens.presented(&bindings, device);
    let builds = rig.screens.tree_builds();
    rig.frames(pad::RIGHT, 3);
    rig.frames(0, 3);
    let after = rig.screens.presented(&bindings, device);
    assert!(rig.screens.tree_builds() > builds, "moving the focus changed the package");
    assert_ne!(before[0].serial, after[0].serial);
}

#[test]
fn rebound_keys_and_another_device_build_the_tree_again() {
    let Some(mut rig) = Rig::open(screen::MAIN_MENU) else { return };
    rig.frames(0, 120);
    let (bindings, device) = (Bindings::default(), InputDevice::Keyboard);
    rig.screens.presented(&bindings, device);
    let builds = rig.screens.tree_builds();
    let mut rebound = bindings.clone();
    rebound.rebind_key(Action::MenuQuit, KeyCode::KeyZ);
    rig.screens.presented(&rebound, device);
    assert_eq!(rig.screens.tree_builds(), builds + 1, "the hints name the new key");
    rig.screens.presented(&rebound, InputDevice::Xbox);
    assert_eq!(rig.screens.tree_builds(), builds + 2, "the hints show the pad");
}

#[test]
#[ignore = "needs installed menus and fonts"]
fn installed_package_buttons_follow_changes_without_reopening_the_screen() {
    use blackbox_feng::NodeKind;
    let defaults = Bindings::default();
    let mut moved = defaults.clone();
    for action in [Action::MenuAccept, Action::MenuBack, Action::MenuButton1, Action::MenuButton2, Action::MenuButton3]
    {
        moved.rebind_key(action, KeyCode::KeyZ);
    }
    for name in
        [screen::CAR_SELECT, screen::PHOTO, screen::POST_RACE_RESULTS, screen::SMS_MAILBOXES, screen::SMS_MESSAGE]
    {
        let mut rig = Rig::open(name).expect("installed screen");
        rig.frames(0, 158);
        let sample = |bindings: &Bindings, device| {
            let frame = rig.screens.presented(bindings, device).pop().expect("visible package");
            let tree = &frame.tree;
            let nodes = tree.draw_order.iter().map(|&i| &tree.nodes[i]);
            if device == InputDevice::Xbox {
                assert!(
                    nodes
                        .clone()
                        .any(|n| matches!(n.kind, NodeKind::Image { texture: crate::ui::input_icons::ATLAS, .. })),
                    "{name} uses the current pad glyph"
                );
            }
            let keys = nodes
                .clone()
                .filter(|n| {
                    matches!(n.kind, NodeKind::Image { texture, .. }
                        if crate::frontend::prompts::package_footer::KEY_ART.contains(&texture))
                })
                .count();
            let labels = nodes.filter(|n| n.text.as_deref() == Some("Z")).count();
            (keys, labels)
        };
        let original = sample(&defaults, InputDevice::Keyboard);
        assert!(original.0 > 0, "{name} draws its installed keys");
        assert_eq!(sample(&defaults, InputDevice::Xbox).0, 0, "{name} hid all keyboard art");
        assert_eq!(
            sample(&moved, InputDevice::Keyboard),
            (0, original.1 + original.0),
            "{name} replaces each key once"
        );
        assert_eq!(sample(&defaults, InputDevice::Keyboard), original, "{name} restores its own pictures");
    }
}

#[test]
#[ignore = "needs installed menus and fonts"]
fn installed_blacklist_paragraph_draws_the_colour_over_the_shadow() {
    for name in [screen::SAFE_HOUSE_REPUTATION_OVERVIEW, screen::IN_GAME_REPUTATION_OVERVIEW] {
        let mut rig = Rig::open(name).expect("installed overview");
        rig.frames(0, 158);
        let frame = rig.screens.presented(&Bindings::default(), InputDevice::Keyboard).pop().unwrap();
        let tree = &frame.tree;
        let mut lines = tree
            .draw_order
            .iter()
            .map(|&i| &tree.nodes[i])
            .filter(|n| matches!(n.name_hash, 0x5289_84C7 | 0xEF0D_EB6C));
        let shadow = lines.next().expect("black challenge shadow");
        let face = lines.next().expect("coloured challenge paragraph");
        assert_eq!(shadow.text, face.text);
        assert_eq!(&shadow.world_colour[..3], &[0; 3], "{name}");
        assert!(face.world_colour[..3].iter().all(|&channel| channel > 128), "{name}");
    }
}

#[test]
#[ignore = "needs installed messages and inbox package"]
fn installed_inbox_shows_the_handle_for_a_scrolling_story_list() {
    use crate::career::{Career, CareerData, CareerHandle};
    let _guard = crate::career::SHARED_CAREER_TEST.lock().unwrap_or_else(|e| e.into_inner());
    let dir = GameDir::open(std::env::var_os("NFSMW_GAME_DIR").unwrap()).unwrap();
    let mut career = Career::new("SMS", Arc::new(CareerData::load(&dir).unwrap()), &Default::default()).unwrap();
    for id in 1..=100 {
        career.settings.sms.deliver(id);
    }
    CareerHandle::shared().set(career);
    let mut rig = Rig::open(screen::SMS_MAILBOXES).unwrap();
    rig.frames(0, 120);
    CareerHandle::shared().clear();
    let package = rig.screens.top_package().unwrap();
    let rt = &rig.screens.runtime;
    let handle = rt.find_guid(package, 0x0012_2312).unwrap();
    assert_eq!(rt.script_of(handle), Some(blackbox_feng::fe_hash_upper("SHOW")));
    assert!(rt.size(handle).unwrap().y < 50.0);
}
