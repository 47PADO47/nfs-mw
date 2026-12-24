//! Carbon's own `smackable` collections (`GLOBAL/ATTRIBUTES.BIN`) for the props of its breakers: their masses, break
//! forces and engines as Carbon has them, under keys of their own. Spec: `docs/specs/carbon-breakers.md`.

use blackbox_attrib::{CollectionRef, Database, vlt_hash};

use super::own;
use crate::world::PropDynamics;
use crate::world::carbon::props::stand_in;

/// Carbon's general kinds of prop (the ancestors of its breakers' collections) and the one of this game's that sounds
/// like each. A collection sounds like the first of these, or of the props' stand-ins, among its ancestors.
const SOUNDS: [(&str, &str); 22] = [
    ("heavymetalobject", "largemetalobject"),
    ("heavymetaldetach", "largemetalobject"),
    ("immobilemetalobject", "hugemetalobject"),
    ("mediummetalobject", "mediummetalobject"),
    ("mediummetaldetach", "mediummetalobject"),
    ("lightmetalobject", "lightmetalobject"),
    ("lightmetaldetach", "lightmetalobject"),
    ("heavywoodenobject", "largewoodenobject"),
    ("heavywoodendetach", "largewoodenobject"),
    ("immobilewoodenobject", "largewoodenobject"),
    ("mediumwoodenobject", "mediumwoodenobject"),
    ("mediumwoodendetach", "mediumwoodenobject"),
    ("lightwoodenobject", "lightwoodenobject"),
    ("lightwoodendetach", "lightwoodenobject"),
    ("heavyconcreteobject", "heavyconcreteobject"),
    ("heavyconcretedetach", "heavyconcreteobject"),
    ("immobileconcretedetach", "heavyconcreteobject"),
    ("lightglassobject", "glass"),
    ("lightplasticobject", "lightplasticobject"),
    ("mediumplasticobject", "mediumplasticobject"),
    ("gassstation_parts", "gassstation_parts"),
    ("woodroof_frag", "woodroof_frag"),
];
/// What a collection with none of them sounds like.
const OTHER: &str = "largemetalobject";

/// The class of the collections.
pub const CLASS: &str = "smackable";

/// Carbon's collection `key` as this world reads it: Carbon's values, the engine `EventSequencer` names under its new
/// key, and the sound of this game's nearest kind of prop.
pub fn dynamics(db: &Database, key: u32) -> Option<PropDynamics> {
    let collection = db.collection_by_key(vlt_hash(CLASS), key)?;
    let mut dynamics = PropDynamics::read(collection)?;
    dynamics.event_sequencer = match dynamics.event_sequencer {
        0 => 0,
        engine => own(engine),
    };
    dynamics.sound_profile = sound(collection);
    grounded(&mut dynamics);
    Some(dynamics)
}

/// Carbon marks the big pieces of some structures (the T-Rex's top, the water tower) as passing through the world
/// without sinking out of it. This game's pieces move once spawned, so such a piece would fall through the ground and
/// vanish: it keeps the world's collisions instead, as this game's water tower has them. A piece that sinks keeps
/// Carbon's setting.
fn grounded(dynamics: &mut PropDynamics) {
    let sinks = dynamics.dropout[1] > 0.0;
    if dynamics.no_world_collisions && !sinks {
        dynamics.no_world_collisions = false;
    }
}

/// This game's collection whose sounds the prop makes.
pub fn sound(collection: CollectionRef<'_>) -> u32 {
    let sounds_like =
        |key: u32| SOUNDS.iter().find(|(carbon, _)| vlt_hash(carbon) == key).map(|(_, own)| vlt_hash(own));
    let mut at = Some(collection);
    while let Some(c) = at {
        if let Some(own) = stand_in(c.key()) {
            return own;
        }
        if let Some(own) = sounds_like(c.key()) {
            return own;
        }
        at = c.parent();
    }
    vlt_hash(OTHER)
}

/// The engine a collection runs, in Carbon's own keys.
pub fn engine(db: &Database, key: u32) -> Option<u32> {
    let collection = db.collection_by_key(vlt_hash(CLASS), key)?;
    collection.get_string_key("EventSequencer").map(|k| k.hash32).filter(|&k| k != 0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::car::mods::hinged::debris_dynamics;

    #[test]
    fn a_piece_that_does_not_sink_meets_the_ground() {
        let base = || PropDynamics { no_world_collisions: true, dropout: [0.0; 2], ..debris_dynamics(100.0, 0) };
        let mut piece = base();
        grounded(&mut piece);
        assert!(!piece.no_world_collisions);
        let mut debris = PropDynamics { dropout: [0.0, 4.0], ..base() };
        grounded(&mut debris);
        assert!(debris.no_world_collisions, "debris that sinks passes through as Carbon has it");
    }
}
