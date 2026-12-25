//! UI-031 is the career race list: verify actual RacePage slot artwork, state, detail synchronization and loaded assets.

use blackbox_feng::runtime::pad;
use blackbox_feng::{NodeKind, fe_hash_upper};
use game_install::GameDir;

use super::*;
use crate::frontend::career_screens::rep_sheets::{Kind, Sheet, icons, playtest::Harness};
use crate::frontend::challenge_series::{Maps, Zoom};
use crate::frontend::logic::Args;

const KINDS: [(RaceType, u32); 6] = [
    (RaceType::Sprint, 0x2521_E5EB),
    (RaceType::Circuit, 0xE963_8D3E),
    (RaceType::Drag, 0xAAAB_31E9),
    (RaceType::Knockout, 0x3A01_5595),
    (RaceType::Tollbooth, 0x1A09_1045),
    (RaceType::SpeedTrap, 0x66C9_A7B6),
];

#[test]
#[ignore = "needs installed Blacklist race lists"]
fn installed_blacklist_race_sheet_only_offers_world_events() {
    let dir = GameDir::open(std::env::var_os("NFSMW_GAME_DIR").unwrap()).unwrap();
    let gameplay = nfsmw_data::gameplay::load(&dir).unwrap();
    crate::i18n::start(&dir, None);
    let maps = crate::ui::read_wanted(&dir, "TRACKS/L2RA/TrackMaps.bin", |_| true).unwrap();
    let mut reversed = 0;
    let board = Board::from_data(&gameplay, None);
    let data = crate::career::CareerData::from_parts(gameplay.clone(), &[], None, None);
    let mut blacklist = Blacklist::new(data.bins.clone(), 16).unwrap();
    for bin in (1..=15).rev() {
        blacklist.enter_bin(bin);
    }
    for bin in &data.bins {
        let source = gameplay.bins.iter().find(|source| source.number == i32::from(bin.number)).unwrap();
        let rows = race_rows(&blacklist, &gameplay.races, None, bin.number);
        assert_eq!(rows.len(), source.world_races.len(), "bin {} appended rival races", bin.number);
        for (row, key) in rows.iter().zip(&source.world_races) {
            let race = gameplay.races.iter().find(|race| race.key == *key).unwrap();
            assert_eq!(row.event, crate::career::race_event_id(race));
            assert!(!row.boss && !race.story.boss_race);
            assert!(maps.iter().any(|map| map.name_hash == row.map), "missing route for {}", row.event);
            assert!(row.length > 0.0, "missing distance for {}", row.event);
            assert_ne!(track_name(&row.event), row.event);
            assert_eq!(row.cops, race.params.cops_in_race);
            if let Some(track) = board.tracks.iter().find(|t| t.name == race.name) {
                assert_eq!(track.event, row.event);
                assert_eq!(track.bin, Some(bin.number));
                assert_eq!(track.map_texture, row.map);
            }
            if row.event.ends_with(".r") {
                reversed += 1;
            }
            if row.event == "3.3.1.r" {
                assert_eq!(bin.number, 2);
                assert_eq!(row.kind, RaceType::Knockout);
                assert_eq!(row.laps, 3);
                assert!(!row.cops);
                assert!((row.length - 28644.66).abs() < 1.0);
                assert_eq!(track_name(&row.event), game_text(label_hash("TRACKNAME_3_3_1_R")));
            }
            assert!(!bin.rival_events.contains(&row.event), "rival duel offered as a normal race");
        }
        let page = RacePage { bin: bin.number, rows };
        for (at, expected) in bin.races.iter().enumerate().take(page.len()) {
            let ask = page.ask(at).expect("entered world event can be selected");
            assert!(
                matches!(ask.then, crate::frontend::logic::Command::LaunchEvent { event }
                if event == *expected),
                "confirmation lost the selected event"
            );
        }
    }
    assert!(reversed > 0);
}

fn fixture() -> RacePage {
    let rows = (0..13)
        .map(|at| RaceRow {
            event: format!("15.1.{}", at + 1),
            kind: KINDS[at % KINDS.len()].0,
            boss: at > 8,
            status: match at % 3 {
                0 => Status::Open,
                1 => Status::Locked,
                _ => Status::Done,
            },
            cash: 1_000,
            cops: at % 2 == 0,
            score: NodeState::default(),
            laps: 2,
            length: 1_000.0,
            map: 0,
            crop: Crop::WHOLE,
        })
        .collect();
    RacePage { bin: 15, rows }
}

#[test]
#[ignore = "needs the game (set NFSMW_GAME_DIR)"]
fn career_playtest_race_list_uses_each_event_type_icon_and_keeps_details_on_the_selected_slot() {
    let mut h = Harness::installed();
    for (_, texture) in KINDS {
        assert!(h.screens.assets().texture(texture).is_some(), "career race artwork {texture:08x} must decode");
    }
    let sheet = Sheet {
        moved: false,
        race_chosen: false,
        kind: Kind::Race,
        bin: 15,
        page: Box::new(fixture()),
        at: 0,
        icons: icons::Icons::default(),
        maps: Maps::default(),
        zoom: Zoom::at(Crop::WHOLE),
        shown_map: None,
        first: 0,
        metric: true,
        vertical: false,
        args: Args::default(),
    };
    h.open(crate::frontend::ids::screen::SAFE_HOUSE_RACE_SHEET, Box::new(sheet));
    // Visit every fixture row through real package input, including all open/locked/done variants and overflow.
    let path = [
        (0, 0),
        (pad::RIGHT, 1),
        (pad::RIGHT, 2),
        (pad::DOWN, 5),
        (pad::LEFT, 4),
        (pad::LEFT, 3),
        (pad::DOWN, 6),
        (pad::RIGHT, 7),
        (pad::RIGHT, 8),
        (pad::DOWN, 11),
        (pad::LEFT, 10),
        (pad::LEFT, 9),
        (pad::DOWN, 12),
    ];
    let mut first = 0;
    for (mask, selected) in path {
        if mask != 0 {
            h.press(mask);
        }
        if selected >= first + 9 {
            first = (selected / 3 + 1 - 3) * 3;
        }
        let expected = KINDS[selected % KINDS.len()].1;
        let slot = h.node(fe_hash_upper(&format!("EVENT_ICON_{}", selected - first + 1)));
        assert!(
            slot.visible && slot.z > 0.0 && h.tree().draw_order.contains(&slot.index),
            "selected slot {selected} is drawn"
        );
        assert!(
            matches!(slot.kind, NodeKind::Image { texture, .. } if texture == expected),
            "race {selected}: wrong list icon"
        );
        let detail = h.node(KIND_ICON);
        assert!(
            detail.visible && matches!(detail.kind, NodeKind::Image { texture, .. } if texture == expected),
            "race {selected}: details use same artwork"
        );
        assert_eq!(h.node(super::super::COUNTER_NOW).text, Some((selected + 1).to_string()));
        let kind_name = game_text(text::mode_label(KINDS[selected % KINDS.len()].0));
        assert_eq!(h.node(KIND_NAME).text.as_deref(), Some(kind_name.as_str()), "race {selected}: matching type label");
        for slot in 0..9 {
            let row = first + slot;
            if row >= 13 {
                continue;
            }
            let icon = h.node(fe_hash_upper(&format!("EVENT_ICON_{}", slot + 1)));
            let expected = KINDS[row % KINDS.len()].1;
            assert!(
                matches!(icon.kind, NodeKind::Image { texture, .. } if texture == expected),
                "window row {row}: stale Circuit placeholder"
            );
        }
    }
}

#[test]
#[ignore = "needs the game (set NFSMW_GAME_DIR)"]
fn career_playtest_installed_career_races_have_loaded_type_artwork_for_every_bin() {
    let dir =
        GameDir::open(std::path::PathBuf::from(std::env::var_os("NFSMW_GAME_DIR").expect("NFSMW_GAME_DIR"))).unwrap();
    let gameplay = nfsmw_data::gameplay::load(&dir).unwrap();
    let data = crate::career::CareerData::from_parts(gameplay, &[], None, None);
    let blacklist = Blacklist::new(data.bins.clone(), 15).unwrap();
    let assets = crate::ui::UiAssets::load(&dir).unwrap();
    let mut kinds = std::collections::BTreeSet::new();
    let mut count = 0;
    for bin in 1..=15 {
        let rows = race_rows(&blacklist, &data.gameplay.races, None, bin);
        assert!(!rows.is_empty(), "career bin {bin} must exercise race-list entries");
        let page = RacePage { bin, rows };
        for (at, row) in page.rows.iter().enumerate() {
            let texture = page.icon(at).unwrap();
            assert!(
                assets.texture(texture).is_some(),
                "bin {bin} race {}: missing type artwork {texture:08x}",
                row.event
            );
            if let Some((kind, expected)) = KINDS.iter().find(|(kind, _)| *kind == row.kind) {
                assert_eq!(texture, *expected, "bin {bin} race {}", row.event);
                kinds.insert(*kind as u8);
            }
            count += 1;
        }
    }
    assert!(count > 15, "installed race-list coverage must include more than one event per bin");
    assert_eq!(kinds.len(), KINDS.len(), "all six career race icon types are covered");
}
