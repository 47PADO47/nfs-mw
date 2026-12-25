//! The busted meter of the chase, as the world feeds it: the nearest cop on the player's height, the speed under which
//! the heat busts the player, and the timer that ends the pursuit. The timer rules are in `blackbox_pursuit::busted`;
//! this file reads the world and applies the outcome. The constants come from the Bartender file (the bust rules) and
//! the FairBusts file (the reset penalty), see `crate::settings`. Child of `police`, so it reads the police state
//! directly. Spec: `docs/specs/ai-pursuit.md` sections 4.4 and 5, `docs/specs/fairbusts-reset.md`.

use super::*;
use blackbox_pursuit::Infraction;
use blackbox_pursuit::busted::{BustInput, BustTuning, height_matches};

// The bust sequence after the meter fills (`docs/specs/busted-sequence.md`): the arrest scene, the flow and the ticket.
mod arrest;
mod flow;

pub(super) use flow::{BustFlow, BustReport, Payment};

/// Seconds of the post-reset blink after a manual reset: the player flashes (the reset penalty applies) while it runs.
/// A reset sets the invulnerability timer to 2 s (`docs/specs/vehicle-rigid-body.md` section 7).
pub const RESET_BLINK: f32 = 2.0;

/// The busted timer's fill and drain rates, per second: net +1 filling and -2 draining (`docs/specs/ai-pursuit.md`
/// section 5.1). Not configurable.
const FILL_RATE: f32 = 1.0;
const DRAIN_RATE: f32 = 2.0;

impl Police {
    /// The busted timer's constants: the bust rules from the Bartender file and the reset penalty from FairBusts.
    pub fn bust_tuning(&self) -> BustTuning {
        let rules = self.settings().busted;
        let penalty = self.reset_penalty();
        BustTuning {
            timeout: rules.timeout,
            reach: rules.reach,
            flashing_reach: penalty.reach,
            height_gate: rules.height_gate,
            fill_rate: FILL_RATE,
            drain_rate: DRAIN_RATE,
            flashing_multiplier: penalty.multiplier,
            flashing_speed_gate: penalty.speed_gate,
        }
    }

    /// The speed under which the player is busted at `level`, metres per second.
    pub fn bust_speed(&self, level: u32) -> f32 {
        let configured = self.settings().bust_speed_mps(level);
        let stock = crate::settings::bartender::vanilla::BUST_SPEED_KPH[(level as usize).clamp(1, 10) - 1] / 3.6;
        match configured == stock {
            true => self.level_tuning(level).map_or(configured, |row| row.bust_speed_kmh / 3.6),
            false => configured,
        }
    }

    /// Advances the busted timer one frame. Returns `true` on the frame the player is busted; the world then ends the
    /// pursuit. Nothing runs without a chase on.
    pub(super) fn tick_busted(&mut self, dt: f32, pursuing: bool, input: BustInput) -> bool {
        if !pursuing || self.heat.is_none() || self.busted_hold {
            return false;
        }
        let tuning = self.bust_tuning();
        self.busted.update(dt, &input, &tuning)
    }

    /// The busted meter, 0 to 1 (1 once busted); it keeps its value after the chase ends, until the next chase.
    pub fn busted_meter(&self) -> f32 {
        self.busted.meter(&self.bust_tuning())
    }

    pub fn set_heli_camera(&mut self, camera: Option<blackbox_pursuit::helicopter::camera::Camera>) {
        self.heli_camera = camera;
    }

    /// Holds the busted meter where it is (a cinematic moment plays): the timer neither fills nor drains.
    pub fn hold_busted(&mut self, hold: bool) {
        self.busted_hold = hold;
    }

    /// Whether the player cannot be busted now (the world says every step, `TrafficWorld::note_bust_grace`).
    pub fn set_bust_grace(&mut self, grace: bool) {
        self.bust_grace = grace;
    }

    /// A manual reset (the player's reset key) starts the post-reset blink.
    pub fn note_manual_reset(&mut self) {
        self.reset_blink = RESET_BLINK;
    }

    /// Whether the player is flashing: the post-reset blink is on.
    pub fn flashing(&self) -> bool {
        self.reset_blink > 0.0
    }

    /// Whether the player has been busted in the chase (until the next chase starts). The arrest scene and the
    /// bust rewards read this.
    #[allow(dead_code)] // read by the arrest scene (E8f), not built yet
    pub fn is_busted(&self) -> bool {
        self.busted.is_busted() || self.bust.active()
    }

    /// Starts the bust sequence for the bust that just happened: the infractions so far are the ticket. The chase is in
    /// free roam (the port has no race mode yet). `roll` in `0..1` picks the arrest scene.
    pub(super) fn start_bust(&mut self, roll: f32) -> bool {
        let report = BustReport::from_log(&self.infractions, &self.settings.fines);
        // The chooser's "class" is the perp's heat, cut to a whole number (`nis-player.md` section 2.2) [decomp].
        let class = arrest::class_of_heat(self.heat_value());
        let started = self.bust.start(self.pursuit_context().bust_restarts, class, roll, report);
        log::info!("busted: arrest scene {}", self.bust.arrest_scene().unwrap_or("none"));
        started
    }

    /// Advances the bust sequence's clock one frame.
    pub(super) fn tick_bust(&mut self, dt: f32) {
        let _ = self.bust.tick(dt);
    }
}

impl super::super::TrafficWorld {
    /// Only the pursuit's roadblock query can add a parked unit to the bust distance.
    fn matched_cops(&self, at: Vec3) -> impl Iterator<Item = Vec3> + '_ {
        let gate = self.police.bust_tuning().height_gate;
        let hidden = self.hidden_from_cars();
        self.cars
            .iter()
            .filter(move |car| {
                car.sight_active()
                    && match car.is_roadblock() {
                        true => !hidden && car.is_live_police(),
                        false => car.is_cop(),
                    }
            })
            .map(|car| car.avoidable().position)
            .filter(move |position| height_matches(position.y - at.y, gate))
    }

    pub(super) fn nearest_matched_cop(&self, at: Vec3) -> f32 {
        self.matched_cops(at).map(|pos| horizontal(pos - at).length()).fold(f32::INFINITY, f32::min)
    }

    /// The pursuit camera frames the same unit used by the bust meter.
    pub fn nearest_matched_cop_position(&self, at: Vec3) -> Option<Vec3> {
        self.matched_cops(at).min_by(|a, b| horizontal(*a - at).length().total_cmp(&horizontal(*b - at).length()))
    }

    /// The busted meter for the HUD, 0 to 1.
    pub fn busted_meter(&self) -> f32 {
        self.police.busted_meter()
    }

    /// Whether the player has been busted in the current or last chase.
    #[allow(dead_code)] // read by the arrest scene (E8f), not built yet
    pub fn is_busted(&self) -> bool {
        self.police.is_busted()
    }

    /// The arrest scene the bust asks the world to play as a NIS, once: the world answers with
    /// [`TrafficWorld::arrest_scene_over`] when it ends or cannot play (`busted-sequence.md` section 4).
    pub fn take_arrest_request(&mut self) -> Option<&'static str> {
        self.police.bust.take_arrest_request()
    }

    /// The arrest scene is over, whether it ended or could not play: the bust goes on to its ticket in free roam, or
    /// ends in a race. Does nothing when no arrest scene is playing.
    pub fn arrest_scene_over(&mut self) {
        let _ = self.police.bust.arrest_scene_over();
    }

    /// A bust in a race has had its arrest scene: `true` once, when the restart menu is due.
    pub fn take_race_bust(&mut self) -> bool {
        self.police.bust.take_race_bust()
    }

    /// The bust sequence's ticket, once, when the front end should show it: this chase's infractions and their fines.
    pub fn take_bust_ticket(&mut self) -> Option<Vec<(Infraction, u32)>> {
        let report = self.police.bust.take_request()?;
        Some(report.lines.iter().map(|line| (line.infraction, line.fine)).collect())
    }

    /// The infractions of the chase that is being paid for, in HUD order (the ticket's lines). Read before the payment.
    pub fn bust_infractions(&self) -> Vec<Infraction> {
        self.police.infractions().iter().collect()
    }

    /// The player pays the bust's fines (`marker`: with a marker). `markers` is the Get Out of Jail Free stock; a
    /// marker needs one. `true` when the bust took the payment. A cash payment sets the heat to 1.0; a marker leaves
    /// it (`career-economy-flows.md` 6.1).
    pub fn pay_bust(&mut self, marker: bool, markers: u32) -> bool {
        let payment = if marker { Payment::Marker } else { Payment::Cash };
        if self.police.bust.pay(payment, markers).is_err() {
            return false;
        }
        if !marker {
            self.police.carried_heat = 1.0;
        }
        self.police.busted.reset();
        self.police.cooldown = Cooldown::default();
        self.police.reset_blink = 0.0;
        self.cars.retain(|car| !car.is_police());
        // The original restarts the world after the ticket, which locks the cops out again.
        self.lock_out_cops();
        true
    }

    /// The player controls remain held through the arrest scene and the unpaid ticket.
    pub fn arrest_active(&self) -> bool {
        self.police.bust.active()
    }

    pub fn cooldown_shown(&self) -> bool {
        self.police.cooldown.is_shown()
    }

    pub fn pursuit_time(&self) -> f32 {
        self.police.pursuit_time
    }

    /// Whether the chase's statistics run ([`super::PursuitContext::stats_accumulate`]).
    pub fn chase_counted(&self) -> bool {
        self.police.stats_accumulate()
    }

    /// Signed proximity/arrest warning consumed by the authored five-part pursuit bar.
    pub fn pursuit_meter(&self, position: Vec3, speed: f32) -> f32 {
        use blackbox_pursuit::busted::meter::{MeterInput, MeterTuning};
        let at = Vec3::from_array(space::to_physics(position));
        let distance = self
            .cars
            .iter()
            .filter(|car| car.is_cop() || (car.is_roadblock() && car.is_live_police()))
            .map(|car| car.avoidable().position.distance(at))
            .fold(f32::INFINITY, f32::min);
        let level = self.police.level().unwrap_or_else(|| self.police.patrol_heat());
        let input = MeterInput {
            distance,
            speed: speed.abs(),
            slow_speed: self.police.bust_speed(level),
            since_seen: self.police.cooldown.since_seen(),
            evade: self.police.evade_level(),
        };
        let tuning = MeterTuning {
            bust_dead_zone: 35.0,
            evade_dead_zone: 50.0,
            front_sight: self
                .police
                .level_tuning(level)
                .map_or(blackbox_pursuit::sight::ranges(level).0, |row| row.front_los),
            warning_speed: 100.0 / 3.6,
            neutral_speed: 70.0 * super::super::traffic::MPH,
            fresh_sighting: 0.29,
            sight_grace: blackbox_pursuit::cooldown::TUNING.grace,
        };
        self.police.busted.display_meter(input, &self.police.bust_tuning(), &tuning)
    }

    /// Whether the busted overlay (`BUSTED_OVERLAY.fng`) is up: the arrest shot has run and its time has not.
    pub fn busted_overlay(&self) -> bool {
        self.police.bust.overlay_shown()
    }
}

#[cfg(test)]
mod bust_sequence_tests {
    use super::*;

    #[test]
    fn a_bust_runs_its_clock_hands_the_ticket_over_once_and_takes_the_payment() {
        let mut police = Police::default();
        assert!(police.start_bust(0.0), "a bust starts");
        assert!(!police.bust.overlay_shown());
        police.tick_bust(flow::SHOT_SECS + 0.1);
        assert!(!police.bust.overlay_shown(), "the arrest scene does not invent an overlay stage");
        assert!(police.bust.take_arrest_request().is_some(), "the shot asks for the arrest scene");
        assert!(police.bust.take_request().is_none(), "no ticket while the scene is to be answered");
        assert!(police.bust.arrest_scene_over().is_some(), "the scene could not play: the hold is spent");
        assert!(police.bust.take_request().is_some(), "the ticket is up for the front end");
        assert!(police.bust.take_request().is_none(), "and handed over once");
        assert!(police.bust.pay(Payment::Cash, 0).is_ok(), "the payment is taken on the ticket");
    }
}
