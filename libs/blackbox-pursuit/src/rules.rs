//! The detection rules: which telemetry is an infraction. Each rule is a pure function of what the caller
//! measured this frame, so the thresholds can be tested without a world.

use crate::infraction::Infraction;

/// Closing speed (m/s) above which a hit on another car counts at all.
pub const HIT_AND_RUN_CLOSING: f32 = 4.0;
/// Distance (m) to the nearest cop within which a hit counts while the cops see the player.
pub const COP_NEAR: f32 = 25.0;
/// Height difference (m) beyond which a cop is on another level (a road under or over the player's deck): it does not
/// count as near. Unconfirmed design value; the install's figure is not read yet.
pub const COP_LEVEL_GATE: f32 = 8.0;

/// Whether a cop's height difference from the player (m, either sign) puts it on the player's level.
pub fn on_level(height_difference: f32) -> bool {
    height_difference.abs() <= COP_LEVEL_GATE
}

/// What a contact struck.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Target {
    Traffic,
    Cop,
    /// A breakable object (a fence, a sign, a stall).
    Breakable,
}

/// A hit the player meant (its car closed in faster than the other thing did), and the chase at that moment.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Contact {
    pub target: Target,
    /// A chase is on.
    pub in_pursuit: bool,
    /// The nearest cop can see the player.
    pub cop_sees: bool,
    /// Distance to the nearest cop, metres.
    pub nearest_cop: f32,
    /// The hit is the first that damages this cop.
    pub first_damage: bool,
}

/// The infraction a contact is, if any. A cop hit is assault; traffic and breakables need the cops to see the
/// player and the nearest cop to be close. Traffic and cops hit at up to [`HIT_AND_RUN_CLOSING`] are no contact.
pub fn contact_infraction(contact: &Contact) -> Option<Infraction> {
    if !contact.in_pursuit {
        return None;
    }
    match contact.target {
        Target::Cop if contact.first_damage => Some(Infraction::Assault),
        Target::Cop => None,
        Target::Traffic if watched(contact) => Some(Infraction::HitAndRun),
        Target::Traffic => None,
        Target::Breakable if watched(contact) => Some(Infraction::DamageToProperty),
        Target::Breakable => None,
    }
}

fn watched(contact: &Contact) -> bool {
    contact.cop_sees && contact.nearest_cop < COP_NEAR
}

/// The speeds (m/s) over which a chased player commits each speeding infraction.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SpeedLimits {
    /// [`Infraction::Racing`], which the game words as plain speeding.
    pub racing: f32,
    /// [`Infraction::Speeding`], which the game words as excessive speeding.
    pub speeding: f32,
    /// [`Infraction::RecklessDriving`].
    pub reckless: f32,
}

impl Default for SpeedLimits {
    fn default() -> Self {
        Self { racing: 67.0, speeding: 80.5, reckless: 89.4 }
    }
}

/// The speeding infractions of this moment, slowest first: each limit the player's speed (m/s, either direction) is
/// over, while the nearest cop is close. The cops need not see the player.
pub fn speeding(speed: f32, nearest_cop: f32, limits: &SpeedLimits) -> impl Iterator<Item = Infraction> + use<> {
    let kinds = [
        (limits.racing, Infraction::Racing),
        (limits.speeding, Infraction::Speeding),
        (limits.reckless, Infraction::RecklessDriving),
    ];
    let near = nearest_cop < COP_NEAR;
    kinds.into_iter().filter(move |(limit, _)| near && speed.abs() > *limit).map(|(_, infraction)| infraction)
}

/// Off road: the player is not on a legal road, the cops see it, and the nearest cop is close.
pub fn off_road(on_legal_road: bool, cop_sees: bool, nearest_cop: f32) -> bool {
    !on_legal_road && cop_sees && nearest_cop < COP_NEAR
}

/// Resisting arrest: the cops lost sight of the player this frame (the chase starts to cool down).
pub fn lost_sight(seen_before: bool, seen_now: bool) -> bool {
    seen_before && !seen_now
}

#[cfg(test)]
mod tests {
    use super::*;

    fn contact(target: Target) -> Contact {
        Contact { target, in_pursuit: true, cop_sees: true, nearest_cop: 10.0, first_damage: true }
    }

    #[test]
    fn a_deliberate_hit_on_a_cop_that_damages_it_for_the_first_time_is_assault() {
        assert_eq!(contact_infraction(&contact(Target::Cop)), Some(Infraction::Assault));
        let again = Contact { first_damage: false, ..contact(Target::Cop) };
        assert_eq!(contact_infraction(&again), None);
    }

    #[test]
    fn traffic_hit_needs_a_watching_cop() {
        assert_eq!(contact_infraction(&contact(Target::Traffic)), Some(Infraction::HitAndRun));
        let unseen = Contact { cop_sees: false, ..contact(Target::Traffic) };
        assert_eq!(contact_infraction(&unseen), None);
        let far = Contact { nearest_cop: COP_NEAR, ..contact(Target::Traffic) };
        assert_eq!(contact_infraction(&far), None, "25 m is out");
    }

    #[test]
    fn breakables_need_only_the_watching_cop() {
        assert_eq!(contact_infraction(&contact(Target::Breakable)), Some(Infraction::DamageToProperty));
        let unseen = Contact { cop_sees: false, ..contact(Target::Breakable) };
        assert_eq!(contact_infraction(&unseen), None);
    }

    #[test]
    fn contacts_outside_a_chase_are_not_infractions() {
        let no_chase = Contact { in_pursuit: false, ..contact(Target::Traffic) };
        assert_eq!(contact_infraction(&no_chase), None);
    }

    #[test]
    fn each_speeding_infraction_has_its_own_strict_limit_and_needs_a_cop_near() {
        use Infraction::{Racing, RecklessDriving, Speeding};
        let at = |speed, cop| speeding(speed, cop, &SpeedLimits::default()).collect::<Vec<_>>();
        assert_eq!(at(67.0, 10.0), []);
        assert_eq!(at(67.1, 10.0), [Racing]);
        assert_eq!(at(-81.0, 10.0), [Racing, Speeding], "reverse counts");
        assert_eq!(at(90.0, 24.9), [Racing, Speeding, RecklessDriving]);
        assert_eq!(at(90.0, COP_NEAR), [], "no cop close by");
    }

    #[test]
    fn off_road_needs_the_cops_watching_close_by() {
        assert!(off_road(false, true, 10.0));
        assert!(!off_road(true, true, 10.0));
        assert!(!off_road(false, false, 10.0));
        assert!(!off_road(false, true, 40.0));
    }

    #[test]
    fn a_cop_twenty_metres_up_or_down_is_not_on_the_level() {
        assert!(on_level(0.5));
        assert!(on_level(-COP_LEVEL_GATE));
        assert!(!on_level(20.0), "a cop on the deck above");
        assert!(!on_level(-20.0), "a cop on the road below");
    }

    #[test]
    fn losing_sight_is_the_edge_not_the_state() {
        assert!(lost_sight(true, false));
        assert!(!lost_sight(false, false));
        assert!(!lost_sight(true, true));
    }
}
