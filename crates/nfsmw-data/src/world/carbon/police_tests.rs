//! Checks against the installs of what the police need of the joined world: set `NFSMW_GAME_DIR` and `NFSC_GAME_DIR`.

use blackbox_roads::{RoadNetwork, flags};
use glam::Vec3;

use super::{CarbonCity, open_install};
use crate::world::{DEFAULT_TRACK, WorldIndex};

fn joined() -> Option<(WorldIndex, WorldIndex)> {
    let path = std::env::var_os("NFSMW_GAME_DIR")?;
    let carbon = open_install(None).unwrap()?;
    let dir = game_install::GameDir::open(path).unwrap();
    let rockport = WorldIndex::open(&dir, DEFAULT_TRACK).unwrap();
    let mut index = rockport.clone();
    index.join(CarbonCity::load(&carbon).unwrap()).unwrap();
    Some((rockport, index))
}

/// The segment nearest to a map point (x, y), horizontally, by its middle.
fn nearest(net: &RoadNetwork, [x, y]: [f32; 2]) -> usize {
    let at = Vec3::new(-y, 0.0, x);
    let middle = |i: usize| {
        let s = &net.segments[i];
        let (a, b) = (net.nodes[usize::from(s.nodes[0])].position, net.nodes[usize::from(s.nodes[1])].position);
        let m = (a + b) / 2.0;
        Vec3::new(m.x, 0.0, m.z).distance(at)
    };
    (0..net.segments.len()).min_by(|&a, &b| middle(a).total_cmp(&middle(b))).unwrap()
}

/// What the cop filter and the traffic filter say of a segment's flags (`blackbox_roads::locate`).
fn open_to(flags_of: u16) -> (bool, bool) {
    let no_traffic = flags_of & flags::NO_TRAFFIC != 0;
    let cops = no_traffic == (flags_of & flags::COPS_XOR_TRAFFIC != 0);
    (!no_traffic, cops)
}

#[test]
#[ignore = "needs both games (set NFSMW_GAME_DIR and NFSC_GAME_DIR)"]
fn a_chase_finds_cop_roads_on_the_bridge_and_in_palmont() {
    let Some((rockport, index)) = joined() else { return };
    let net = index.road_network.as_ref().unwrap();
    let old = rockport.road_network.as_ref().unwrap().segments.len();
    for (name, at, traffic_wanted) in [
        ("exit, before the tunnel", [-600.0, 2570.0], true),
        ("exit, viaduct", [-743.0, 2108.0], true),
        ("canyon", [-1070.0, 1300.0], true),
        ("bridge, middle", [-2700.0, 1302.0], true),
        ("Palmont's motorway", [-6154.0, 929.0], true),
        ("Palmont's downtown", [-5850.0, 800.0], true),
    ] {
        let i = nearest(net, at);
        let f = net.segments[i].flags;
        let (traffic, cops) = open_to(f);
        println!("{name}: segment {i}, flags {f:#06x}, traffic {traffic}, cops {cops}");
        assert!(i >= old, "{name} is a joined road");
        assert!(cops, "cops may use {name}");
        assert_eq!(traffic, traffic_wanted, "traffic on {name}");
    }
}
