use super::logic::Category;
use super::options::{Data, Setting, rows};
use crate::settings::{Partial, Settings, SpeedUnits};

#[test]
fn speed_units_row_is_in_player_and_cycles_both_units() {
    let mut settings = Settings::from(Partial::default());
    let mut changes = Partial::default();
    let rows = rows(Category::Player, &crate::settings::test_caps::native());
    assert!(rows.iter().any(|row| row.setting == Setting::SpeedUnits), "the speed units row is in Player");
    assert_eq!(settings.speed_units, SpeedUnits::Metric);
    assert_eq!(Setting::SpeedUnits.data(&settings), Data::Label(SpeedUnits::Metric.game_label()));
    assert!(Setting::SpeedUnits.step(&mut settings, &mut changes, true));
    assert_eq!(settings.speed_units, SpeedUnits::Imperial);
    assert_eq!(Setting::SpeedUnits.data(&settings), Data::Label(SpeedUnits::Imperial.game_label()));
    assert_eq!(changes, Partial { speed_units: Some(SpeedUnits::Imperial), ..Partial::default() });
    assert!(Setting::SpeedUnits.step(&mut settings, &mut changes, true));
    assert_eq!(settings.speed_units, SpeedUnits::Metric, "the cycle wraps back to metric");
}

/// Rows the original has keep its names, read from the game's own language file, in the Original and Custom styles.
#[test]
fn rows_of_the_original_keep_its_names() {
    use super::options::{Row, Title};
    use crate::settings::{MinimapContext, MinimapMode, UiStyle};
    let caps = crate::settings::test_caps::native();
    let titled = |rows: Vec<Row>, setting, label| {
        let row = rows.into_iter().find(|row| row.setting == setting).expect("the row is on the page");
        assert_eq!(row.title, Title::Label(label), "{setting:?}");
    };
    for (style, page) in [(UiStyle::Original, Category::Player), (UiStyle::Custom, Category::Hud)] {
        let rows = || super::options::sections::page_for(page, &caps, Vec::new(), style);
        titled(rows(), Setting::ContextMinimap(MinimapContext::FreeRoam), 0xC626_9082);
        titled(rows(), Setting::ContextMinimap(MinimapContext::Race), 0x9FA5_EC9E);
        titled(
            super::options::sections::page_for(Category::Player, &caps, Vec::new(), style),
            Setting::SpeedUnits,
            0x01E1_9173,
        );
    }
    let mut settings = Settings::from(Partial::default());
    for (mode, label) in [(MinimapMode::Fixed, 0xF755_95F2), (MinimapMode::Rotating, 0xF4B0_0E99)] {
        settings.race_map_mode = Some(mode);
        assert_eq!(Setting::ContextMinimap(MinimapContext::Race).data(&settings), Data::Label(label));
    }
}
