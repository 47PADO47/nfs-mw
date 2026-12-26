//! The marker package's four independent NEW announcements (story-flow-2.md, section 4.6).
use nfsmw_career::economy::unlocks::{Filter, View};

use super::{CareerHandle, Cx};
use crate::career::Career;

const CAREER: Filter = Filter::Career { backroom: false };
const CARS: u32 = 0x7F8A_AF09;
const PARTS: u32 = 0x9F04_347D;
const PERFORMANCE: u32 = 0x5B03_2D25;
const VISUAL: u32 = 0x96B1_1F47;

fn groups(view: &View, car: bool) -> [bool; 4] {
    [
        car,
        (11..=15).any(|entity| view.has_new(entity)),
        (4..=10).any(|entity| view.has_new(entity)),
        [17, 18, 23, 40, 43, 50].into_iter().any(|entity| view.has_new(entity)),
    ]
}

fn current(career: &Career) -> [bool; 4] {
    let car = career.data.cars.iter().any(|record| record.unlock_rank == career.stage());
    groups(&View::new(&career.settings, CAREER, false), car)
}

impl super::MarkersLogic {
    pub(super) fn announce_unlocks(&mut self, cx: &mut Cx) {
        self.unlocks = CareerHandle::shared().with_loaded(|career| current(career)).unwrap_or_default();
        let [cars, parts, performance, visual] = self.unlocks;
        for (enabled, message) in [(parts, PARTS), (performance, PERFORMANCE), (visual, VISUAL), (cars, CARS)] {
            if enabled {
                cx.rt.post_to_package(cx.package, message);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::career::grant_rewards;
    use crate::frontend::career_screens::car_lot::{self, Key, Tab};
    use nfsmw_career::blacklist::{PART_FIRST, PART_LAST, Reward, RewardEffect};
    use nfsmw_career::economy::unlocks::enter_bin;
    use nfsmw_career::settings::CareerSettings;

    #[test]
    fn only_the_current_awards_light_their_groups() {
        let mut settings = CareerSettings::new_career();
        let flags = |s: &CareerSettings, car| groups(&View::new(s, CAREER, false), car);
        enter_bin(&mut settings, [(11, 1), (10, 1)]);
        assert_eq!(flags(&settings, false), [false, true, true, false]);
        enter_bin(&mut settings, [(17, 1)]);
        assert_eq!(flags(&settings, true), [true, false, false, true]);
        enter_bin(&mut settings, [(24, 1), (44, 1)]);
        assert_eq!(flags(&settings, false), [false; 4]);
        enter_bin(&mut settings, [(50, 0)]);
        assert_eq!(flags(&settings, false), [false, false, false, true]);
    }

    #[test]
    #[ignore = "requires installed career and upgrade data"]
    fn installed_bin_awards_open_shop_and_my_cars_at_the_announced_rank() {
        let dir = game_install::GameDir::open(std::env::var_os("NFSMW_GAME_DIR").unwrap()).unwrap();
        let data = crate::career::CareerData::cached(&dir).unwrap();
        assert!(!data.shop_awards.is_empty() && !data.cars.is_empty());
        let mut career = Career::new("Awards", data.clone(), &Default::default()).unwrap();
        for rank in (1..=15).rev() {
            let entered = career.blacklist.enter_bin(rank);
            assert_eq!(entered, [rank]);
            career.award_bins(&entered);
            career.blacklist.apply_to_settings(&mut career.settings);
            let lot = car_lot::items(&career, Tab::Lot);
            for car in data.cars.iter().filter(|car| car.is_offered()) {
                let row = lot.iter().find(|row| row.key == Key::Lot(car.frontend_key)).expect("offered car");
                assert_eq!(row.locked, rank > car.unlock_rank, "{} at rank {rank}", car.name);
            }
            let mut expected = [data.cars.iter().any(|car| car.unlock_rank == rank), false, false, false];
            for award in data.shop_awards.iter().filter(|award| award.bin >= rank) {
                for shop in [CAREER, Filter::QuickRace, Filter::Career { backroom: true }] {
                    let view = View::new(&career.settings, shop, false);
                    assert!(view.is_unlocked(award.entity, award.level as u8), "{rank}: {award:?} {shop:?}");
                }
                if award.bin == rank {
                    match award.entity {
                        4..=10 => expected[2] = true,
                        11..=15 => expected[1] = true,
                        17 | 18 | 23 | 40 | 43 | 50 => expected[3] = true,
                        _ => {}
                    }
                }
            }
            assert_eq!(current(&career), expected, "rank {rank}");
        }

        // A card pays for an upgrade in the backroom. It must not change the regular shop's awards.
        let shop = career.settings.shop_unlocks.clone();
        for part in PART_FIRST..=PART_LAST {
            let reward = Reward { part: Some(part), ..Reward::default() };
            let count = |career: &Career| career.markers.count_entries(part, 0);
            let before = count(&career);
            grant_rewards(&mut career, &[reward], true);
            assert_eq!(count(&career), before, "the unrevealed marker is still pending");
            let pick = career.popups.take(0).expect("queued marker");
            assert_eq!(grant_rewards(&mut career, &[pick], false), [RewardEffect::PartUnlocked { part }]);
            assert_eq!(count(&career), before + 1, "marker {part} in backroom inventory");
        }
        assert_eq!(career.settings.shop_unlocks, shop);
    }
}
