//! Player-triggered traffic in drag races. See docs/specs/drag-traffic.md.
use super::{Placement, collection, inherits, instances, key_array, key_field, name_of, placement, text};
use blackbox_attrib::{CollectionRef, Database, vlt_hash};
use glam::Vec3;

/// Most markers are spheres centred on the spawn. The crossing uses a separate pair of
/// planes on the player's route, one to call the vehicle and one to stop it.
#[derive(Debug, Clone, PartialEq)]
pub enum TrafficZone {
    Sphere(f32),
    Crossing(Box<[super::PlaneTrigger; 2]>),
}

#[derive(Debug, Clone, PartialEq)]
pub struct TrafficTrigger {
    pub key: u32,
    pub at: Placement,
    pub zone: TrafficZone,
    pub target: Vec3,
    pub speed_mps: f32,
    pub model: String,
    pub random: bool,
}

fn trigger(db: &Database, c: CollectionRef<'_>, random: bool) -> Option<TrafficTrigger> {
    if text(c, "AutoSpawnTriggerType").as_deref() != Some("traffic") {
        return None;
    }
    let character = collection(db, key_field(c, "TrafficCharacter")?)?;
    let model = text(character, "CarType")?;
    let marker = collection(db, key_field(c, "TargetMarker")?)?;
    let target = super::to_world(marker.get_vector3("Position")?);
    c.get_vector3("Position")?;
    let at = placement(c);
    let radius = c.get_f32("Radius")?;
    let speed_mps = c.get_f32("InitialSpeed")? * 0.44703;
    (at.position.is_finite()
        && at.heading_deg.is_finite()
        && target.is_finite()
        && radius.is_finite()
        && radius > 0.0
        && speed_mps.is_finite()
        && speed_mps >= 0.0)
        .then_some(TrafficTrigger {
            key: c.key(),
            at,
            zone: TrafficZone::Sphere(radius),
            target,
            speed_mps,
            model,
            random,
        })
}

/// Basic-race trigger handler 28. Other drag events have their own character scripts.
fn crossing(db: &Database, race: CollectionRef<'_>) -> Option<TrafficTrigger> {
    if race.get_str("EventID") != Some("1.7.3") {
        return None;
    }
    let path = name_of(race);
    let child = |suffix: &str| collection(db, vlt_hash(&format!("{path}/{suffix}")));
    let plane = |suffix| {
        let c = child(suffix)?;
        if !inherits(c, "planetrigger") {
            return None;
        }
        let p = super::planes::plane(c);
        (p.width.is_finite() && p.width > 0.0 && p.position.is_finite() && p.heading_deg.is_finite()).then_some(p)
    };
    let first = plane("traffic1/trigger1")?;
    let last = plane("traffic1/trigger2")?;
    let model = text(child("traffic1")?, "CarType")?;
    let spawn = child("traffic1/spawn")?;
    spawn.get_vector3("Position")?;
    let at = placement(spawn);
    let target = super::to_world(child("finish_marker")?.get_vector3("Position")?);
    (at.position.is_finite() && at.heading_deg.is_finite() && target.is_finite()).then_some(TrafficTrigger {
        key: first.key,
        at,
        zone: TrafficZone::Crossing(Box::new([first, last])),
        target,
        speed_mps: 30.0 * 0.44703,
        model,
        random: false,
    })
}

pub(super) fn read(db: &Database, race: CollectionRef<'_>) -> Vec<TrafficTrigger> {
    let keys = key_array(race, "RandomSpawnTriggers");
    if keys.is_empty() && race.get_str("TrafficPattern") != Some("drag") {
        return Vec::new();
    }
    let mut triggers: Vec<_> = keys.iter().filter_map(|&key| trigger(db, collection(db, key)?, true)).collect();
    let prefix = format!("{}/", name_of(race));
    let mut fixed: Vec<_> = instances(db)
        .filter(|c| !keys.contains(&c.key()) && inherits(*c, "trafficspawntrigger") && name_of(*c).starts_with(&prefix))
        .filter_map(|c| trigger(db, c, false))
        .collect();
    fixed.sort_by_key(|t| t.key);
    triggers.extend(fixed);
    triggers.extend(crossing(db, race));
    triggers
}

#[cfg(test)]
mod tests {
    use super::TrafficZone;

    #[test]
    #[ignore = "requires installed drag events and traffic characters"]
    fn installed_drag_traffic_keeps_both_the_pool_and_fixed_markers() {
        let dir = game_install::GameDir::open(std::env::var_os("NFSMW_GAME_DIR").unwrap()).unwrap();
        let data = crate::gameplay::load(&dir).unwrap();
        let races: Vec<_> = data.races.iter().filter(|r| !r.params.drag_traffic.is_empty()).collect();
        assert_eq!(races.len(), 11);
        let all: Vec<_> = races.iter().flat_map(|race| &race.params.drag_traffic).collect();
        assert_eq!(all.iter().filter(|t| matches!(t.zone, TrafficZone::Sphere(_))).count(), 197);
        assert_eq!(all.iter().filter(|t| matches!(t.zone, TrafficZone::Crossing(_))).count(), 1);
        assert_eq!(all.iter().filter(|t| t.random).count(), 194);
        let race = data.race_named("race_bin_01/1_7_3_drag").unwrap();
        assert_eq!(race.params.drag_traffic.len(), 28);
        let truck = race.params.drag_traffic.last().unwrap();
        let TrafficZone::Crossing(pair) = &truck.zone else { panic!("missing plane crossing") };
        assert_eq!(truck.model, "semib");
        assert!(!truck.random);
        assert!(pair[0].position.distance(pair[1].position) > 50.0);
        assert!(truck.at.position.distance(pair[0].position) > 100.0);
        assert!(truck.target.distance(truck.at.position) > 100.0);
        let first = &race.params.drag_traffic[0];
        assert_eq!(first.model, "traftaxi");
        assert_eq!(first.zone, TrafficZone::Sphere(220.0));
        assert!((first.speed_mps - 13.4109).abs() < 0.001);
        assert!(first.at.position.distance(first.target) > 100.0);
    }
}
