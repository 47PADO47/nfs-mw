//! With the install (`NFSMW_GAME_DIR`): each sheet's package has every object the sheet fills or hides.

use game_install::GameDir;

use super::{Kind, used_objects};
use crate::frontend::ids::screen;
use crate::ui::Catalog;

#[test]
#[ignore = "needs the game (set NFSMW_GAME_DIR)"]
fn the_sheet_packages_have_the_objects_the_sheets_fill() {
    let root = std::env::var_os("NFSMW_GAME_DIR").expect("NFSMW_GAME_DIR");
    let dir = GameDir::open(std::path::PathBuf::from(root)).unwrap();
    let catalog = Catalog::load(&dir, &["FRONTEND/FrontB.lzc"]);
    for (kind, package) in [
        (Kind::Race, screen::SAFE_HOUSE_RACE_SHEET),
        (Kind::Milestones, screen::SAFE_HOUSE_MILESTONES),
        (Kind::Bounty, screen::SAFE_HOUSE_BOUNTY),
    ] {
        let def = catalog.find(package).unwrap_or_else(|| panic!("{package} is not in the install"));
        for hash in used_objects(kind) {
            assert!(def.objects.iter().any(|o| o.name_hash == hash), "{hash:#x} is not an object of {package}");
        }
    }
}

#[test]
#[ignore = "needs the stock in-game sheets (set NFSMW_GAME_DIR)"]
fn the_in_game_twins_have_the_objects_the_sheets_fill() {
    let dir = GameDir::open(std::env::var_os("NFSMW_GAME_DIR").unwrap()).unwrap();
    let catalog = Catalog::load(&dir, &["GLOBAL/InGameB.bun"]);
    for (package, written) in [
        (screen::IN_GAME_RACE_SHEET, super::race::USED_IN_GAME.as_slice()),
        (screen::IN_GAME_MILESTONES, super::milestones::USED_IN_GAME.as_slice()),
        (screen::IN_GAME_BOUNTY, super::bounty::USED_IN_GAME.as_slice()),
    ] {
        let def = catalog.find(package).unwrap_or_else(|| panic!("{package} is not in the install"));
        for hash in written.iter().chain(&super::common::USED_IN_GAME) {
            assert!(def.objects.iter().any(|o| o.name_hash == *hash), "{hash:#x} is not an object of {package}");
        }
    }
}

/// Paused in a career, each sheet shows its own title, the chosen row's name and the career's cash, and none of the
/// example texts its package is stored with.
#[test]
#[ignore = "needs the stock in-game sheets and career data (set NFSMW_GAME_DIR)"]
fn the_in_game_twins_show_the_career_instead_of_their_example_texts() {
    use std::sync::Arc;

    use super::common::{TICKER_CASH, game_text, title_label};
    use super::playtest::Harness;
    use crate::career::{Career, CareerData, CareerHandle};
    use crate::frontend::logic::Args;
    use crate::frontend::prompts::HintLabel;
    use crate::input::InputDevice;

    let _guard = crate::career::SHARED_CAREER_TEST.lock().unwrap_or_else(|e| e.into_inner());
    let dir = GameDir::open(std::env::var_os("NFSMW_GAME_DIR").unwrap()).unwrap();
    let mut career = Career::new("INGAME", Arc::new(CareerData::load(&dir).unwrap()), &Default::default()).unwrap();
    career.blacklist.enter_bin(15);
    CareerHandle::shared().set(career);
    let mut h = Harness::installed();
    for (kind, package, name) in [
        (Kind::Race, screen::IN_GAME_RACE_SHEET, 0x9BA7_8BA2),
        (Kind::Milestones, screen::IN_GAME_MILESTONES, 0xB511_7FDE),
        (Kind::Bounty, screen::IN_GAME_BOUNTY, 0xB511_7FDE),
    ] {
        let args = Args { rival: 15, pause: true, ..Args::default() };
        h.open(package, super::make(&package.to_ascii_lowercase(), args).unwrap());
        let tree = h.tree();
        let texts = |group: u32| {
            let at = tree.nodes.iter().find(|n| n.name_hash == group).unwrap().index;
            let inside = tree.nodes.iter().filter(|n| n.parent == Some(at));
            inside.filter_map(|n| n.text.clone()).collect::<Vec<_>>()
        };
        let title = game_text(title_label(kind));
        assert!(!title.is_empty());
        // Race nests the two header strings inside another group. Their names are common to all three sheets.
        let headers = tree.nodes.iter().filter(|n| n.name_hash == crate::frontend::ids::PAUSE_HEADER);
        let titles: Vec<_> = headers.filter_map(|n| n.text.as_deref()).collect();
        assert_eq!(titles, [title.as_str(); 2], "{package}");
        let names = texts(name);
        assert!(names.len() == 2 && names[0] == names[1] && !names[0].is_empty(), "{package}: {names:?}");
        assert!(texts(TICKER_CASH).iter().all(|t| t.starts_with(&game_text(0x073B_79E0))), "{package}");
        for node in tree.nodes.iter().filter(|n| n.visible) {
            assert!(!matches!(node.text.as_deref(), Some("Jimmy Mango" | "10000")), "{package}: {:#x}", node.name_hash);
        }
        for device in [InputDevice::Keyboard, InputDevice::Xbox] {
            let back = HintLabel::Back.text();
            let shown = h.presented(device);
            let count = shown.nodes.iter().filter(|n| n.visible && n.text.as_deref() == Some(&back)).count();
            assert_eq!(count, 1, "{package} {device:?}");
        }
    }
    CareerHandle::shared().clear();
}

#[test]
#[ignore = "needs the stock in-game and safe-house milestone packages"]
fn installed_milestone_twins_have_distinct_cursor_cues() {
    use blackbox_feng::{Runtime, fe_hash_upper, runtime::Outgoing};

    let dir = GameDir::open(std::env::var_os("NFSMW_GAME_DIR").unwrap()).unwrap();
    let catalog = Catalog::load(&dir, &["FRONTEND/FrontB.lzc", "GLOBAL/InGameB.bun"]);
    let mut runtime = Runtime::new();
    for (name, cursor, expected) in [
        (screen::SAFE_HOUSE_MILESTONES, 0x0674_5352, 0x1CFA_D52B),
        (screen::IN_GAME_MILESTONES, 0xD4FE_BDB2, 0x9197_0159),
    ] {
        let package = runtime.load(catalog.find(name).unwrap().clone());
        let cursor = runtime.find(package, cursor).unwrap();
        for slot in 1..=9 {
            runtime.run_script(cursor, fe_hash_upper(&format!("POS{slot}")));
            runtime.update(1.0 / 60.0);
            assert!(
                runtime.take_outgoing().iter().any(|event| {
                    matches!(event, Outgoing::Sound { message, authored: true, .. } if *message == expected)
                }),
                "{name} slot {slot}"
            );
        }
    }
}
