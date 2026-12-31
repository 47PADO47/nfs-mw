//! Tests for `factory::slot_for`: which menu slot each package is drawn for. No game data and no GPU are needed.

use super::*;

fn plain() -> Args {
    Args::default()
}

#[test]
fn main_menu_is_the_main_menu_slot() {
    assert_eq!(slot_for("MainMenu.fng", &plain()), Some(ElementId::MainMenu));
}

#[test]
fn main_menu_sub_is_categories_unless_it_is_the_safe_house() {
    assert_eq!(slot_for("MainMenu_Sub.fng", &plain()), Some(ElementId::Categories));
    let safehouse = Args { safehouse: true, ..Args::default() };
    assert_eq!(slot_for("MainMenu_Sub.fng", &safehouse), Some(ElementId::SafeHouseMenu));
}

#[test]
fn pause_main_is_the_pause_menu_or_the_categories_with_options() {
    assert_eq!(slot_for("Pause_Main.fng", &plain()), Some(ElementId::PauseMenu));
    let options = Args { options: true, ..Args::default() };
    assert_eq!(slot_for("Pause_Main.fng", &options), Some(ElementId::Categories));
}

#[test]
fn option_tables_share_the_option_table_slot() {
    assert_eq!(slot_for("Options.fng", &plain()), Some(ElementId::OptionTable));
    assert_eq!(slot_for("Pause_Options.fng", &plain()), Some(ElementId::OptionTable));
}

#[test]
fn the_lists_of_races_share_the_track_select_slot() {
    assert_eq!(slot_for("Track_Select.fng", &plain()), Some(ElementId::TrackSelect));
    assert_eq!(slot_for("Track_Options.fng", &plain()), Some(ElementId::TrackSelect));
    assert_eq!(slot_for("ChallengeSeries.fng", &plain()), Some(ElementId::TrackSelect));
    assert_eq!(slot_for("EngageEventDialog.fng", &plain()), Some(ElementId::TrackSelect));
    assert_eq!(slot_for("Quick_Race_Brief.fng", &plain()), Some(ElementId::CarLot));
}

#[test]
fn career_screens_take_their_career_slots() {
    let cases = [
        ("SafeHouseRivalChallenge.fng", ElementId::Blacklist),
        ("SafeHouseRivalBio.fng", ElementId::Blacklist),
        ("Car_Select.fng", ElementId::CarLot),
        ("RapSheetMain.fng", ElementId::RapSheet),
        ("RapSheetRankingsDetail.fng", ElementId::RapSheet),
        ("RapSheetLogin_ENDGAME.fng", ElementId::RapSheet),
        ("RapSheetMain_ENDGAME.fng", ElementId::RapSheet),
        ("SafehouseRegionUnlock.fng", ElementId::RegionUnlock),
        ("GameWon.fng", ElementId::RegionUnlock),
        ("SafehouseMarkers.fng", ElementId::RaceResults),
        ("MC_Main.fng", ElementId::MemoryCard),
        ("MC_List.fng", ElementId::MemoryCard),
        ("SMS_Mailboxes.fng", ElementId::Sms),
        ("SMS_Message.fng", ElementId::Sms),
    ];
    for (name, slot) in cases {
        assert_eq!(slot_for(name, &plain()), Some(slot), "{name}");
    }
}

#[test]
fn names_match_in_any_case() {
    assert_eq!(slot_for("mainmenu.FNG", &plain()), Some(ElementId::MainMenu));
    assert_eq!(slot_for("car_SELECT.fng", &plain()), Some(ElementId::CarLot));
}

#[test]
fn the_pages_about_one_rival_are_lists_as_the_races_are() {
    for name in super::REPUTATION_PAGES {
        assert_eq!(slot_for(name, &plain()), Some(ElementId::TrackSelect), "{name}");
    }
}

#[test]
fn the_photo_and_the_title_screens_have_their_slots() {
    assert_eq!(slot_for("InGamePhotoMaster.fng", &plain()), Some(ElementId::Photo));
    for name in ["MW_LS_Splash.fng", "WS_MW_LS_Splash.fng"] {
        assert_eq!(slot_for(name, &plain()), Some(ElementId::Loading), "{name}");
    }
}

#[test]
fn screens_outside_the_catalogue_take_no_slot() {
    for name in ["WorldMapMain.fng", super::screen::PRESS_START] {
        assert_eq!(slot_for(name, &plain()), None, "{name}");
    }
}

#[test]
fn the_dialog_the_key_list_the_playlist_and_the_credits_have_their_own_slots() {
    assert_eq!(slot_for("Dialog.fng", &plain()), Some(ElementId::Dialog));
    assert_eq!(slot_for("InGameDialog.fng", &plain()), Some(ElementId::Dialog));
    assert_eq!(slot_for("ControllerUnplugged.fng", &plain()), Some(ElementId::Dialog));
    assert_eq!(slot_for("Options_PC_Controller.fng", &plain()), Some(ElementId::ControlsList));
    assert_eq!(slot_for("Pause_PC_Controller.fng", &plain()), Some(ElementId::ControlsList));
    assert_eq!(slot_for("EA_Trax_Jukebox.fng", &plain()), Some(ElementId::Jukebox));
    assert_eq!(slot_for("Credits.fng", &plain()), Some(ElementId::Credits));
    for results in ["PostRace_Results.fng", "PostRace_Pursuit.fng", "PostRace_MilestoneRewards.fng", "Infractions.fng"]
    {
        assert_eq!(slot_for(results, &plain()), Some(ElementId::RaceResults), "{results}");
    }
}

#[test]
fn the_pages_of_parts_share_the_garages_slot() {
    for name in [
        "CustomizeMain.fng",
        "MyCarsManager.fng",
        "Paint_BACKROOM.fng",
        "ShoppingCart_QR.fng",
        "ShoppingCart_BACKROOM.fng",
        "Rims.fng",
        "Spoilers_BACKROOM.fng",
        "CustomizePerformance_BACKROOM.fng",
        "Numbers.fng",
        "Showcase.fng",
    ] {
        assert_eq!(slot_for(name, &plain()), Some(ElementId::Garage), "{name}");
    }
    assert_eq!(slot_for("CustomHUD.fng", &plain()), None);
}

#[test]
fn every_mapped_name_has_the_slot_the_menu_cell_feeds() {
    // A slot that `slot_for` names must be a menu slot: the frontend clears and sets only the menu cell.
    for name in ["MainMenu.fng", "Options.fng", "Car_Select.fng", "MC_Main.fng", "Track_Select.fng"] {
        let slot = slot_for(name, &plain()).expect("a catalogue screen has a slot");
        assert!(slot.is_menu(), "{name} maps to a HUD slot");
    }
}

#[test]
fn the_main_menu_and_its_sub_menus_ask_the_camera_for_their_poses() {
    assert_eq!(pose_for("MainMenu.fng", &plain()), Some("mainmenu"));
    let career = Args { sub: Sub::Career, ..Args::default() };
    assert_eq!(pose_for("MainMenu_Sub.fng", &career), Some("career_manager"));
    let quick = Args { sub: Sub::QuickRace, ..Args::default() };
    assert_eq!(pose_for("MainMenu_Sub.fng", &quick), Some("quickracemain_mainmenu_sub"));
    assert_eq!(pose_for("MainMenu_Sub.fng", &plain()), Some("options_mainmenu_sub"));
    // The safe house menu is the career's sub menu, and a pause menu's keeps the camera where it is.
    let safehouse = Args { safehouse: true, sub: Sub::Career, ..Args::default() };
    assert_eq!(pose_for("MainMenu_Sub.fng", &safehouse), Some("career_mainmenu_sub"));
    assert_eq!(pose_for("MainMenu_Sub.fng", &Args { pause: true, ..Args::default() }), None);
}

#[test]
fn the_option_screens_have_poses_and_the_dialogs_keep_the_camera() {
    assert_eq!(pose_for("Options.fng", &plain()), Some("options_options"));
    assert_eq!(pose_for("credits.fng", &plain()), Some("options_credits"));
    assert_eq!(pose_for("Dialog.fng", &plain()), None);
    assert_eq!(pose_for("Pause_Main.fng", &plain()), None);
}

#[test]
fn the_blacklist_pages_opened_from_the_pause_menu_keep_the_world_behind_them() {
    let pause = Args { pause: true, safehouse: true, ..Args::default() };
    assert_eq!(look_for(screen::SAFE_HOUSE_RIVAL_CHALLENGE, &pause), None);
    assert_eq!(pose_for(screen::SAFE_HOUSE_RIVAL_CHALLENGE, &pause), None);
    let room = Args { safehouse: true, ..Args::default() };
    assert!(look_for(screen::SAFE_HOUSE_RIVAL_CHALLENGE, &room).is_some());
    assert!(pose_for(screen::SAFE_HOUSE_RIVAL_CHALLENGE, &room).is_some());
}

#[test]
fn the_blacklist_sheets_and_the_race_car_select_have_their_own_poses() {
    let pages = [
        (screen::SAFE_HOUSE_RACE_SHEET, "career_safehouseracesheet"),
        (screen::SAFE_HOUSE_MILESTONES, "career_safehousemilestones"),
        (screen::SAFE_HOUSE_BOUNTY, "career_safehousebounty"),
        (screen::SAFE_HOUSE_REPUTATION_OVERVIEW, "career_safehousereputationoverview"),
    ];
    let room = Args { safehouse: true, ..Args::default() };
    for (page, pose) in pages {
        assert_eq!(pose_for(page, &room), Some(pose));
        assert_eq!(pose_for(page, &Args { pause: true, ..room }), None, "{page} from the pause menu");
    }
    let custom = Args { custom: true, ..Args::default() };
    assert_eq!(pose_for(screen::CAR_SELECT, &custom), Some("quickrace_car_select"));
    assert_eq!(pose_for(screen::SHOWCASE, &custom), Some("quickrace_showcase"));
    assert_eq!(pose_for(screen::SHOWCASE, &room), Some("carlot_showcase"));
    let owned = Args { showcase_handle: Some(7), ..Args::default() };
    assert_eq!(pose_for(screen::SHOWCASE, &owned), Some("career_showcase"));
}

#[test]
fn every_pose_the_screens_ask_for_is_in_the_install() {
    let Some(dir) = std::env::var_os("NFSMW_GAME_DIR") else { return };
    let dir = game_install::GameDir::open(dir).unwrap();
    let book = nfsmw_data::frontend_camera::PoseBook::load(&dir).unwrap();
    let looks = [
        Args { showcase_handle: Some(7), ..Args::default() },
        Args { safehouse: true, ..Args::default() },
        Args { custom: true, ..Args::default() },
        Args { sub: Sub::Career, ..Args::default() },
        Args { sub: Sub::QuickRace, ..Args::default() },
        Args { sub: Sub::CustomRace, ..Args::default() },
        plain(),
    ];
    let screens = [
        screen::MAIN_MENU,
        screen::MAIN_MENU_SUB,
        screen::MC_PROFILE_MANAGER,
        screen::OPTIONS,
        screen::CONTROLS,
        screen::CREDITS,
        screen::EA_TRAX_JUKEBOX,
        screen::QUICK_RACE_BRIEF,
        screen::CHALLENGE_SERIES,
        screen::TRACK_SELECT,
        screen::TRACK_OPTIONS,
        screen::CAR_SELECT,
        screen::SHOWCASE,
        screen::SAFE_HOUSE_RIVAL_CHALLENGE,
        screen::SAFE_HOUSE_REPUTATION_OVERVIEW,
        screen::SAFE_HOUSE_RACE_SHEET,
        screen::SAFE_HOUSE_MILESTONES,
        screen::SAFE_HOUSE_BOUNTY,
    ];
    for args in looks {
        for pose in screens.iter().filter_map(|name| pose_for(name, &args)) {
            assert!(book.screen(pose).is_some(), "{pose}");
        }
    }
}
