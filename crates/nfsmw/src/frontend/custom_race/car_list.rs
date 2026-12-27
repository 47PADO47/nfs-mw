//! The cars of the custom race's car select, in the lists the player scrolls through with up and down
//! (`docs/specs/custom-race.md` section 5). The original has six lists (`FE_CAR_FILTER_LIST_*`): Stock (every car of the
//! catalogue), Career (the cars of the loaded profile), My Cars (the quick race garage), Bonus (the rivals' cars and the unlockable specials), Preset (the career-start M3 GTR) and a debug list,
//! which is not offered.

use super::super::quick_play::pool::{CarPool, PoolCar, PoolPreset, car_unlocked};
use super::super::quick_play::text::{self, Unlock};
use super::saved_cars::SavedCar;
use crate::frontend::look::CarLook;
use nfsmw_data::car::physics::PerformancePackage;

/// The preset the player's first car is: the BMW M3 GTR of the career start, which the menus show.
pub const DEFAULT_PRESET: &str = "M3GTRCAREERSTART";

/// A list of the car select.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum List {
    Stock,
    Career,
    MyCars,
    Bonus,
    Preset,
}

impl List {
    pub const ALL: [List; 5] = [List::Stock, List::Career, List::MyCars, List::Bonus, List::Preset];

    pub fn index(self) -> usize {
        Self::ALL.iter().position(|list| *list == self).unwrap_or(0)
    }

    pub fn from_index(index: usize) -> List {
        Self::ALL.get(index).copied().unwrap_or(List::Stock)
    }

    /// The next list (`forward`) or the previous one, wrapping.
    pub fn step(self, forward: bool) -> List {
        let count = Self::ALL.len();
        Self::from_index(match forward {
            true => (self.index() + 1) % count,
            false => (self.index() + count - 1) % count,
        })
    }

    /// The list's name and the picture beside it **[decomp]** (`UIQRCarSelect::RefreshHeader`).
    pub fn label(self) -> u32 {
        match self {
            List::Stock => 0xD9D6_B954,
            List::Career => 0xEE05_3562,
            List::MyCars => 0x2414_DE28,
            List::Bonus => 0xD8A0_58F7,
            List::Preset => 0x0D85_00C3,
        }
    }

    pub fn icon(self) -> u32 {
        match self {
            List::Stock => 0x3A54_1F7F,
            List::Career => 0xF0BD_DECD,
            List::MyCars => 0x9996_CA1E,
            List::Bonus => 0xBE5A_D8A2,
            List::Preset => 0x0370_4F3D,
        }
    }
}

/// A car of a list.
#[derive(Clone, Debug, PartialEq)]
pub struct Entry {
    pub car: PoolCar,
    /// The preset the car is built with, for the Bonus and Preset lists.
    pub preset: Option<String>,
    /// The slot a car of the Career and My Cars lists is loaded from (`garage::my_cars::load`), so the race drives it as saved.
    pub custom: Option<String>,
    /// The car as the menus show it.
    pub look: CarLook,
    /// The upgrades the race drives it with, which its bars show.
    pub package: PerformancePackage,
    /// The name the choice is remembered by (the catalogue name, or the preset's name).
    pub key: String,
    pub locked: bool,
    /// What the locked line says.
    pub unlock: Unlock,
}

/// What the career has done that opens the bonus cars.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Progress {
    /// The Blacklist stage (16 before the first rival, 1 for the last).
    pub stage: u8,
    /// The career was won (`HasBeatenCareer`), which opens the C6R.
    pub career_won: bool,
    /// The profile was awarded the Castrol GT (`HasBeenAwardedCastrolGT`), which opens it.
    pub castrol_awarded: bool,
    /// Every car is open, a developer's switch.
    pub open_all: bool,
    /// The cars the loaded profile owns, for the Career list.
    pub owned: Vec<SavedCar>,
    /// The profile's quick race custom cars, for the My Cars list.
    pub customs: Vec<SavedCar>,
    /// What the challenge series has been won of, which opens the SL 65 and the GT2.
    pub series: crate::frontend::challenge_series::Completion,
}

/// A saved car as the menus show and the race drives it. The car the career starts in is a preset ride with no setup of its own.
/// A car neither the pool nor its presets know is left out.
fn saved_entry(saved: &SavedCar, pool: &CarPool) -> Option<Entry> {
    if let Some(name) = &saved.look.preset {
        let preset = pool.presets.iter().find(|preset| preset.name.eq_ignore_ascii_case(name))?;
        return Some(Entry { key: format!("owned:{}", saved.id), ..preset_entry(preset, true, Unlock::None) });
    }
    let named =
        |car: &&PoolCar| car.name.eq_ignore_ascii_case(&saved.car) || car.folder.eq_ignore_ascii_case(&saved.car);
    // A car that is never for sale (the E46 GTR) is only known by the presets made of it.
    let car = pool.cars.iter().find(named).or_else(|| pool.presets.iter().map(|preset| &preset.car).find(named))?;
    Some(Entry {
        car: car.clone(),
        preset: None,
        custom: Some(saved.id.clone()),
        look: CarLook { car: car.folder.clone(), ..saved.look.clone() },
        package: saved.package,
        key: format!("custom:{}", saved.id),
        locked: false,
        unlock: Unlock::None,
    })
}

/// The cars of a list.
pub fn entries(list: List, pool: &CarPool, progress: &Progress) -> Vec<Entry> {
    match list {
        List::Stock => pool.cars.iter().map(|car| stock_entry(car, progress)).collect(),
        List::Career => progress.owned.iter().filter_map(|saved| saved_entry(saved, pool)).collect(),
        List::MyCars => progress.customs.iter().filter_map(|saved| saved_entry(saved, pool)).collect(),
        List::Bonus => pool.presets.iter().filter_map(|preset| bonus_entry(preset, progress)).collect(),
        List::Preset => pool
            .presets
            .iter()
            .filter(|preset| preset.name.eq_ignore_ascii_case(DEFAULT_PRESET))
            .map(|preset| preset_entry(preset, true, Unlock::None))
            .collect(),
    }
}

/// The car types a quick race always offers (`QuickRaceUnlocker::IsCarUnlocked`) **[decomp]**, as folder names. The install
/// spells the Subaru's `IMPREZZAWRX`.
const STARTERS: [&str; 11] =
    ["RX8", "IMPREZAWRX", "IMPREZZAWRX", "MUSTANGGT", "SL500", "997S", "IS300", "GTI", "GALLARDO", "COBALTSS", "PUNTO"];

fn stock_entry(car: &PoolCar, progress: &Progress) -> Entry {
    let starter = STARTERS.iter().any(|name| name.eq_ignore_ascii_case(&car.folder));
    let open = progress.open_all || starter || car_unlocked(car.rank, progress.stage);
    Entry {
        car: car.clone(),
        preset: None,
        custom: None,
        look: CarLook::named(&car.folder, None),
        package: PerformancePackage::default(),
        key: car.name.clone(),
        locked: !open,
        unlock: if open { Unlock::None } else { text::unlock_of(car, progress.stage) },
    }
}

/// How a bonus car opens **[decomp]** (`QuickRaceUnlocker::IsCarUnlocked`): a rival's car when rival `n` is beaten (the stage is
/// below `n`), the C6R when the career is won, the SL65 with event 68 of the series and the GT2 with every event of it, the Castrol
/// GT once the profile was awarded it, the collector's cars never.
fn bonus_entry(preset: &PoolPreset, progress: &Progress) -> Option<Entry> {
    let upper = preset.name.to_ascii_uppercase();
    let (open, unlock) = match upper.as_str() {
        "BONUS_C6R" => (progress.career_won, Unlock::Label(0xBD8B_AC94)),
        "BONUS_SL65" => (progress.series.special, Unlock::Label(0xBD8B_AC91)),
        "BONUS_GT2" => (progress.series.all, Unlock::Label(0xBD8B_AC92)),
        "CASTROLGT" => (progress.castrol_awarded, Unlock::None),
        _ => {
            let member: u8 = upper.strip_prefix("BL")?.parse().ok().filter(|n| (2..=15).contains(n))?;
            (progress.stage < member, Unlock::Rival(member))
        }
    };
    Some(preset_entry(preset, open || progress.open_all, if open { Unlock::None } else { unlock }))
}

/// A preset ride, with the upgrades of its own record.
fn preset_entry(preset: &PoolPreset, open: bool, unlock: Unlock) -> Entry {
    Entry {
        car: preset.car.clone(),
        preset: Some(preset.name.clone()),
        custom: None,
        look: CarLook::named(&preset.car.folder, Some(&preset.name)),
        package: preset.package,
        key: preset.name.clone(),
        locked: !open,
        unlock,
    }
}

/// A pick the profile stored by handle. Use the slot identity for saved cars even when their models match.
pub(super) fn imported_key(pool: &CarPool, record: &nfsmw_career::stable::CarRecord) -> String {
    if record.is_quick_race() {
        return format!("custom:native-{:08x}", record.handle);
    }
    if record.is_owned() {
        return format!("custom:{}", crate::garage::my_cars::career_id(record.handle));
    }
    if let Some(preset) = pool.presets.iter().find(|p| blackbox_hash::bstring_hash(&p.name) == record.handle) {
        return preset.name.clone();
    }
    pool.cars
        .iter()
        .find(|car| car.handle == record.frontend_key)
        .map_or_else(|| DEFAULT_PRESET.to_owned(), |car| car.name.clone())
}

/// The list and position of the car remembered under `key`, in the lists of a pool; `None` when no list has it.
pub fn find(pool: &CarPool, progress: &Progress, key: &str) -> Option<(List, usize)> {
    List::ALL.into_iter().find_map(|list| {
        let at = entries(list, pool, progress).iter().position(|entry| entry.key.eq_ignore_ascii_case(key))?;
        Some((list, at))
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::frontend::challenge_series::Completion;
    use crate::frontend::quick_play::pool::PoolPreset;

    fn car(name: &str, folder: &str, rank: u8) -> PoolCar {
        PoolCar { name: name.into(), folder: folder.into(), rank, handle: 1, manufacturer: Some(1), stats: None }
    }

    fn slot(id: &str, car: &str) -> SavedCar {
        let package = PerformancePackage { levels: [2; 7], junkman: 1 };
        SavedCar { id: id.into(), car: car.into(), look: CarLook::my_car(car, id, "setup"), package }
    }

    fn preset(name: &str) -> PoolPreset {
        let package = PerformancePackage { levels: [1; 7], junkman: 0 };
        PoolPreset { name: name.into(), car: car("m3", "BMWM3GTRE46", 0), package }
    }

    fn pool() -> CarPool {
        CarPool {
            cars: vec![car("cobaltss", "COBALTSS", 3), car("gt2", "911GT2", 3), car("a3", "A3", 15)],
            presets: vec![preset("BL6"), preset("M3GTRCAREERSTART"), preset("BONUS_C6R"), preset("CE_ELISE")],
            ratings: Default::default(),
        }
    }

    fn progress(stage: u8) -> Progress {
        Progress {
            stage,
            career_won: false,
            castrol_awarded: false,
            open_all: false,
            owned: Vec::new(),
            customs: Vec::new(),
            series: Default::default(),
        }
    }

    #[test]
    fn opening_uses_the_imported_custom_slot_even_when_two_models_match() {
        let mut progress = progress(16);
        progress.customs = vec![slot("native-00000057", "a3"), slot("native-0000006f", "a3")];
        use nfsmw_career::stable::CarRecord;
        let record = CarRecord { handle: 0x6f, flags: CarRecord::FLAG_QUICK_RACE, ..CarRecord::free() };
        let pool = pool();
        let key = imported_key(&pool, &record);
        assert_eq!(find(&pool, &progress, &key), Some((List::MyCars, 1)));
        assert_eq!(imported_key(&pool, &CarRecord { flags: 1, frontend_key: 1, ..record }), "cobaltss");
    }

    #[test]
    fn the_stock_list_opens_by_rank_and_for_the_starter_cars() {
        let locked =
            |stage| entries(List::Stock, &pool(), &progress(stage)).iter().map(|e| e.locked).collect::<Vec<_>>();
        assert_eq!(
            locked(16),
            [false, true, true],
            "the Cobalt is a starter; the GT2 (rank 3) and A3 (rank 15) follow rank"
        );
        assert_eq!(locked(4), [false, true, false]);
        assert_eq!(locked(2), [false, false, false]);
    }

    #[test]
    fn my_cars_accepts_a_saved_folder_and_keeps_its_identity_separate_from_stock() {
        let pool = CarPool { cars: vec![car("m3", "BMWM3GTRE46", 0)], ..CarPool::default() };
        let progress = Progress { customs: vec![slot("first", "m3"), slot("second", "BMWM3GTRE46")], ..progress(16) };
        let custom = entries(List::MyCars, &pool, &progress);
        let stock = entries(List::Stock, &pool, &progress);
        assert_eq!(custom.len(), 2, "each custom slot has an independent identity");
        assert_eq!(custom[0].car.folder, "BMWM3GTRE46");
        assert_eq!(custom[0].key, "custom:first");
        assert_eq!(custom[1].key, "custom:second");
        assert_ne!(custom[0].key, stock[0].key);
    }

    #[test]
    fn a_rivals_car_opens_when_the_rival_is_beaten() {
        let bonus = |stage| entries(List::Bonus, &pool(), &progress(stage));
        assert_eq!(bonus(16).iter().map(|e| e.key.as_str()).collect::<Vec<_>>(), ["BL6", "BONUS_C6R"]);
        assert!(bonus(16)[0].locked);
        assert_eq!(bonus(16)[0].unlock, Unlock::Rival(6));
        assert!(!bonus(5)[0].locked);
        assert_eq!(bonus(5)[0].unlock, Unlock::None);
        assert!(bonus(1)[1].locked, "the C6R needs the career won");
        let won = entries(List::Bonus, &pool(), &Progress { career_won: true, ..progress(1) });
        assert!(!won[1].locked);
    }

    #[test]
    fn the_series_cars_open_with_the_series_wins() {
        let pool = CarPool {
            presets: vec![preset("BONUS_SL65"), preset("BONUS_GT2"), preset("CASTROLGT")],
            ..CarPool::default()
        };
        let locked = |series| {
            let progress = Progress { series, ..progress(16) };
            entries(List::Bonus, &pool, &progress).iter().map(|e| e.locked).collect::<Vec<_>>()
        };
        let none = Completion::default();
        assert_eq!(locked(none), [true, true, true]);
        assert_eq!(locked(Completion { special: true, all: false }), [false, true, true], "event 68 opens the SL 65");
        assert_eq!(
            locked(Completion { special: true, all: true }),
            [false, false, true],
            "the Castrol GT waits for its award"
        );
        let awarded = Progress { castrol_awarded: true, ..progress(16) };
        assert!(!entries(List::Bonus, &pool, &awarded)[2].locked, "the award opens the Castrol GT");
    }

    #[test]
    fn the_career_list_holds_the_cars_the_profile_owns_and_my_cars_the_customs() {
        let owned = Progress { owned: vec![slot("one", "cobaltss"), slot("two", "unknown")], ..progress(16) };
        let career = entries(List::Career, &pool(), &owned);
        assert_eq!(career.len(), 1, "a car the pool does not know is left out");
        assert_eq!(career[0].car.name, "cobaltss");
        assert!(!career[0].locked);
        assert_eq!(career[0].custom.as_deref(), Some("one"), "the race loads the saved car, not the catalogue's");
        assert_eq!(career[0].package.levels, [2; 7], "the bars rate the saved upgrades");
        assert_eq!(career[0].look, CarLook::my_car("COBALTSS", "one", "setup"), "the preview is the saved car's");
        assert!(entries(List::Career, &pool(), &progress(16)).is_empty());
        assert!(entries(List::MyCars, &pool(), &owned).is_empty());
        let customs = Progress { customs: vec![slot("first", "cobaltss")], ..progress(16) };
        let mine = entries(List::MyCars, &pool(), &customs);
        assert_eq!(mine.len(), 1);
        assert_eq!(mine[0].key, "custom:first");
        assert!(entries(List::Career, &pool(), &customs).is_empty(), "a custom car is not a career car");
    }

    #[test]
    fn two_owned_cars_of_one_model_are_two_entries() {
        let owned = Progress { owned: vec![slot("one", "a3"), slot("two", "a3")], ..progress(16) };
        let career = entries(List::Career, &pool(), &owned);
        assert_ne!(career[0].key, career[1].key);
        assert_eq!(find(&pool(), &owned, &career[1].key), Some((List::Career, 1)));
    }

    #[test]
    fn an_owned_car_no_lot_sells_is_found_by_its_preset_and_the_starter_is_that_preset() {
        let starter = SavedCar { look: CarLook::career_start(), ..slot("start", "m3") };
        let owned = Progress { owned: vec![slot("final", "m3"), starter], ..progress(1) };
        let career = entries(List::Career, &pool(), &owned);
        assert_eq!(career[0].car.folder, "BMWM3GTRE46");
        assert_eq!((career[0].custom.as_deref(), career[0].preset.as_deref()), (Some("final"), None));
        assert_eq!((career[1].custom.as_deref(), career[1].preset.as_deref()), (None, Some(DEFAULT_PRESET)));
    }

    #[test]
    fn a_preset_car_has_the_upgrades_of_its_record_and_a_stock_car_has_none() {
        assert_eq!(entries(List::Bonus, &pool(), &progress(1))[0].package.levels, [1; 7]);
        assert_eq!(entries(List::Stock, &pool(), &progress(1))[0].package, PerformancePackage::default());
    }

    #[test]
    fn the_preset_list_holds_the_career_start_car() {
        let list = entries(List::Preset, &pool(), &progress(16));
        assert_eq!(list.len(), 1);
        assert_eq!(list[0].preset.as_deref(), Some(DEFAULT_PRESET));
        assert!(!list[0].locked);
    }

    #[test]
    fn the_lists_step_round_and_a_remembered_car_is_found() {
        assert_eq!(List::Stock.step(false), List::Preset);
        assert_eq!(List::Preset.step(true), List::Stock);
        assert_eq!(List::Stock.step(true), List::Career);
        assert_eq!(find(&pool(), &progress(16), "BL6"), Some((List::Bonus, 0)));
        assert_eq!(find(&pool(), &progress(16), "a3"), Some((List::Stock, 2)));
        assert_eq!(find(&pool(), &progress(16), "nothing"), None);
    }
}
