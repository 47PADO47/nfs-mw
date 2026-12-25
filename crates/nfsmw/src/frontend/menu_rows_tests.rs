//! The icon rows of the career-parity menus: which icons each menu lists and what the pause menu names. No game data is needed.

#[test]
fn the_quick_race_menu_lists_quick_play_custom_race_and_split_screen() {
    use super::icon_items::{Id, icons};
    use super::icon_menu::Kind;
    let list = icons(Kind::QuickRace);
    let ids: Vec<_> = list.iter().map(|i| (i.id, i.enabled)).collect();
    assert_eq!(ids, [(Id::QuickPlay, true), (Id::CustomRace, true), (Id::SplitScreen, true)]);
}

#[test]
fn the_alias_manager_lists_create_load_save_delete() {
    use super::icon_items::{Id, icons};
    use super::icon_menu::Kind;
    let ids: Vec<_> = icons(Kind::AliasManager).iter().map(|i| i.id).collect();
    assert_eq!(ids, [Id::AliasCreate, Id::AliasLoad, Id::AliasSave, Id::AliasDelete]);
}

#[test]
fn the_pause_menu_in_a_race_offers_resume_race_and_restart_and_names_its_quit() {
    use super::icon_items::{Id, pause_icons};
    use super::logic::{PauseCtx, QuitTo};
    let free = pause_icons(PauseCtx::default());
    assert_eq!(free.iter().map(|i| i.id).collect::<Vec<_>>(), [Id::Resume, Id::Options, Id::Quit(QuitTo::Main)]);
    let race = pause_icons(PauseCtx {
        race: true,
        quit: QuitTo::QuickRace,
        coop: false,
        coop_locked: false,
        blacklist: None,
        tuning: None,
        ..PauseCtx::default()
    });
    assert_eq!(
        race.iter().map(|i| i.id).collect::<Vec<_>>(),
        [Id::ResumeRace, Id::RestartRace, Id::Options, Id::Quit(QuitTo::QuickRace)]
    );
    assert_eq!(race[0].name, 0xDED3_57E7, "Resume Race");
    assert_eq!(race[3].name, 0x4349_998B, "Quit to Quick Race Menu");
    let career = pause_icons(PauseCtx {
        race: true,
        quit: QuitTo::Career,
        coop: false,
        coop_locked: false,
        blacklist: None,
        tuning: None,
        ..PauseCtx::default()
    });
    assert_eq!(career[3].name, 0x690E_9B7C, "Quit to Career Main Menu");
}

#[test]
fn the_pause_menu_lists_the_blacklist_only_when_the_career_offers_it() {
    use super::icon_items::{Id, pause_icons};
    use super::logic::{PauseCtx, QuitTo};
    let ids = |ctx: PauseCtx| pause_icons(ctx).iter().map(|i| i.id).collect::<Vec<_>>();
    assert!(!ids(PauseCtx::default()).contains(&Id::SafeHouseBlacklist(12)));
    let career = ids(PauseCtx { blacklist: Some(12), quit: QuitTo::Career, ..PauseCtx::default() });
    assert_eq!(career, [Id::Resume, Id::SafeHouseBlacklist(12), Id::Options, Id::Quit(QuitTo::Career)]);
}

#[test]
fn a_career_race_can_be_left_for_the_safe_house_or_free_roam() {
    use super::icon_items::{Id, pause_icons};
    use super::logic::{PauseCtx, QuitTo};
    let ctx = PauseCtx {
        race: true,
        free_roam: true,
        safe_house: Some(true),
        quit: QuitTo::Career,
        tuning: Some(true),
        ..PauseCtx::default()
    };
    let icons = pause_icons(ctx);
    assert_eq!(
        icons.iter().map(|i| i.id).collect::<Vec<_>>(),
        [
            Id::ResumeRace,
            Id::RestartRace,
            Id::JumpToSafeHouse,
            Id::QuitRaceToFreeRoam,
            Id::Options,
            Id::PerformanceTuning,
            Id::Quit(QuitTo::Career)
        ]
    );
    assert_eq!((icons[3].texture, icons[3].name), (0x56FF_BD2C, 0x9DC5_99B0), "Quit to Free Roam");
}

#[test]
fn the_restart_menu_after_a_bust_offers_only_restart_and_the_ways_out() {
    use super::icon_items::{Id, pause_icons};
    use super::logic::{PauseCtx, QuitTo};
    let ids = |ctx: PauseCtx| pause_icons(ctx).iter().map(|i| i.id).collect::<Vec<_>>();
    let busted = PauseCtx { race: true, busted: true, tuning: Some(true), ..PauseCtx::default() };
    let career = PauseCtx { free_roam: true, safe_house: Some(true), quit: QuitTo::Career, ..busted };
    assert_eq!(ids(career), [Id::RestartRace, Id::JumpToSafeHouse, Id::QuitRaceToFreeRoam]);
    // The prologue and the final pursuit have no safe house and no free roam to go back to.
    let prologue = PauseCtx { quit: QuitTo::Career, ..busted };
    assert_eq!(ids(prologue), [Id::RestartRace, Id::Quit(QuitTo::Career)]);
    let quick = PauseCtx { quit: QuitTo::QuickRace, ..busted };
    assert_eq!(ids(quick), [Id::RestartRace, Id::Quit(QuitTo::QuickRace)]);
}
