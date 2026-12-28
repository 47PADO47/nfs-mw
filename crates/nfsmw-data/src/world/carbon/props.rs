//! What Carbon's props do when hit. A placement names its `smackable` collection by key; most of Carbon's collections
//! have the name, and so the key, of one of this game's, and those keep it. For the rest, the kinds of prop Carbon has
//! and this game has not, [`KINDS`] picks the nearest of this game's: the one Rockport gives the same kind of prop.
//! Carbon's own attributes file has a later layout than this game's reader knows.

use blackbox_attrib::vlt_hash;
use blackbox_scenery::ObjectSpawner;

/// Carbon's collection and this game's that stands in for it.
const KINDS: [(&str, &str); 33] = [
    // Road signs, chevrons and median poles: Rockport's are medium metal posts.
    ("signpost", "mediummetalpost"),
    ("ironpole", "mediummetalpost"),
    // Street lamps and the posts of maps and signs.
    ("streetlight", "largemetalpost"),
    ("gettystationstrut", "largemetalpost"),
    // Rockport's garbage bins are dumpsters.
    ("trashbin", "dumpster"),
    ("scaffoldpipe", "scaffolding"),
    ("thickscaffold", "scaffolding"),
    ("thickscaffold_petro", "scaffolding"),
    // What holds up a roof, a sign or a truck's load.
    ("buildingstrut", "largemetalsupport"),
    ("corporatestrut", "largemetalsupport"),
    ("gettymonumentstrut", "largemetalsupport"),
    ("parkedsemitruck_strut", "largemetalsupport"),
    ("icecreamroofsupport", "gazeboroofsupport"),
    ("icecreamroof", "busstoproof"),
    // Shop signs, maps and the figures on roofs.
    ("gettystation", "largesign"),
    ("icecreamsign", "largesign"),
    ("chickensignpost", "largesign"),
    ("boutiquesign", "largesign"),
    ("luckystrikesign", "largesign"),
    ("outletsign", "largesign"),
    ("montezuma", "largesign"),
    ("motel", "largesign"),
    ("donut", "largesign"),
    ("trex", "hugemetalobject"),
    ("corporateglobe", "hugemetalobject"),
    ("craneload", "hugemetalobject"),
    ("parkedsemitruck", "hugemetalobject"),
    // The oil works.
    ("oil_stand", "lightmetalobject"),
    ("petro_oilpipe", "largemetalobject"),
    ("petro_oilpipe_start", "largemetalobject"),
    ("petro_transformer", "largemetalobject"),
    // The canyon road's guard rails.
    ("togue_rail", "largemetalobject"),
    // A collapsing front, as Rockport's collapsing floors.
    ("buildingfacade", "heavyconcreteobject"),
];

/// This game's collection for Carbon's collection `key`, when the two games name it differently.
pub fn stand_in(key: u32) -> Option<u32> {
    KINDS.iter().find(|(carbon, _)| vlt_hash(carbon) == key).map(|(_, own)| vlt_hash(own))
}

/// Gives a placement of Carbon's the reaction of this game's nearest kind of prop.
pub fn react(spawner: &mut ObjectSpawner) {
    if let Some(own) = stand_in(spawner.attributes) {
        spawner.attributes = own;
    }
}

/// The names of this game's collections the table uses.
#[cfg(test)]
pub fn stand_ins() -> impl Iterator<Item = &'static str> {
    KINDS.iter().map(|(_, own)| *own)
}

#[cfg(test)]
mod install_tests;

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use super::*;

    fn placed(attributes: u32) -> ObjectSpawner {
        ObjectSpawner {
            orientation: [0.0, 0.0, 0.0, 1.0],
            position: [0.0; 3],
            model: 0,
            collision: 0,
            attributes,
            override_index: 0,
            unique_id: 0,
            exclude_flags: 0,
        }
    }

    #[test]
    fn carbons_own_kinds_take_rockports_nearest() {
        assert_eq!(vlt_hash("signpost"), 0x8C58_2F44);
        assert_eq!(stand_in(0x8C58_2F44), Some(vlt_hash("mediummetalpost")));
        assert_eq!(stand_in(vlt_hash("streetlight")), Some(vlt_hash("largemetalpost")));
        let mut spawner = placed(vlt_hash("trashbin"));
        react(&mut spawner);
        assert_eq!(spawner.attributes, vlt_hash("dumpster"));
    }

    #[test]
    fn a_kind_both_games_have_keeps_its_own() {
        let mut spawner = placed(vlt_hash("cone"));
        react(&mut spawner);
        assert_eq!(spawner.attributes, vlt_hash("cone"));
    }

    #[test]
    fn each_kind_is_listed_once_and_never_as_a_stand_in() {
        let carbon: HashSet<_> = KINDS.iter().map(|(c, _)| *c).collect();
        assert_eq!(carbon.len(), KINDS.len());
        assert!(stand_ins().all(|own| !carbon.contains(own)));
    }
}
