//! The career tables read from the install, converted to the rule crate's types (`nfsmw-career`).
//!
//! The readers in `nfsmw-data` give the data as the install stores it: collection keys, data names, `i32` bounties.
//! This module keeps only what the rules need:
//!
//! - Blacklist bins 1 to 15 ([`BinDef`]). Race collection keys become event ids (`1.5.2`), see [`event_id`].
//! - The 55 pursuit milestones ([`MilestoneDef`]) and the 39 speed traps ([`SpeedTrapDef`]).
//! - The car lot ([`LotCar`]).
//! - The heat values and the rap sheet thresholds, as the readers give them.
//!
//! Entries that do not convert are skipped, with no log line. The skips are listed on each conversion.

use std::sync::Arc;

use anyhow::{Context, Result};
use blackbox_attrib::{Database, vlt_hash};
use blackbox_vehicle::performance::measure_with_integration;
use game_install::GameDir;
use nfsmw_career::blacklist::{BinDef, FINAL_RACE_EVENT};
use nfsmw_career::carlot::stats::{CarStats, SPEED_100_MPH, time_to_speed};
use nfsmw_career::carlot::{LotCar, LotClass};
use nfsmw_career::milestones::speedtrap::{self, SpeedTrapDef};
use nfsmw_career::milestones::{MilestoneDef, StatType};
use nfsmw_data::car::physics::{PhysicsData, measured};
use nfsmw_data::career_cars::{self, CarClass, CatalogueCar};
use nfsmw_data::gameplay::{self, GameplayData};
use nfsmw_data::pursuit::{self, CareerHeat};
use nfsmw_data::rank_thresholds::{self, RankThresholds};
use nfsmw_data::{memo, read_unwrapped, shared};

/// The files the career tables are built from: the gameplay collections, the attribute database and the front end's
/// attributes (car lot, rap sheet).
const CAREER_FILES: [&str; 3] = [gameplay::GAMEPLAY_FILE, shared::ATTRIBUTES_FILE, career_cars::FE_ATTRIB_FILE];

/// The Blacklist bins the rules take: bins 1 to 15, exactly as `Blacklist::new` needs them.
const FIRST_BIN: u8 = 1;
const LAST_BIN: u8 = 15;

/// The career tables of one install, in the rule crate's types.
#[derive(Debug, Clone, PartialEq)]
pub struct CareerData {
    /// Blacklist bins 1 to 15, in bin order.
    pub bins: Vec<BinDef>,
    /// The pursuit milestones of bins 1 to 15, in the reader's order (bin, then name).
    pub milestones: Vec<MilestoneDef>,
    /// The speed traps of bins 1 to 15, in the reader's order (bin, then name).
    pub traps: Vec<SpeedTrapDef>,
    /// The car lot's cars, in a new career's stable order (`career_cars::in_stable_order`); the lot sorts them by unlock
    /// rank (`carlot::listed`).
    pub cars: Vec<LotCar>,
    /// The cop heat values. `None` when `pursuitlevels/default` is missing from the attribute database.
    pub heat: Option<CareerHeat>,
    /// The rap sheet thresholds. `None` when a ranking table is missing or malformed.
    pub ranks: Option<RankThresholds>,
    /// The gameplay data the bins, milestones and traps came from (races, triggers, markers, types).
    pub gameplay: GameplayData,
    /// The garage awards each Blacklist bin grants when it is entered (`docs/specs/garage-part-order.md`, "Unlock
    /// progress"). Empty when the install has none or [`CareerData::from_parts`] built the tables.
    pub shop_awards: Vec<nfsmw_data::car::shop_unlocks::Unlock>,
}

impl CareerData {
    /// Read the career tables from the install.
    ///
    /// Gameplay comes from `GLOBAL/gameplay.bin`. The car lot, the heat and the rap sheet read `GLOBAL/FE_ATTRIB.bin`
    /// and `pursuitlevels` from the attribute database. The attribute database is parsed once per session (shared).
    pub fn load(dir: &GameDir) -> Result<CareerData> {
        let _trace = blackbox_trace::scope("Career: read the career tables");
        let gameplay = gameplay::load(dir)?;
        let attributes = shared::attributes(dir)?;
        let frontend = frontend_database(dir, &attributes)?;
        let cars = stable_catalogue(&frontend);
        let heat = pursuit::career_heat(&attributes);
        let ranks = rank_thresholds::rank_thresholds(&frontend);
        let mut data = CareerData::from_parts(gameplay, &cars, heat, ranks);
        match nfsmw_data::car::shop_unlocks::load(dir) {
            Ok(awards) => data.shop_awards = awards.to_vec(),
            Err(e) => log::warn!("career: no garage awards for the Blacklist bins: {e:#}"),
        }
        // Pink slips refer to installed preset rides, not saleable car-lot collections.
        if let Ok(tables) = nfsmw_data::car::CarTables::load(dir) {
            let rivals = (2..=15).map(|rank| format!("BL{rank}"));
            for name in rivals.chain([super::FINAL_PRESET.to_owned()]) {
                let Some(ride) = tables.preset(&name) else { continue };
                let Some(mut car) = data
                    .cars
                    .iter()
                    .find(|c| c.frontend_key == ride.fe_key as u32)
                    .or_else(|| data.cars.iter().find(|c| c.vehicle_key == ride.vehicle_key as u32))
                    .cloned()
                else {
                    continue;
                };
                car.handle = blackbox_hash::bstring_hash(&ride.preset_name);
                car.for_sale = false;
                car.name = name;
                data.cars.push(car);
            }
        }
        Ok(data)
    }

    /// The career tables of the install, read once per session: the same `Arc` while the files they come from are
    /// unchanged (see `nfsmw_data::memo`), so the screens that need them take this and not [`CareerData::load`].
    pub fn cached(dir: &GameDir) -> Result<Arc<CareerData>> {
        memo(dir, &CAREER_FILES, || CareerData::load(dir))
    }

    /// Build the tables from data already read. Pure: no install is touched, so tests can pass synthetic inputs.
    pub fn from_parts(
        gameplay: GameplayData,
        cars: &[CatalogueCar],
        heat: Option<CareerHeat>,
        ranks: Option<RankThresholds>,
    ) -> CareerData {
        let bins = gameplay.bins.iter().filter_map(|bin| blacklist_bin(&gameplay, bin)).collect();
        let milestones = gameplay.milestones.iter().filter_map(milestone_def).collect();
        let traps = gameplay.speed_traps.iter().filter_map(trap_def).collect();
        let cars: Vec<LotCar> = cars.iter().filter_map(lot_car).collect();
        CareerData { bins, milestones, traps, cars, heat, ranks, gameplay, shop_awards: Vec::new() }
    }
}

/// One car's stats from the repo's estimator. **[unconfirmed]** the estimator (`blackbox_vehicle::performance`) is the
/// repo's own measurement, not the game's simulation: top speed is its top speed, time to 100 mph is integrated from its
/// acceleration table, and handling is its start grip. `None` when the car's physics cannot be read.
///
/// The measurement is kept for the session, by car name (`measured::performance`). Quick Play's pool measures its cars to
/// keep the ones that can be driven.
pub fn car_stats(dir: &GameDir, physics: &PhysicsData, name: &str) -> Option<CarStats> {
    let performance = measured::performance(dir, name, || {
        let car = physics.car(name).ok()?;
        Some(measure_with_integration(&car.spec, car.tire_integration))
    })?;
    let time_to_100 = time_to_speed(SPEED_100_MPH, performance.top_speed, |speed| performance.acceleration_at(speed));
    Some(CarStats { top_speed: performance.top_speed, handling: performance.start_grip, time_to_100 })
}

/// The same stable order as the career, without loading its events or profile.
pub(crate) fn stock_catalogue(dir: &GameDir) -> Result<Vec<CatalogueCar>> {
    let attributes = shared::attributes(dir)?;
    let frontend = frontend_database(dir, &attributes)?;
    Ok(stable_catalogue(&frontend))
}

fn stable_catalogue(frontend: &Database) -> Vec<CatalogueCar> {
    career_cars::in_stable_order(career_cars::catalogue(frontend), &career_cars::vehicle_walk_order(frontend))
}

/// The attribute database with `GLOBAL/FE_ATTRIB.bin` added: the `frontend` collections of the car lot and the rap
/// sheet tables. The shared attribute database itself is not changed.
fn frontend_database(dir: &GameDir, attributes: &Database) -> Result<Database> {
    let mut db = Database::clone(attributes);
    let bytes = read_unwrapped(dir, career_cars::FE_ATTRIB_FILE)?;
    db.load(&bytes).with_context(|| format!("parsing {}", career_cars::FE_ATTRIB_FILE))?;
    Ok(db)
}

/// One Blacklist bin. `None` for a bin outside 1 to 15 (16 is the prologue, 18 to 21 are the side bins) and for a
/// count that is negative. Race keys with no race in `gameplay.races` are left out of the lists.
fn blacklist_bin(gameplay: &GameplayData, bin: &gameplay::Bin) -> Option<BinDef> {
    let number = u8::try_from(bin.number).ok().filter(|n| (FIRST_BIN..=LAST_BIN).contains(n))?;
    Some(BinDef {
        number,
        races: event_ids(gameplay, &bin.world_races),
        races_needed: u32::try_from(bin.required_races_won).ok()?,
        challenges_needed: u32::try_from(bin.required_challenges).ok()?,
        bounty_needed: u32::try_from(bin.required_bounty).ok()?,
        rival_events: event_ids(gameplay, &bin.boss_races),
    })
}

/// The event ids of the races with these collection keys, in order. Keys with no race are skipped.
fn event_ids(gameplay: &GameplayData, keys: &[u32]) -> Vec<String> {
    keys.iter().filter_map(|key| gameplay.races.iter().find(|race| race.key == *key)).map(race_event_id).collect()
}

/// The leaf name of the final race, `race_bin_01/epic_pursuit` (event `1.8.1`).
const FINAL_RACE_LEAF: &str = "epic_pursuit";

/// The event id the Blacklist uses for a race, from its data name: the first three numbers of the leaf name joined
/// with dots. `race_bin_10/10_2_1_sprint` gives `10.2.1`.
///
/// A leaf without three leading numbers gives the leaf name itself, except the final race: `race_bin_01/epic_pursuit` is
/// event `1.8.1` (`story-flow-2.md` section 5.1).
pub fn event_id(race_name: &str) -> String {
    let leaf = race_name.rsplit('/').next().unwrap_or(race_name);
    if leaf == FINAL_RACE_LEAF {
        return FINAL_RACE_EVENT.to_owned();
    }
    let parts: Vec<&str> = leaf.split('_').take(3).collect();
    let numeric = parts.len() == 3 && parts.iter().all(|part| is_number(part));
    if !numeric {
        return leaf.to_owned();
    }
    format!("{}.{}.{}", parts[0], parts[1], parts[2])
}

/// The event id of a race: the one it stores (`19.8.18`, the challenges and the side bins), else the one its data name
/// gives ([`event_id`]).
pub fn race_event_id(race: &gameplay::Race) -> String {
    race.event.clone().unwrap_or_else(|| event_id(&race.name))
}

/// Whether `race` is the race of `event` (the id [`race_event_id`] gives), without making the id when the race stores
/// one.
pub fn race_has_event(race: &gameplay::Race, event: &str) -> bool {
    match race.event.as_deref() {
        Some(stored) => stored == event,
        None => event_id(&race.name) == event,
    }
}

/// A non-empty run of ASCII digits.
fn is_number(text: &str) -> bool {
    !text.is_empty() && text.bytes().all(|b| b.is_ascii_digit())
}

/// One milestone. `None` when its bin is outside 1 to 15, its statistic is not one of the 30 tracked statistics, or
/// its bounty is negative.
fn milestone_def(milestone: &gameplay::Milestone) -> Option<MilestoneDef> {
    let bin = Some(milestone.bin).filter(|b| (FIRST_BIN..=LAST_BIN).contains(b))?;
    let stat = StatType::ALL.iter().copied().find(|stat| stat.name() == milestone.statistic)?;
    let bounty = u32::try_from(milestone.bounty).ok()?;
    Some(MilestoneDef { key: milestone.key, bin, stat, threshold: milestone.threshold, bounty })
}

/// One speed trap. The trap number is the trailing digits of the data name (`speedtraps/bin_01/speedtrap1` is trap
/// 1). The threshold and bounty come from the spec's table (`speedtrap::def_for`), not from the data row. `None` when
/// there is no trailing number or the table has no such trap (for example trap 3 of bin 15).
fn trap_def(trap: &gameplay::SpeedTrap) -> Option<SpeedTrapDef> {
    let index = trap_index(&trap.name)?;
    speedtrap::def_for(trap.bin, index, trap.key)
}

/// The trailing number of a data name's leaf.
fn trap_index(name: &str) -> Option<u8> {
    let leaf = name.rsplit('/').next()?;
    let digits: String = leaf.chars().rev().take_while(|c| c.is_ascii_digit()).collect();
    let digits: String = digits.chars().rev().collect();
    digits.parse().ok()
}

/// One car of the lot. `None` when the car has no name, no unlock rank or no class (the rules need all three).
///
/// The handle is the name hash (`vlt_hash` of the name). **[unconfirmed]** the spec does not say which handle a bought car
/// gets; the name hash is what the preset cars use. The vehicle key is the key of the `pvehicle` collection whose `frontend`
/// field names the car (the preset rides pair the same keys: `BL5` is the front-end `corvette_car` on the vehicle
/// `corvette`), and the name hash for a car no vehicle names. A negative price becomes 0 (the rules take a `u32`).
fn lot_car(car: &CatalogueCar) -> Option<LotCar> {
    let name = car.name.clone()?;
    let unlock_rank = car.unlock_rank?;
    let class = lot_class(car.class?);
    // The car's vehicle is the `pvehicle` collection that names it; a car no vehicle names keeps its own name's hash.
    let vehicle_key = car.vehicle.as_ref().map_or_else(|| vlt_hash(&name), |vehicle| vehicle.key);
    Some(LotCar {
        handle: vlt_hash(&name),
        vehicle_key,
        name,
        frontend_key: car.key,
        price: u32::try_from(car.price).unwrap_or(0),
        unlock_rank,
        for_sale: car.for_sale,
        class,
    })
}

/// The lot's class of a reader class. The root class is the rules' `Vehicles`.
fn lot_class(class: CarClass) -> LotClass {
    match class {
        CarClass::NorthAmerica => LotClass::NorthAmerica,
        CarClass::Europe => LotClass::Europe,
        CarClass::Japan => LotClass::Japan,
        CarClass::Root => LotClass::Vehicles,
    }
}

#[cfg(test)]
#[path = "data_tests.rs"]
mod tests;
