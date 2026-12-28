//! `post_bloom` of older settings files: a second, simpler bloom that is gone (docs/bloom-flare.md).

use toml::{Table, Value};

use super::graphics_preset::{BLOOM, GraphicsPreset};

/// Take the old key out of the settings in `table`. The presets that had it on have the bloom there is now, so a file
/// with one of them gets that; anywhere else the key says nothing any more.
pub(super) fn upgrade(table: &mut Table) {
    let Some(old) = table.remove("post_bloom") else { return };
    let was_on = old.as_str().is_some_and(|strength| strength != "off");
    let preset = table.get("graphics_preset").and_then(Value::as_str).and_then(|name| name.parse().ok());
    if !was_on || !preset.is_some_and(GraphicsPreset::has_bloom) {
        return;
    }
    // Without a table of its own the appearance comes from the preset, which has the bloom already.
    let Some(appearance) = table.get_mut("appearance").and_then(Value::as_table_mut) else { return };
    let optics = appearance.entry("optics").or_insert_with(|| Table::new().into());
    if let Some(optics) = optics.as_table_mut()
        && !optics.get("physical_bloom").and_then(Value::as_float).is_some_and(|strength| strength > 0.0)
    {
        optics.insert("physical_bloom".into(), f64::from(BLOOM).into());
    }
}

#[cfg(test)]
mod tests {
    use crate::settings::{GraphicsPreset, Partial, Settings, file, post_effects, write};

    fn load(text: &str) -> Settings {
        Settings::from(file::parse(text, "test"))
    }

    fn bloom(text: &str) -> f32 {
        post_effects(&load(text)).physical_bloom
    }

    #[test]
    fn the_old_key_says_nothing_and_goes_with_the_next_save() {
        for value in ["'off'", "'low'", "'high'", "3"] {
            let text = format!("post_bloom = {value}\npost_aa = 'fxaa'\n");
            assert_eq!(file::parse(&text, "test"), file::parse("post_aa = 'fxaa'", "test"), "{value}");
            assert_eq!(bloom(&text), 0.0);
            let saved = write::merge(&text, &Partial { vsync: Some(false), ..Partial::default() }).unwrap();
            assert_eq!(saved.parse::<toml::Table>().unwrap().len(), 2, "{saved}");
        }
    }

    #[test]
    fn a_preset_that_had_it_on_keeps_a_bloom_also_after_a_save() {
        for appearance in ["", "[appearance]\nvignette = 0.2\n", "[appearance.optics]\nphysical_bloom = 0.0\n"] {
            let text = format!("graphics_preset = 'high'\npost_bloom = 'low'\n{appearance}");
            let saved = write::merge(&text, &Partial { vsync: Some(false), ..Partial::default() }).unwrap();
            assert!(!saved.contains("post_bloom"));
            for text in [&text, &saved] {
                assert_eq!((load(text).graphics_preset, bloom(text)), (GraphicsPreset::High, 0.3), "{text}");
            }
        }
        let own = "graphics_preset = 'high'\npost_bloom = 'low'\n[appearance.optics]\nphysical_bloom = 0.5\n";
        assert_eq!(bloom(own), 0.5, "a strength of one's own stays");
        assert_eq!(bloom("graphics_preset = 'medium'\npost_bloom = 'low'\n[appearance]\nvignette = 0.2\n"), 0.0);
    }
}
