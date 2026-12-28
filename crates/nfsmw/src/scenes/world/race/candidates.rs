//! Match generic opponent models to the driver before staging their hardware.
//! See docs/specs/career-racer-matching.md.

use blackbox_attrib::{Database, Value};
use blackbox_roads::{RandomSource, SplitMix};
use nfsmw_data::car::physics::ratings::RatingBook;

use super::setup::Opponent;
use crate::scenes::world::WorldScene;

const ELIGIBLE_FOR_GRID: u32 = 0x6df0_abfe;
const FIELD_MODELS: usize = 3;

/// The original tests the range of all three rating axes, then the vehicle flag.
/// The car lot hides some eligible cars and also lists ineligible ones.
fn candidates(db: &Database, book: &RatingBook, folders: &[String], ratings: [f32; 3]) -> Vec<String> {
    let upper = ratings.map(|r| (r + 0.2).clamp(0.0, 1.0));
    db.collections_of("pvehicle")
        .filter_map(|vehicle| {
            if !vehicle.get_by_key(ELIGIBLE_FOR_GRID).and_then(Value::as_bool).unwrap_or(false) {
                return None;
            }
            let name = vehicle.name()?;
            let endpoints = book.for_car(name)?;
            if !(0..3).all(|i| endpoints.stock[i] <= upper[i] && endpoints.maximum[i] >= 0.0) {
                return None;
            }
            folders.iter().find(|f| f.eq_ignore_ascii_case(name)).cloned()
        })
        .collect()
}

fn assign(pool: &mut [String], opponents: &mut [Opponent], seed: u32) {
    let count = pool.len().min(FIELD_MODELS);
    if count == 0 {
        return;
    }
    // An independent stream keeps this shuffle from changing traffic and shortcut rolls.
    let mut random = SplitMix(u64::from(seed));
    for i in 0..pool.len() {
        pool.swap(i, random.index(pool.len()));
    }
    for (i, racer) in opponents.iter_mut().enumerate() {
        racer.car.get_or_insert_with(|| pool[i % count].clone());
    }
}

impl WorldScene {
    pub(super) fn assign_opponent_cars(&self, opponents: &mut [Opponent]) {
        if opponents.iter().all(|r| r.car.is_some()) {
            return;
        }
        let Some(driver) = self.players.lead() else { return };
        let Ok(book) = RatingBook::load(&self.dir) else { return };
        let Some(endpoints) = book.for_car(&driver.car_name) else { return };
        let ratings = endpoints.rating(driver.performance);
        let mut pool = candidates(self.physics.database(), &book, &nfsmw_data::car::list(&self.dir), ratings);
        assign(&mut pool, opponents, self.rules.name_seed());
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn three_choices_cycle_and_an_authored_model_keeps_its_slot() {
        let mut pool: Vec<_> = ["a", "b", "c", "d", "e"].map(str::to_owned).into();
        let rival = Opponent { name: String::new(), name_label: None, skill: 1.0, bias: 0.0, car: None, start: None };
        let mut field = vec![rival; 7];
        field[4].car = Some("preset".into());
        assign(&mut pool, &mut field, 34);
        assert_eq!(field[0].car, field[3].car);
        assert_eq!(field[0].car, field[6].car);
        assert_ne!(field[0].car, field[1].car);
        assert_eq!(field[4].car.as_deref(), Some("preset"));
        assert_eq!(field[2].car, field[5].car);
    }
    #[test]
    #[ignore = "requires installed career vehicle and physics tables"]
    fn installed_punto_field_matches_the_pc_candidate_set() {
        let dir = game_install::GameDir::open(std::env::var_os("NFSMW_GAME_DIR").unwrap()).unwrap();
        let data = nfsmw_data::car::physics::PhysicsData::load(&dir).unwrap();
        let book = RatingBook::load(&dir).unwrap();
        let rating = book.for_car("PUNTO").unwrap().stock;
        let mut pool = candidates(data.database(), &book, &nfsmw_data::car::list(&dir), rating);
        pool.sort();
        eprintln!("Punto {rating:?}, candidates {pool:?}");
        assert_eq!(pool, ["A3", "A4", "COBALTSS", "GTI", "IS300", "PUNTO", "TT"]);
    }
}
