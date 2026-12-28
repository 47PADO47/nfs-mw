//! The rep points and the cost to state of a chase (`docs/specs/ai-pursuit-heat.md` sections 5.1, 5.2 and 5.4): the
//! running totals the career banks when the chase ends and the HUD shows while it runs. Child of `police`, so it reads
//! the police state directly. The rates and the destruction points come from the track's `RepTable`.

use nfsmw_data::pursuit::RepTable;

use super::{Police, bounty_fixes};

/// Seconds of chase per step of the normal rep points: the code steps every 10 s (spec 5.1).
const STEP_SECS: f32 = 10.0;
/// The highest destruction multiplier (spec 5.1).
const MAX_MULTIPLIER: u32 = 3;
/// Cost to state of one cop car destroyed (spec 5.4).
const COST_COP_DESTROYED: u32 = 5000;
/// Cost to state of one cop car damaged (spec 5.4).
const COST_COP_DAMAGED: u32 = 250;
/// Cost to state of one roadblock deployed (spec 5.4).
const COST_ROADBLOCK: u32 = 500;
/// Cost to state of one roadblock prop deployed (`mNumSpikeStripsDeployed` counts every prop, spec 5.4).
const COST_PROP: u32 = 250;
/// Cost to state of one helicopter spawned (spec 5.4).
const COST_HELICOPTER: u32 = 2000;

/// The latest cop car wrecked in a chase, as the HUD's takedown line tells it (`docs/specs/hud-pursuit-takedown.md`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Takedown {
    /// The chase's cop cars wrecked, this one included: a new count is a new takedown.
    pub count: u32,
    /// The car's vehicle name, lower case (`copmidsize`).
    pub car: String,
    /// The destruction points of the car at the chase's heat, before the multiplier.
    pub points: u32,
    /// The destruction multiplier it was wrecked at, 1 to 3.
    pub multiplier: u32,
    /// The vehicle whose line the HUD shows: the car itself, or another car's line by the bounty fixes.
    pub line_car: String,
}

impl Takedown {
    /// The bounty it added: its points times the multiplier.
    pub fn bounty(&self) -> u32 {
        self.points.saturating_mul(self.multiplier)
    }
}

/// The running totals of one chase. [`RepState::reset`] clears them when a chase starts and keeps the table.
#[derive(Debug, Default)]
pub(super) struct RepState {
    pub(super) costs: super::super::tally::PursuitCostTally,
    pub(super) traffic_contacts: std::collections::BTreeSet<u32>,
    pub(super) prop_contacts: std::collections::BTreeSet<u32>,
    /// The rates and destruction points of the track.
    table: RepTable,
    /// Cop cars wrecked in the chase.
    cops_destroyed: u32,
    /// Normal rep points: the chase's time in sight.
    normal: u32,
    /// Destruction rep points.
    destroyed: u32,
    /// Cost to state.
    cost: u32,
    /// Cop cars damaged, as last counted.
    cops_damaged: u32,
    /// The destruction multiplier: 1 at the first kill of a window, up to `MAX_MULTIPLIER` while the window runs.
    multiplier: u32,
    /// Seconds left in the destruction window (`DestroyCopBonusTime` from the last kill).
    window_secs: f32,
    /// The latest cop car wrecked in the chase.
    takedown: Option<Takedown>,
}

impl RepState {
    pub(super) fn hash_into(&self, hash: &mut crate::scenes::world::StateHasher) {
        for value in [
            self.normal,
            self.destroyed,
            self.cost,
            self.cops_destroyed,
            self.cops_damaged,
            self.multiplier,
            self.costs.traffic_hits,
            self.costs.patrol_cars,
            self.costs.support_cars,
            self.costs.helicopters,
            self.costs.property_value,
            self.costs.property_count,
        ] {
            hash.u32(value);
        }
        hash.f32(self.window_secs);
        for contacts in [&self.traffic_contacts, &self.prop_contacts] {
            hash.u64(contacts.len() as u64);
            for &id in contacts {
                hash.u32(id);
            }
        }
    }
    /// Clears the totals for a new chase, keeping the table.
    pub(super) fn reset(&mut self) {
        let table = std::mem::take(&mut self.table);
        *self = Self { table, ..Self::default() };
    }

    /// The rep points banked so far: normal and destruction.
    fn points(&self) -> u32 {
        self.normal.saturating_add(self.destroyed)
    }

    /// Runs the destruction window down by `dt` seconds.
    fn tick_window(&mut self, dt: f32) {
        self.window_secs = (self.window_secs - dt).max(0.0);
    }

    /// A cop car was wrecked: counted, costed, and its points times the multiplier. A kill while the window runs raises
    /// the multiplier by one, up to the maximum; otherwise it is x1. The window restarts. Returns the points added.
    fn wreck(&mut self, points: u32, window_secs: f32) -> u32 {
        self.multiplier = match self.window_secs > 0.0 {
            true => (self.multiplier + 1).min(MAX_MULTIPLIER),
            false => 1,
        };
        self.window_secs = window_secs;
        self.cops_destroyed = self.cops_destroyed.saturating_add(1);
        self.cost = self.cost.saturating_add(COST_COP_DESTROYED);
        let gained = points.saturating_mul(self.multiplier);
        self.destroyed = self.destroyed.saturating_add(gained);
        gained
    }

    /// The chase's time moved from `before` to `after` seconds in sight: the normal points of each 10 s step crossed.
    fn time_in_sight(&mut self, before: f32, after: f32, per_step: u32) {
        let steps = steps_crossed(before, after);
        self.normal = self.normal.saturating_add(steps.saturating_mul(per_step));
    }

    /// The cop cars damaged so far is `count`: each one not yet counted costs `COST_COP_DAMAGED`.
    fn damaged_to(&mut self, count: u32) {
        let new = count.saturating_sub(self.cops_damaged);
        self.cost = self.cost.saturating_add(new.saturating_mul(COST_COP_DAMAGED));
        self.cops_damaged = count;
    }

    /// Adds `amount` to the cost to state.
    pub(super) fn add_cost(&mut self, amount: u32) {
        self.cost = self.cost.saturating_add(amount);
    }
}

/// The 10 s steps of chase crossed going from `before` to `after` seconds: the multiples of the step in (before, after].
/// Nothing when time does not move forward or a value is not a number.
pub(super) fn steps_crossed(before: f32, after: f32) -> u32 {
    if after.is_nan() || before.is_nan() || after <= before {
        return 0;
    }
    let steps = (after / STEP_SECS).floor() - (before / STEP_SECS).floor();
    steps.max(0.0) as u32
}

impl Police {
    pub(in crate::scenes::world::ai) fn hash_costs(&self, hash: &mut crate::scenes::world::StateHasher) {
        self.rep.hash_into(hash);
    }
    /// Sets the rep rates and destruction points of the track (read once per track).
    pub fn set_rep_table(&mut self, table: RepTable) {
        self.rep.table = table;
    }

    /// A cop car or the helicopter of type `car` (lower-case name) was wrecked in the chase. Only a chase counts it:
    /// its rep points at the chase's heat, times the multiplier, and its cost to state. The bounty fixes (on unless the
    /// F8 option turns them off) change which points it reads and how long the window runs (`bounty_fixes.rs`).
    pub fn record_wreck(&mut self, car: &str) {
        // In a race that is not a pursuit event a wrecked cop is not counted and pays nothing.
        let Some(level) = self.level().filter(|_| self.stats_accumulate()) else { return };
        let fixed = self.bounty_fixes();
        let raw = self.rep.table.destroy_points(car, bounty_fixes::points_entry(level, fixed));
        let points = bounty_fixes::points(raw, fixed);
        let window = bounty_fixes::window_secs(self.rep.table.rate(level).destroy_bonus_secs, fixed);
        self.rep.wreck(points, window);
        let (count, multiplier) = (self.rep.cops_destroyed, self.rep.multiplier);
        let line_car = bounty_fixes::line_car(car, fixed).to_owned();
        self.rep.takedown = Some(Takedown { count, car: car.to_owned(), points, multiplier, line_car });
    }

    /// The latest cop car wrecked in the chase; kept after it ends until the next chase begins.
    pub fn last_takedown(&self) -> Option<&Takedown> {
        self.rep.takedown.as_ref()
    }

    /// The chase's clock moved from `before` by `dt` seconds (called as the pursuit time advances). Runs the destruction
    /// window down, and banks the normal points while the cops see the player and the player is not busted.
    pub(super) fn tick_rep(&mut self, before: f32, dt: f32, seen: bool, level: u32) {
        self.rep.tick_window(dt);
        if !seen || self.is_busted() {
            return;
        }
        let per_step = self.rep.table.rate(level).per_ten_seconds;
        self.rep.time_in_sight(before, before + dt, per_step);
    }

    /// The cop cars damaged so far in the chase, counted by the world each frame.
    pub fn note_cops_damaged(&mut self, count: u32) {
        if self.stats_accumulate() {
            self.rep.damaged_to(count);
        }
    }

    /// A roadblock was deployed in the chase: its cost to state.
    pub(super) fn on_roadblock(&mut self) {
        if self.heat.is_none() {
            return;
        }
        self.rep.add_cost(COST_ROADBLOCK);
    }

    /// `count` roadblock props (sawhorses and spike strips alike) were deployed: their cost to state (spec 5.4).
    pub(super) fn on_roadblock_props(&mut self, count: u32) {
        if self.heat.is_none() {
            return;
        }
        self.rep.add_cost(COST_PROP.saturating_mul(count));
    }

    /// A helicopter joined the chase: its cost to state.
    pub(super) fn on_helicopter(&mut self) {
        if self.heat.is_none() {
            return;
        }
        self.rep.add_cost(COST_HELICOPTER);
        self.rep.costs.helicopters = self.rep.costs.helicopters.saturating_add(1);
    }

    /// The cop cars wrecked in the chase.
    pub fn cops_destroyed(&self) -> u32 {
        self.rep.cops_destroyed
    }

    pub(in crate::scenes::world::ai) fn damaged_count(&self) -> u32 {
        self.rep.cops_damaged
    }

    /// The rep points of the chase so far: the pending bounty (normal plus destruction).
    pub fn rep_points(&self) -> u32 {
        self.rep.points()
    }

    /// The normal rep points of the chase so far (the time in sight).
    pub fn rep_normal_points(&self) -> u32 {
        self.rep.normal
    }

    /// The destruction rep points of the chase so far.
    pub fn rep_destroyed_points(&self) -> u32 {
        self.rep.destroyed
    }

    /// The cost to state of the chase so far.
    pub fn cost_to_state(&self) -> u32 {
        self.rep.cost
    }
}

#[cfg(test)]
#[path = "rep_tests.rs"]
mod tests;
