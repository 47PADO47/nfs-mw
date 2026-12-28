use super::{Palette, Part};

pub(super) fn family_page(family: &str) -> &str {
    match family {
        "GLOSS" | "METAL" | "PEARL" => family,
        _ => "CUSTOM",
    }
}

pub(super) fn page_for(catalog: &nfsmw_data::car::customization::Catalog, hash: u32) -> Option<&str> {
    if let Some(&(_, brand)) = catalog.paint_swatch_order.get(&hash) {
        return match brand {
            0x02da_ab07 => Some("GLOSS"),
            0x0343_7a52 => Some("METAL"),
            0x0379_7533 => Some("CUSTOM"),
            _ => None,
        };
    }
    catalog.paint_families.get(&hash).map(|name| family_page(name))
}

impl Palette {
    pub(super) fn sort_swatches(&mut self, catalog: &nfsmw_data::car::customization::Catalog, category: Part) {
        self.colors.sort_by_key(|swatch| {
            swatch
                .hash
                .or(catalog.stock[category as usize])
                .and_then(|hash| catalog.paint_swatch_order.get(&hash))
                .map_or(usize::MAX, |entry| entry.0)
        });
    }

    pub(super) fn family_label(&self) -> String {
        self.finish_label(self.family, &self.handle.model())
    }

    /// The name of the finish `at`. Rims have one finish of their own.
    pub(super) fn finish_label(&self, at: usize, model: &crate::garage::Model) -> String {
        if self.color() == 1 {
            return crate::ui::Text::Game(0xb310_0a3e).resolve().unwrap_or_else(|| "Powder Coat".into());
        }
        let family = &self.families[at];
        if family == "CUSTOM" {
            return crate::i18n::text("options-custom", &crate::i18n::Args::new());
        }
        let label = (self.color() == 0 && matches!(family.as_str(), "GLOSS" | "METAL" | "PEARL"))
            .then(|| {
                let catalog = model.selected()?.parts.as_ref()?;
                let choice = catalog.choices[Part::Paint as usize]
                    .iter()
                    .find(|choice| catalog.paint_families.get(&choice.hash) == Some(family))?;
                let (label, _) = catalog.paint_names.get(&choice.hash)?;
                crate::ui::Text::Game(*label).resolve()
            })
            .flatten();
        label.unwrap_or_else(|| family.clone())
    }
}

use nfsmw_data::car::{customization::Catalog, finishes::Finish};

fn donor(catalog: &Catalog, finish: Finish, rgb: [u8; 3]) -> Option<(usize, u32)> {
    let prefix = match finish {
        Finish::Chrome => "CHROME",
        Finish::Pearl => "PEARL",
        Finish::Matte | Finish::Satin => "MATTE",
        _ => return None,
    };
    catalog.choices[Part::Paint as usize]
        .iter()
        .enumerate()
        .filter(|(_, c)| catalog.paint_families.get(&c.hash).is_some_and(|s| s.starts_with(prefix)))
        .min_by_key(|(_, c)| {
            let other = catalog.colors.get(&c.hash).copied().unwrap_or_default();
            rgb.into_iter().zip(other).map(|(a, b)| u32::from(a.abs_diff(b)).pow(2)).sum::<u32>()
        })
        .map(|(i, c)| (i + 1, c.hash))
}

pub(super) fn expand(catalog: &Catalog, families: &mut Vec<String>) {
    if !families.iter().any(|name| name == "GLOSS") {
        return;
    }
    for finish in Finish::EXTRA {
        if donor(catalog, finish, [0; 3]).is_some() && !families.iter().any(|name| name == finish.label()) {
            families.push(finish.label().into());
        }
    }
}

impl Palette {
    pub(super) fn extra_finish(&self) -> Option<Finish> {
        if self.color() != 0 || !crate::modding::finish_lab() {
            return None;
        }
        Finish::EXTRA.into_iter().find(|f| f.label() == self.families[self.family])
    }

    pub(super) fn apply_finish(&mut self, catalog: &Catalog, rgb: Option<[u8; 3]>) -> bool {
        let Some(finish) = self.extra_finish() else {
            return false;
        };
        for s in &mut self.colors {
            if let Some((option, hash)) = donor(catalog, finish, s.rgb) {
                s.hash = Some(hash);
                s.option = option;
            }
        }
        self.picked = self.colors.iter().position(|s| Some(s.rgb) == rgb).unwrap_or_default();
        true
    }
}

use super::{Cx, Page};
impl Palette {
    pub(super) fn change_finish(&mut self, cx: &mut Cx, by: isize) {
        if self.color() == 1 {
            return;
        }
        if matches!(self.page, Page::Paint { color: 2..=4, .. } | Page::GaugeColors { .. }) {
            self.cursors[self.channel] = self.picked;
            self.channel = (self.channel as isize + by).rem_euclid(self.channels as isize) as usize;
            self.rebuild(cx);
            self.picked = self.cursors[self.channel].min(self.colors.len().saturating_sub(1));
            if let Some(layers) = &mut self.layers {
                layers.select(cx, layers.first() + self.channel);
            }
            self.refresh(cx);
            return;
        }
        let next = (self.family as isize + by).rem_euclid(self.families.len() as isize) as usize;
        let previous = self.colors.get(self.picked).map(|s| s.rgb);
        self.family_cursors[self.family] = self.picked;
        self.family = next;
        self.rebuild(cx);
        self.picked = self
            .colors
            .iter()
            .position(|s| crate::modding::finish_lab() && Some(s.rgb) == previous && self.families[next] != "CUSTOM")
            .unwrap_or_else(|| self.family_cursors[next].min(self.colors.len().saturating_sub(1)));
        self.choose(cx, self.picked);
    }
}
