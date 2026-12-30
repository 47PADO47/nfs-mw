use std::collections::BTreeSet;

use nfsmw_config::settings::{
    basics::SETTINGS,
    quality::{PRESETS, QUALITIES, RAYS, STEPS},
};

use super::*;

#[test]
fn russian_table_messages_match_the_shared_tables() {
    let mut expected = BTreeSet::new();
    for setting in SETTINGS.iter().chain(advanced::settings()) {
        expected.insert(setting_id(setting, "label"));
        if !setting.help.is_empty() {
            expected.insert(setting_id(setting, "help"));
        }
        if setting.needs.is_some_and(|needs| !needs.told.is_empty()) {
            expected.insert(setting_id(setting, "needs"));
        }
        for choice in setting.choices {
            expected.insert(setting_id(setting, &choice_field(choice.value)));
        }
        if Card::Radeon.words(setting) != (setting.label, setting.help) {
            expected.insert(setting_id(setting, "radeon-label"));
            expected.insert(setting_id(setting, "radeon-help"));
        }
    }
    expected.extend(advanced::GROUPS.iter().map(|group| format!("table-group-{}", slug(group.name))));
    expected.extend(PRESETS.map(|(key, _)| format!("table-preset-{key}")));
    expected.extend(STEPS.map(|label| format!("table-step-{}", slug(label))));
    expected.extend(RAYS.map(|label| format!("table-rays-{}", slug(label))));
    for quality in QUALITIES {
        expected.insert(format!("table-quality-{}-label", quality.name));
        expected.insert(format!("table-quality-{}-help", quality.name));
    }
    expected.extend(CATEGORIES.map(|category| category_id(category).to_owned()));
    expected.extend(Filter::ALL.map(|filter| filter_id(filter).to_owned()));

    let russian = catalog::strings(Language::Ru);
    for id in &expected {
        assert!(russian.catalog().has("launcher", id, russian.locale()), "missing {id}");
    }
    let actual: BTreeSet<_> = catalog::FILES
        .iter()
        .filter(|(language, _, _)| *language == Language::Ru)
        .flat_map(|(_, _, text)| text.lines())
        .filter(|line| line.starts_with("table-"))
        .filter_map(|line| line.split_once('='))
        .map(|(key, _)| key.trim().to_owned())
        .collect();
    assert_eq!(actual.difference(&expected).collect::<Vec<_>>(), Vec::<&String>::new(), "orphaned table ids");
}
