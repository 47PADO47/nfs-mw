//! Display names for the shared English configuration tables.

use nfsmw_config::modding::catalog::{Category, Filter};
use nfsmw_config::settings::advanced;
use nfsmw_config::settings::card::Card;
use nfsmw_config::settings::quality::Quality;
use nfsmw_config::settings::setting::{Choice, Setting};
use toml::Table;

use super::{Args, Language, catalog, current, t};

fn translated(id: &str, english: &str) -> String {
    catalog::strings(current()).try_text("launcher", id, &Args::new()).unwrap_or_else(|| english.to_owned())
}

fn slug(value: &str) -> String {
    value.to_ascii_lowercase().replace(['.', '_', ' '], "-")
}

fn setting_id(setting: &Setting, field: &str) -> String {
    format!("table-setting-{}-{field}", slug(setting.key))
}

fn choice_field(value: &str) -> String {
    format!("choice-{}", slug(value))
}

pub fn words(card: Card, setting: &Setting) -> (String, String) {
    let (label, help) = card.words(setting);
    let key = match (card, setting.key) {
        (Card::Radeon, "reflex") => "radeon-",
        _ => "",
    };
    (
        translated(&setting_id(setting, &format!("{key}label")), label),
        translated(&setting_id(setting, &format!("{key}help")), help),
    )
}

pub fn needs(setting: &Setting, english: &str) -> String {
    translated(&setting_id(setting, "needs"), english)
}

pub fn choice(setting: &Setting, value: &Choice) -> String {
    translated(&setting_id(setting, &choice_field(value.value)), value.label)
}

pub fn advanced_choice(setting: &Setting, value: &Choice, took: &Table) -> String {
    if current() == Language::En {
        return advanced::label(setting, value, took);
    }
    let label = choice(setting, value);
    if !matches!((setting.key, value.value), ("upscaler", "auto") | ("upscale_quality", "by-resolution")) {
        return label;
    }
    let Some(active) = took.get(setting.key).and_then(toml::Value::as_str) else { return label };
    let name = match (setting.key, active) {
        ("upscale_quality", "native") if took.get("upscaler").and_then(toml::Value::as_str) == Some("dlss") => {
            Some("DLAA".to_owned())
        }
        ("upscaler", "off") => {
            setting.choices.iter().find(|item| item.value == "bilinear").map(|item| choice(setting, item))
        }
        _ => setting.choices.iter().find(|item| item.value == active).map(|item| choice(setting, item)),
    };
    name.map_or(label.clone(), |name| t!("settings-auto-value", label = label, name = name))
}

pub fn group(name: &str) -> String {
    translated(&format!("table-group-{}", slug(name)), name)
}

pub fn preset(key: &str, label: &str) -> String {
    translated(&format!("table-preset-{key}"), label)
}

pub fn step(label: &str) -> String {
    translated(&format!("table-step-{}", slug(label)), label)
}

pub fn rays(label: &str) -> String {
    translated(&format!("table-rays-{}", slug(label)), label)
}

pub fn quality_words(quality: &Quality) -> (String, String) {
    let id = format!("table-quality-{}", quality.name);
    (translated(&format!("{id}-label"), quality.label), translated(&format!("{id}-help"), quality.help))
}

const CATEGORIES: [Category; 10] = [
    Category::Cars,
    Category::Traffic,
    Category::Police,
    Category::World,
    Category::Textures,
    Category::Effects,
    Category::Sound,
    Category::Interface,
    Category::Gameplay,
    Category::Other,
];

fn category_id(category: Category) -> &'static str {
    match category {
        Category::Cars => "table-category-cars",
        Category::Traffic => "table-category-traffic",
        Category::Police => "table-category-police",
        Category::World => "table-category-world",
        Category::Textures => "table-category-textures",
        Category::Effects => "table-category-effects",
        Category::Sound => "table-category-sound",
        Category::Interface => "table-category-interface",
        Category::Gameplay => "table-category-gameplay",
        Category::Other => "table-category-other",
    }
}

pub fn category(category: Category) -> String {
    translated(category_id(category), category.label())
}

pub fn categories(rows: impl Iterator<Item = Category>) -> Vec<(Option<Category>, String)> {
    let mut counts = std::collections::BTreeMap::new();
    let mut total = 0;
    for row in rows {
        total += 1;
        *counts.entry(row).or_insert(0usize) += 1;
    }
    let mut out = vec![(None, t!("categories-total", count = total))];
    out.extend(CATEGORIES.into_iter().filter_map(|cat| {
        let count = *counts.get(&cat)?;
        Some((Some(cat), t!("category-count", name = category(cat), count = count)))
    }));
    out
}

fn filter_id(filter: Filter) -> &'static str {
    match filter {
        Filter::All => "table-filter-all",
        Filter::On => "table-filter-on",
        Filter::Off => "table-filter-off",
        Filter::Problems => "table-filter-problems",
        Filter::Restart => "table-filter-restart",
    }
}

pub fn filter(filter: Filter) -> String {
    translated(filter_id(filter), filter.label())
}

#[cfg(test)]
mod tests;
