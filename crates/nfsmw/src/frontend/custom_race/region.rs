//! The regions the track list filters by (`docs/specs/custom-race.md` section 3).

use crate::ui::Text;

/// The region of a race, from its data's `Region` text.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Region {
    College,
    Coastal,
    City,
    /// The city of NFS: Carbon, for a player who has it (`docs/specs/carbon-races.md`) **[ours]**.
    Palmont,
}

impl Region {
    pub fn of(text: &str) -> Option<Region> {
        match text.to_ascii_lowercase().as_str() {
            "college" => Some(Region::College),
            "coastal" => Some(Region::Coastal),
            "city" => Some(Region::City),
            nfsmw_data::world::carbon::REGION => Some(Region::Palmont),
            _ => None,
        }
    }
}

/// The filter of the track list: one region or all of them. The numbers are the original's `RegionFilterBits` (0 College,
/// 1 Coastal, 2 City, 3 All Regions) **[decomp]**; the shoulder buttons step through them with wrap-around. 4 is Palmont,
/// after the city, when its races are there **[ours]**.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Filter(u8);

impl Filter {
    pub const ALL: Filter = Filter(3);
    pub const PALMONT: Filter = Filter(4);

    /// The filter of a number; anything past All Regions reads as All Regions.
    #[cfg(test)]
    pub fn from_index(index: u8) -> Filter {
        Filter(index.min(3))
    }

    /// This filter, or all regions for Palmont.
    pub fn without_palmont(self) -> Filter {
        match self {
            Filter::PALMONT => Filter::ALL,
            other => other,
        }
    }

    /// Whether a race of this region is listed.
    pub fn admits(self, region: Option<Region>) -> bool {
        matches!(
            (self.0, region),
            (3, _)
                | (0, Some(Region::College))
                | (1, Some(Region::Coastal))
                | (2, Some(Region::City))
                | (4, Some(Region::Palmont))
        )
    }

    /// The next filter (`forward`) or the previous one, wrapping. Palmont is one of them when it has races.
    pub fn step(self, forward: bool, palmont: bool) -> Filter {
        const ORDER: [Filter; 5] = [Filter(0), Filter(1), Filter(2), Filter::PALMONT, Filter::ALL];
        let order = || ORDER.into_iter().filter(|filter| palmont || *filter != Filter::PALMONT);
        let count = order().count();
        let at = order().position(|filter| filter == self).unwrap_or(count - 1);
        let next = match forward {
            true => at + 1,
            false => at + count - 1,
        };
        order().nth(next % count).unwrap_or(Filter::ALL)
    }

    /// The filter's name: College, Coastal, City, All Regions **[exe]**, or Palmont, which the language table does not have.
    pub fn name(self) -> Text {
        match self {
            Filter::PALMONT => Text::key("race-region-palmont"),
            _ => Text::Game(self.label()),
        }
    }

    fn label(self) -> u32 {
        match self.0 {
            0 => 0xA685_0651,
            1 => 0xA5C2_0E7D,
            2 => 0x8663_FAEF,
            _ => 0x632D_D19B,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_filter_wraps_and_admits_by_region() {
        assert_eq!(Filter::ALL.step(true, false), Filter::from_index(0));
        assert_eq!(Filter::from_index(0).step(false, false), Filter::ALL);
        assert_eq!(Filter::from_index(2).step(true, false), Filter::ALL);
        assert!(Filter::from_index(2).admits(Some(Region::City)));
        assert!(!Filter::from_index(2).admits(Some(Region::College)));
        assert!(!Filter::from_index(1).admits(None));
        assert!(Filter::ALL.admits(None));
        assert_eq!(Filter::from_index(9), Filter::ALL);
    }

    #[test]
    fn palmont_is_stepped_to_when_it_has_races() {
        assert_eq!(Filter::from_index(2).step(true, true), Filter::PALMONT);
        assert_eq!(Filter::PALMONT.step(true, true), Filter::ALL);
        assert_eq!(Filter::ALL.step(false, true), Filter::PALMONT);
        assert_eq!(Filter::PALMONT.step(true, false), Filter::from_index(0), "left when the city is gone");
        assert!(Filter::PALMONT.admits(Some(Region::Palmont)));
        assert!(!Filter::PALMONT.admits(Some(Region::City)) && !Filter::from_index(2).admits(Some(Region::Palmont)));
    }

    #[test]
    fn the_data_names_map_to_regions() {
        assert_eq!(Region::of("College"), Some(Region::College));
        assert_eq!(Region::of("coastal"), Some(Region::Coastal));
        assert_eq!(Region::of("nowhere"), None);
    }
}
