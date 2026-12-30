//! The built-in launcher messages, one Fluent file per language and topic.

use std::sync::LazyLock;

use blackbox_i18n::{Catalog, Source, Strings};

use super::Language;

pub(super) const FILES: &[(Language, &str, &str)] = &[
    (Language::En, "actions.ftl", include_str!("../../i18n/en/actions.ftl")),
    (Language::En, "common.ftl", include_str!("../../i18n/en/common.ftl")),
    (Language::En, "dialogs.ftl", include_str!("../../i18n/en/dialogs.ftl")),
    (Language::En, "errors.ftl", include_str!("../../i18n/en/errors.ftl")),
    (Language::En, "files.ftl", include_str!("../../i18n/en/files.ftl")),
    (Language::En, "graphics-files.ftl", include_str!("../../i18n/en/graphics-files.ftl")),
    (Language::En, "mod-reasons.ftl", include_str!("../../i18n/en/mod-reasons.ftl")),
    (Language::En, "mods.ftl", include_str!("../../i18n/en/mods.ftl")),
    (Language::En, "settings.ftl", include_str!("../../i18n/en/settings.ftl")),
    (Language::En, "sources.ftl", include_str!("../../i18n/en/sources.ftl")),
    (Language::En, "updates.ftl", include_str!("../../i18n/en/updates.ftl")),
    (Language::Ru, "actions.ftl", include_str!("../../i18n/ru/actions.ftl")),
    (Language::Ru, "common.ftl", include_str!("../../i18n/ru/common.ftl")),
    (Language::Ru, "dialogs.ftl", include_str!("../../i18n/ru/dialogs.ftl")),
    (Language::Ru, "errors.ftl", include_str!("../../i18n/ru/errors.ftl")),
    (Language::Ru, "files.ftl", include_str!("../../i18n/ru/files.ftl")),
    (Language::Ru, "graphics-files.ftl", include_str!("../../i18n/ru/graphics-files.ftl")),
    (Language::Ru, "mod-reasons.ftl", include_str!("../../i18n/ru/mod-reasons.ftl")),
    (Language::Ru, "mod-tables.ftl", include_str!("../../i18n/ru/mod-tables.ftl")),
    (Language::Ru, "mods.ftl", include_str!("../../i18n/ru/mods.ftl")),
    (Language::Ru, "settings-tables.ftl", include_str!("../../i18n/ru/settings-tables.ftl")),
    (Language::Ru, "settings.ftl", include_str!("../../i18n/ru/settings.ftl")),
    (Language::Ru, "sources.ftl", include_str!("../../i18n/ru/sources.ftl")),
    (Language::Ru, "updates.ftl", include_str!("../../i18n/ru/updates.ftl")),
];

pub(super) fn sources() -> Vec<Source> {
    Language::ALL
        .into_iter()
        .map(|language| Source {
            namespace: "launcher".into(),
            locale: language.locale(),
            origin: "launcher".into(),
            files: FILES
                .iter()
                .filter(|(chosen, _, _)| *chosen == language)
                .map(|(_, name, text)| (name.to_string(), text.to_string()))
                .collect(),
        })
        .collect()
}

fn build(language: Language) -> Strings {
    let (catalog, problems) = Catalog::build(&sources(), false);
    for problem in problems {
        log::error!("{problem}");
    }
    Strings::new(language.locale(), Vec::new(), catalog)
}

pub(super) fn strings(language: Language) -> &'static Strings {
    static ENGLISH: LazyLock<Strings> = LazyLock::new(|| build(Language::En));
    static RUSSIAN: LazyLock<Strings> = LazyLock::new(|| build(Language::Ru));
    match language {
        Language::En => &ENGLISH,
        Language::Ru => &RUSSIAN,
    }
}

#[cfg(test)]
mod tests;
