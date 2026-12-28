//! Saved choices against the parts installed now. Rules: docs/specs/garage-records.md, "Parts that are no longer installed".

use anyhow::{Result, ensure};

use super::{Catalog, Category, DecalZone, Selection};

impl Catalog {
    pub(super) fn takes_rim_paint(&self, selection: &Selection) -> bool {
        self.custom_rim_paint
            || selection.parts[Category::Wheels as usize].is_some_and(|wheel| self.paintable_wheels.contains(&wheel))
    }

    pub(super) fn validate_decal(&self, body: Option<u32>, zone: DecalZone, position: usize, hash: u32) -> Result<()> {
        let options = &self.decals[zone as usize];
        let body = body.or(self.stock[Category::Body as usize]);
        ensure!(options.supports(body, hash), "{} bitmap is unavailable for this body kit", zone.label());
        if matches!(zone, DecalZone::LeftDoor | DecalZone::RightDoor) && position >= 6 {
            let number = position - 6;
            let supported = body
                .and_then(|hash| options.body_number_positions.get(&hash))
                .copied()
                .unwrap_or(options.number_positions);
            ensure!(supported[number], "{} number position is unavailable", zone.label());
            ensure!(self.number_choices[number].iter().any(|p| p.hash == hash), "Door number is unavailable");
            return Ok(());
        }
        let positions = body.and_then(|hash| options.body_positions.get(&hash)).copied().unwrap_or(options.positions);
        ensure!(position < positions, "{} decal position is unavailable", zone.label());
        ensure!(options.choices.iter().any(|p| p.hash == hash), "{} decal is unavailable", zone.label());
        Ok(())
    }

    /// Puts each choice this car can no longer have back to stock and keeps all the others, so the result passes
    /// [`Catalog::validate`]. Returns what was dropped, for the log and the player.
    pub fn drop_unavailable(&self, selection: &mut Selection) -> Vec<String> {
        let mut dropped = Vec::new();
        for category in Category::ALL {
            let Some(hash) = selection.parts[category as usize] else { continue };
            if self.choices[category as usize].iter().any(|choice| choice.hash == hash) {
                continue;
            }
            selection.parts[category as usize] = None;
            dropped.push(format!("{} {hash:#010x}", category.label()));
        }
        if !self.takes_rim_paint(selection) {
            selection.rim_color = None;
            selection.parts[Category::RimPaint as usize] = None;
        }
        for (index, part) in selection.vinyl_color_parts.iter_mut().enumerate() {
            // The colour itself stays: only the installed part it was picked from is gone.
            if self.validate_palette_color(index, *part, selection.vinyl_colors[index]).is_err() {
                *part = None;
            }
        }
        let body = selection.parts[Category::Body as usize];
        for zone in DecalZone::ALL {
            for (position, decal) in selection.decals[zone as usize].iter_mut().enumerate() {
                let Some(hash) = *decal else { continue };
                if let Err(error) = self.validate_decal(body, zone, position, hash) {
                    *decal = None;
                    dropped.push(format!("decal {hash:#010x} ({error})"));
                }
            }
        }
        dropped
    }
}

impl Selection {
    /// Takes over the choices of `saved` that [`Catalog::drop_unavailable`] left out of `fitted`, unless the player has
    /// put something else in their place since. The result is for storing only: it names parts that are not installed.
    pub fn keep_dropped(&mut self, saved: &Self, fitted: &Self) {
        let same = |category: Category, now: &Self| now.parts[category as usize] == fitted.parts[category as usize];
        let (same_body, same_wheels) = (same(Category::Body, self), same(Category::Wheels, self));
        for category in Category::ALL {
            // Rim paint belongs to the rims it was bought for.
            if category == Category::RimPaint && !same_wheels {
                continue;
            }
            let index = category as usize;
            if fitted.parts[index].is_none() {
                self.parts[index] = self.parts[index].or(saved.parts[index]);
            }
        }
        if same_wheels && fitted.rim_color.is_none() {
            self.rim_color = self.rim_color.or(saved.rim_color);
        }
        for index in 0..self.vinyl_color_parts.len() {
            if self.vinyl_colors[index] == saved.vinyl_colors[index] && fitted.vinyl_color_parts[index].is_none() {
                self.vinyl_color_parts[index] = self.vinyl_color_parts[index].or(saved.vinyl_color_parts[index]);
            }
        }
        // The positions of the decals are those of the body they were placed on.
        if same_body {
            for zone in 0..self.decals.len() {
                for position in 0..self.decals[zone].len() {
                    if fitted.decals[zone][position].is_none() {
                        let decal = &mut self.decals[zone][position];
                        *decal = decal.or(saved.decals[zone][position]);
                    }
                }
            }
        }
        for (slot, component) in &saved.slots {
            if !fitted.slots.contains_key(slot) {
                self.slots.entry(slot.clone()).or_insert_with(|| component.clone());
            }
        }
    }
}

#[cfg(test)]
#[path = "available_tests.rs"]
mod tests;
