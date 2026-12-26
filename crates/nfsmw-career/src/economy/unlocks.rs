//! The shop part-unlock table of the career settings (`docs/specs/garage-shop.md`, "Unlocks and backroom", and
//! `docs/specs/garage-part-order.md`, "Unlock progress"): which level of a category the career or quick race has
//! unlocked, which level is new, and how often the shop has been entered since.
//!
//! Each of the 57 entities has eight bytes: career unlocked level, career new level, career times seen, padding, then
//! the same three for quick race and padding. A new level of -1 means nothing is new.

use crate::settings::{CareerSettings, Flags, SHOP_UNLOCK_LEN};

/// The number of unlockable entities in the table.
pub const ENTITIES: usize = 57;

/// The new level that marks nothing as new.
const NOTHING_NEW: u8 = 0xFF;

/// The level the original reserves for unique parts: offered only once the career is beaten, or in the backroom.
pub const UNIQUE_LEVEL: u8 = 7;

/// The highest ordinary level of each entity (the table the original fills when it resets the unlock data). The
/// backroom offers any level below 8 of an entity whose career level has reached this one.
pub fn max_level(entity: u32) -> i8 {
    match entity {
        4 | 6 | 9 | 10 | 23 => 3,
        5 | 7 | 8 | 11 | 17 | 18 => 4,
        12 => 5,
        13..=15 | 40 => 6,
        _ => 0,
    }
}

/// Which half of the table a shop reads: the career shop and its backroom read the career fields, My Cars the quick-race
/// ones.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Filter {
    Career { backroom: bool },
    QuickRace,
}

impl Filter {
    fn offset(self) -> usize {
        match self {
            Self::Career { .. } => 0,
            Self::QuickRace => 4,
        }
    }
}

/// What a shop's menus read of the table: a copy of it, the half they read and whether the career counts as beaten.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct View {
    table: Box<[u8; SHOP_UNLOCK_LEN]>,
    /// The half of the table this shop reads.
    pub filter: Filter,
    /// The career settings carry the career-complete flag: the lists then offer the unique parts.
    pub career_beaten: bool,
    /// The career is beaten or the profile beat one before: every level is unlocked.
    pub unlock_all: bool,
}

impl View {
    /// The view of `settings` under `filter`; `completed` says the profile has beaten a career before.
    pub fn new(settings: &CareerSettings, filter: Filter, completed: bool) -> View {
        let career_beaten = settings.flags.contains(Flags::CAREER_COMPLETE);
        View { table: settings.shop_unlocks.clone(), filter, career_beaten, unlock_all: completed || career_beaten }
    }

    /// Count one main menu visit and update the badges without replacing any levels
    /// reconstructed for older profiles in My Cars.
    pub fn visit(&mut self, settings: &mut CareerSettings) {
        mark_seen(settings, self.filter);
        for entity in 0..ENTITIES {
            let at = entity * 8 + self.filter.offset() + 1;
            self.table[at..at + 2].copy_from_slice(&settings.shop_unlocks[at..at + 2]);
        }
    }

    fn byte(&self, entity: u32, at: usize) -> Option<i8> {
        let entity = usize::try_from(entity).ok().filter(|entity| *entity < ENTITIES)?;
        self.table.get(entity * 8 + self.filter.offset() + at).map(|value| *value as i8)
    }

    /// Whether `level` of `entity` is unlocked. Level 0 always is, and so is everything once the career has been
    /// beaten. The backroom allows one level more than the career has unlocked, and any level below 8 once the career
    /// level is the entity's highest ordinary level.
    pub fn is_unlocked(&self, entity: u32, level: u8) -> bool {
        if level == 0 || self.unlock_all {
            return true;
        }
        let Some(unlocked) = self.byte(entity, 0) else { return false };
        let level = i16::from(level);
        if level <= i16::from(unlocked) {
            return true;
        }
        if self.filter != (Filter::Career { backroom: true }) {
            return false;
        }
        level <= i16::from(unlocked) + 1 || (unlocked == max_level(entity) && level < 8)
    }

    /// Whether `level` of `entity` is new: its new level equals the part's level.
    pub fn is_new(&self, entity: u32, level: u8) -> bool {
        self.byte(entity, 1).is_some_and(|new| i16::from(new) == i16::from(level))
    }

    /// Whether any level of `entity` is new (a category's marker).
    pub fn has_new(&self, entity: u32) -> bool {
        self.byte(entity, 1).is_some_and(|new| new != -1)
    }

    /// Whether a part list offers a part of `level`: the backroom lists only the parts it unlocks; the other lists
    /// leave out the unique level until the career settings say the career is beaten.
    pub fn is_listed(&self, entity: u32, level: u8) -> bool {
        match self.filter {
            Filter::Career { backroom: true } => self.is_unlocked(entity, level),
            _ => level != UNIQUE_LEVEL || self.career_beaten,
        }
    }
}

/// Whether `level` of `entity` is unlocked under `filter` ([`View::is_unlocked`]); `completed` says the profile has
/// beaten a career before.
pub fn is_unlocked(settings: &CareerSettings, filter: Filter, entity: u32, level: u8, completed: bool) -> bool {
    View::new(settings, filter, completed).is_unlocked(entity, level)
}

/// Entering a career bin: first every new mark (career and quick race) is cleared, then each award of the bin sets the
/// entity's unlocked and new levels, career and quick race, to its level (at least 0). The level is set, not raised.
pub fn enter_bin(settings: &mut CareerSettings, awards: impl IntoIterator<Item = (u32, i8)>) {
    for entity in 0..ENTITIES {
        settings.shop_unlocks[entity * 8 + 1] = NOTHING_NEW;
        settings.shop_unlocks[entity * 8 + 5] = NOTHING_NEW;
    }
    for (entity, level) in awards {
        let Some(entity) = usize::try_from(entity).ok().filter(|entity| *entity < ENTITIES) else { continue };
        let level = level.max(0) as u8;
        for at in [0, 1, 4, 5] {
            settings.shop_unlocks[entity * 8 + at] = level;
        }
    }
}

/// Opening the shop's main menu counts one visit for every entity of `filter`: the fourth visit clears the new mark and
/// starts the count again. The backroom counts in the career fields.
pub fn mark_seen(settings: &mut CareerSettings, filter: Filter) {
    let at = filter.offset();
    for entity in 0..ENTITIES {
        let seen = &mut settings.shop_unlocks[entity * 8 + at + 2];
        *seen = (*seen as i8).wrapping_add(1) as u8;
        if (*seen as i8) > 3 {
            *seen = 0;
            settings.shop_unlocks[entity * 8 + at + 1] = NOTHING_NEW;
        }
    }
}

#[cfg(test)]
#[path = "unlocks_tests.rs"]
mod tests;
