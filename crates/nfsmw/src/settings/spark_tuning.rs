//! Live Enhanced collision controls. All values are percentages.
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct SparkTuning {
    pub impact: u16,
    pub scrape: u16,
    pub length: u16,
    pub brightness: u16,
    pub light: u16,
}

impl Default for SparkTuning {
    fn default() -> Self {
        Self { impact: 100, scrape: 100, length: 100, brightness: 100, light: 100 }
    }
}

impl SparkTuning {
    pub fn validate(self) -> anyhow::Result<()> {
        anyhow::ensure!(
            [self.impact, self.scrape, self.length, self.brightness, self.light].into_iter().all(|v| v <= 200),
            "Spark setting exceeds 200%"
        );
        Ok(())
    }
    // Keep the same multipliers for physical contacts and scripted emitters.
    pub fn scale(value: u16) -> f32 {
        f32::from(value.min(200)) * 0.02
    }

    pub fn length_scale(self) -> f32 {
        f32::from(self.length.min(200)) * 0.0105
    }

    pub(super) fn to_value(self) -> anyhow::Result<toml::Value> {
        self.validate()?;
        let mut table = toml::Table::try_from(self)?;
        table.insert("version".into(), toml::Value::Integer(2));
        Ok(toml::Value::Table(table))
    }
}

pub(super) fn parse(value: &toml::Value) -> Option<SparkTuning> {
    let mut table = value.as_table()?.clone();
    let version = table.remove("version");
    let mut t = toml::Value::Table(table).try_into::<SparkTuning>().ok()?;
    t.validate().ok()?;
    match version {
        Some(toml::Value::Integer(2)) => Some(t),
        None => {
            // Legacy tables used 100 for omitted values. Round to the nearest slider step.
            for v in [&mut t.impact, &mut t.scrape, &mut t.brightness, &mut t.light] {
                *v = v.div_ceil(2);
            }
            t.length = (t.length * 100 + 52) / 105;
            Some(t)
        }
        _ => None,
    }
}

#[test]
fn spark_tuning_round_trips_partial_tables_and_rejects_bad_input() {
    let a = super::file::parse("[spark_tuning]\nversion=2\nimpact=166\nlight=0", "test").spark_tuning.unwrap();
    assert_eq!(a, SparkTuning { impact: 166, light: 0, ..Default::default() });
    let partial = super::Partial { spark_tuning: Some(a), ..Default::default() };
    let saved = super::write::merge("spark_style = 'enhanced'", &partial).unwrap();
    let settings = super::Settings::from(super::file::parse(&saved, "round trip"));
    assert_eq!(super::WorldTuning::from(&settings).spark_tuning, a);
    assert_eq!(settings.spark_style, super::SparkStyle::Enhanced);
    assert!(super::file::parse("[spark_tuning]\nscrape=201", "test").spark_tuning.is_none());
}

#[test]
fn legacy_sparks_match_reset_and_do_not_rescale_after_saving() {
    let old = "[spark_tuning]\nimpact=200\nscrape=200\nlength=105\nbrightness=200\nlight=200";
    let p = super::file::parse(old, "legacy");
    let t = p.spark_tuning.unwrap();
    assert_eq!(t, SparkTuning::default());
    assert_eq!(t.length_scale(), 1.05);
    for v in [t.impact, t.scrape, t.brightness, t.light] {
        assert_eq!(SparkTuning::scale(v), 2.0);
    }
    let saved = super::write::merge(old, &p).unwrap();
    assert_eq!(super::file::parse(&saved, "saved").spark_tuning, Some(t));
    let partial = super::file::parse("[spark_tuning]\nimpact=0", "legacy");
    assert_eq!(
        partial.spark_tuning,
        Some(SparkTuning { impact: 0, scrape: 50, length: 95, brightness: 50, light: 50 })
    );
    assert!(super::file::parse("[spark_tuning]\nversion=3", "future").spark_tuning.is_none());
}
