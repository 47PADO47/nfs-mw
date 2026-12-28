use super::*;

fn info(kind: MenuKind, value: f32) -> RowInfo {
    RowInfo { handle: 1, owner: "a.mod".into(), label: "Row".into(), kind, value, default: value, help: String::new() }
}

#[test]
fn a_toggle_shows_on_or_off_with_the_switch_control() {
    let on = describe(info(MenuKind::Toggle, 1.0));
    assert_eq!((on.control, on.data), (Control::Toggle, Data::Label(LABEL_ON)));
    assert_eq!(describe(info(MenuKind::Toggle, 0.0)).data, Data::Label(LABEL_OFF));
}

#[test]
fn a_slider_shows_where_its_value_lies_in_its_range() {
    let slider = MenuKind::Slider { min: 0.0, max: 10.0, step: 1.0 };
    assert_eq!(describe(info(slider, 2.5)).control, Control::Slider(25));
    assert_eq!(percent(5.0, 5.0, 5.0), 0, "an empty range shows the bottom");
    assert_eq!(percent(20.0, 0.0, 10.0), 100, "past the top is the top");
}

#[test]
fn a_list_shows_its_chosen_text_and_a_button_says_press() {
    let list = MenuKind::List { choices: vec!["low".into(), "high".into()] };
    assert_eq!(describe(info(list.clone(), 1.0)).data, Data::Text("high".into()));
    assert_eq!(describe(info(list, 9.0)).data, Data::Text(String::new()), "an index past the end shows nothing");
    assert_eq!(describe(info(MenuKind::Button, 0.0)).data, Data::Text("Press".into()));
}

#[test]
fn a_setting_that_is_not_a_mods_row_has_no_mod_view() {
    assert!(shown(None, Setting::Mod(1)).is_none(), "without mods there is nothing to show");
    assert!(shown(None, Setting::MasterVolume).is_none());
}

fn switch(id: &str, loaded: bool, enabled: bool) -> Switch {
    Switch { id: id.into(), title: id.into(), loaded, enabled, ..Switch::default() }
}

#[test]
fn a_switch_shows_its_mod_its_value_and_what_the_next_start_changes() {
    let on = describe_switch(&switch("a.mod", true, true));
    assert_eq!(on.label, "a.mod");
    assert_eq!((on.control, on.data), (Control::Toggle, Data::Label(LABEL_ON)));
    let unload = describe_switch(&switch("a.mod", true, false));
    assert_eq!(unload.label, "a.mod (restart to unload)");
    assert_eq!(unload.data, Data::Label(LABEL_OFF));
    let load = describe_switch(&switch("b.mod", false, true));
    assert_eq!(load.label, "b.mod (restart to load)");
    assert_eq!(describe_switch(&switch("c.mod", false, false)).label, "c.mod", "refused and still off needs no note");
}

#[test]
fn a_mod_the_game_left_out_says_why() {
    let mut left_out = switch("a.mod", false, true);
    left_out.reason = Some("needs Another Game".into());
    assert_eq!(describe_switch(&left_out).label, "a.mod (needs Another Game)");
}

#[test]
fn the_rows_of_a_mod_stand_under_its_switch() {
    let of = |handle, owner: &str| RowInfo { handle, owner: owner.into(), ..info(MenuKind::Toggle, 0.0) };
    let ids = ["a.mod".to_owned(), "b.mod".to_owned()];
    let rows = under_their_mods(&ids, &[of(1, "b.mod"), of(2, "gone"), of(3, "a.mod"), of(4, "b.mod")]);
    let settings: Vec<Setting> = rows.into_iter().map(|row| row.setting).collect();
    let (switch, row) = (Setting::ModManaged, Setting::Mod);
    assert_eq!(settings, [switch(0), row(3), switch(1), row(1), row(4), row(2)]);
}

#[test]
fn without_mods_there_are_no_switches_to_show_or_change() {
    assert!(rows(None).is_empty());
    assert!(shown(None, Setting::ModManaged(0)).is_none());
    change(None, Setting::ModManaged(0), true);
}

#[test]
fn the_ui_theme_row_is_offered_only_when_a_mod_registered_a_theme() {
    let row = theme_row(true).expect("a mod theme is registered, so the choice is offered");
    assert_eq!(row.setting, Setting::ModTheme);
    assert!(theme_row(false).is_none(), "no mod theme, no choice");
}

#[test]
fn the_ui_theme_row_shows_the_chosen_theme_or_the_built_in_style() {
    let built_in = describe_theme(None);
    assert_eq!(built_in.label, "UI theme");
    assert_eq!((built_in.control, built_in.data), (Control::Toggle, Data::Text("Built-in style".into())));
    assert_eq!(describe_theme(Some("Night drive".into())).data, Data::Text("Night drive".into()));
}

#[test]
fn without_mods_there_is_no_ui_theme_row_to_show_or_change() {
    assert!(shown(None, Setting::ModTheme).is_none());
    change(None, Setting::ModTheme, true);
}

#[test]
fn without_mods_the_gameplay_page_gets_no_extra_rows() {
    assert!(gameplay_rows(None).is_empty(), "the page is as it was without mods");
    assert!(shown(None, Setting::GameplayOption(0)).is_none());
    change(None, Setting::GameplayOption(0), true);
}

#[test]
fn the_options_of_the_model_are_grouped_by_the_section_each_declared() {
    let options = vec![
        (1, String::new()),
        (4, "NFS: Most Wanted (2012)".to_owned()),
        (5, "Elsewhere".to_owned()),
        (6, "NFS: Most Wanted (2012)".to_owned()),
    ];
    assert_eq!(section_titles(&options), ["NFS: Most Wanted (2012)", "Elsewhere"], "each title once, in order");
    let rows = sectioned(options);
    let sections: Vec<&str> = rows.iter().map(|row| row.section.as_str()).collect();
    assert_eq!(sections, ["", "NFS: Most Wanted (2012)", "Elsewhere", "NFS: Most Wanted (2012)"]);
    let headings: Vec<Setting> = rows.iter().map(|row| row.heading.setting).collect();
    assert_eq!(headings[1], Setting::ModHeading(0));
    assert_eq!(headings[2], Setting::ModHeading(1));
    assert_eq!(headings[3], Setting::ModHeading(0), "the same title is the same heading");
    assert_eq!(rows[1].row.setting, Setting::GameplayOption(4));
}

#[test]
fn options_that_name_no_section_have_no_title_to_show() {
    let rows = sectioned(vec![(2, String::new()), (3, String::new())]);
    assert!(rows.iter().all(|row| row.section.is_empty()), "they join the default section");
    assert!(section_titles(&[(2, String::new())]).is_empty());
    assert!(shown(None, Setting::ModHeading(0)).is_none());
}

#[test]
fn without_mods_the_video_page_gets_no_grading_rows() {
    assert!(video_rows(None).is_empty(), "the page is as it was without mods");
}

#[test]
fn readable_mod_title_keeps_the_restart_hint() {
    let mut row = switch("pack.name", true, false);
    row.title = "Readable title".into();
    assert_eq!(describe_switch(&row).label, "Readable title (restart to unload)");
    assert_eq!(row.id, "pack.name");
}
