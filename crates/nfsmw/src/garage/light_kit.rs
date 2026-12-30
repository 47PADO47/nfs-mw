//! Optional accessory lighting. A content mod supplies one catalog for all cars.
//! Choices use the same persistent slots, quote and cart as vehicle components.
use super::options::{Choice, Slot, Store, Value};
use anyhow::{Result, ensure};
use nfsmw_data::car::customization::Selection;
use serde::Deserialize;
use std::sync::OnceLock;

mod emit;
mod tubes;
pub(crate) use emit::Mount;
pub(crate) use tubes::{Lamp, fit};

#[derive(Debug, Deserialize)]
pub(crate) struct Catalog {
    pub name: String,
    types: Vec<Entry<Program>>,
    colors: Vec<Entry<Swatch>>,
    brightness: Vec<Entry<Power>>,
    placement: Vec<Entry<Layout>>,
    /// What the lamps under the car look like. A catalog without it has tubes and no choice.
    #[serde(default)]
    styles: Vec<Entry<Style>>,
}

#[derive(Debug, Deserialize)]
struct Entry<T> {
    id: String,
    name: String,
    #[serde(flatten)]
    data: T,
}

#[derive(Debug, Deserialize)]
struct Program {
    effect: Effect,
    #[serde(default)]
    period: Option<f32>,
    price: u32,
}
#[derive(Clone, Copy, Debug, Deserialize, PartialEq)]
#[serde(rename_all = "lowercase")]
enum Effect {
    Off,
    Steady,
    Pulse,
    Breathe,
    Scan,
    Fade,
    Cycle,
    Chase,
}
#[derive(Debug, Deserialize)]
struct Swatch {
    rgb: [u8; 3],
    fade: [u8; 3],
}
#[derive(Debug, Deserialize)]
struct Power {
    gain: f32,
}
#[derive(Debug, Deserialize)]
struct Layout {
    strips: Vec<Strip>,
}
#[derive(Debug, Deserialize)]
struct Style {
    look: Look,
}
#[derive(Debug, Default, Clone, Copy, PartialEq, Deserialize)]
#[serde(rename_all = "lowercase")]
enum Look {
    #[default]
    Tube,
    Led,
}
#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
#[serde(rename_all = "lowercase")]
enum Strip {
    Sides,
    Front,
    Rear,
}

static CATALOG: OnceLock<Catalog> = OnceLock::new();
const TYPE: &str = "light_type";
pub(crate) const COLOR: &str = "light_color";
/// The front and rear lamps' own color, one of the same swatches. Without it they follow the sides.
pub(crate) const ENDS: &str = "light_color_ends";
const STYLE: &str = "light_style";
const POWER: &str = "light_brightness";
const LAYOUT: &str = "light_placement";

pub(crate) fn active() -> Option<&'static Catalog> {
    #[cfg(test)]
    if let Some(kit) = TEST_KIT.get() {
        return kit;
    }
    CATALOG.get()
}

pub(crate) fn register(mods: &[crate::modding::content::ModDir]) {
    for entry in mods.iter().rev() {
        let path = entry.dir.join("light-kit.toml");
        if !path.is_file() {
            continue;
        }
        match std::fs::read_to_string(path).map_err(anyhow::Error::from).and_then(|s| Catalog::parse(&s)) {
            Ok(kit) => {
                log::info!("{} supplies the garage light kit {}", entry.id, kit.name);
                let _ = CATALOG.set(kit);
                return;
            }
            Err(error) => log::warn!("{}: ignoring light-kit.toml: {error:#}", entry.id),
        }
    }
}

fn check<T>(entries: &[Entry<T>]) -> Result<()> {
    ensure!((2..=32).contains(&entries.len()), "expected 2 to 32 choices");
    for (at, entry) in entries.iter().enumerate() {
        ensure!(!entry.name.trim().is_empty() && !entry.id.is_empty(), "empty name or id");
        ensure!(entry.id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_'), "invalid id {}", entry.id);
        ensure!(!entries[..at].iter().any(|e| e.id == entry.id), "duplicate id {}", entry.id);
    }
    Ok(())
}

fn current<T>(list: &[Entry<T>], parts: &Selection, key: &str) -> usize {
    parts.slots.get(key).and_then(|id| list.iter().position(|v| v.id == *id)).unwrap_or(0)
}

impl Catalog {
    fn parse(text: &str) -> Result<Self> {
        let kit: Self = toml::from_str(text)?;
        ensure!(!kit.name.trim().is_empty(), "missing category name");
        check(&kit.types)?;
        check(&kit.colors)?;
        check(&kit.brightness)?;
        check(&kit.placement)?;
        if !kit.styles.is_empty() {
            check(&kit.styles)?;
        }
        for (i, t) in kit.types.iter().enumerate() {
            ensure!((i == 0) == (t.data.effect == Effect::Off), "first type must be the only Off choice");
            ensure!(t.data.price <= 100_000 && (i != 0 || t.data.price == 0), "invalid price");
            if t.data.period.is_some() || !matches!(t.data.effect, Effect::Off | Effect::Steady) {
                ensure!(t.data.period.is_some_and(|p| (0.6..=60.0).contains(&p)), "invalid cycle time");
            }
        }
        ensure!(kit.brightness.iter().all(|p| (0.1..=3.0).contains(&p.data.gain)), "invalid brightness");
        ensure!(kit.placement.iter().all(|l| !l.data.strips.is_empty()), "empty layout");
        Ok(kit)
    }

    /// Lighting changes never require a new set of meshes or materials.
    pub fn same_geometry(&self, before: &Selection, after: &Selection) -> bool {
        let mut old = before.clone();
        let mut new = after.clone();
        for key in [TYPE, COLOR, ENDS, POWER, LAYOUT, STYLE] {
            old.slots.remove(key);
            new.slots.remove(key);
        }
        old == new
    }

    pub fn swatch(&self, at: usize) -> Option<[u8; 3]> {
        self.colors.get(at).map(|c| c.data.rgb)
    }

    pub fn accepts(&self, key: &str, id: &str) -> bool {
        match key {
            TYPE => self.types.iter().any(|v| v.id == id),
            COLOR | ENDS => self.colors.iter().any(|v| v.id == id),
            POWER => self.brightness.iter().any(|v| v.id == id),
            LAYOUT => self.placement.iter().any(|v| v.id == id),
            STYLE => self.styles.iter().any(|v| v.id == id),
            _ => false,
        }
    }

    pub fn slots(&self, parts: &Selection) -> Vec<Slot> {
        let mut ends = self.slot(parts, ENDS, "Front and Rear Color", &self.colors, |_| 0);
        for (choice, color) in ends.choices.iter_mut().zip(&self.colors) {
            choice.value = Value::Component(color.id.clone());
        }
        let same = Choice {
            id: "same".into(),
            label: "Same as Sides".into(),
            price: Some(0),
            tier: 0,
            blocked: None,
            value: Value::Stock,
        };
        ends.choices.insert(0, same);
        ends.current = self.ends_color(parts).map_or(0, |at| at + 1);
        let mut slots = vec![
            self.slot(parts, TYPE, "Type", &self.types, |p| p.price),
            self.slot(parts, COLOR, "Color", &self.colors, |_| 0),
            ends,
            self.slot(parts, POWER, "Brightness", &self.brightness, |_| 0),
            self.slot(parts, LAYOUT, "Placement", &self.placement, |_| 0),
        ];
        if !self.styles.is_empty() {
            slots.push(self.slot(parts, STYLE, "Style", &self.styles, |_| 0));
        }
        slots
    }

    fn ends_color(&self, parts: &Selection) -> Option<usize> {
        parts.slots.get(ENDS).and_then(|id| self.colors.iter().position(|c| c.id == *id))
    }

    fn slot<T>(
        &self,
        parts: &Selection,
        key: &str,
        label: &str,
        entries: &[Entry<T>],
        price: impl Fn(&T) -> u32,
    ) -> Slot {
        let choices = entries
            .iter()
            .enumerate()
            .map(|(i, e)| Choice {
                id: e.id.clone(),
                label: e.name.clone(),
                price: Some(price(&e.data)),
                tier: 0,
                blocked: None,
                value: match i {
                    0 if key == TYPE => Value::Empty,
                    0 => Value::Stock,
                    _ => Value::Component(e.id.clone()),
                },
            })
            .collect();
        Slot {
            id: key.into(),
            label: format!("{} {label}", self.name),
            group: "light_kit".into(),
            components: true,
            store: Store::Session,
            current: current(entries, parts, key),
            choices,
            junkman: None,
        }
    }
}

#[cfg(test)]
thread_local! { static TEST_KIT: std::cell::Cell<Option<Option<&'static Catalog>>> = const { std::cell::Cell::new(None) }; }
#[cfg(test)]
pub(crate) fn test_catalog(on: bool) {
    static KIT: OnceLock<Catalog> = OnceLock::new();
    TEST_KIT.set(Some(on.then(|| {
        KIT.get_or_init(|| Catalog::parse(include_str!("../../../../mods/underglow/light-kit.toml")).unwrap())
    })));
}
#[cfg(test)]
mod tests;
