//! The road the race gives its rivals, for the pace run's log: every leg's roads, and the shortcuts with their chances.

use blackbox_roads::{RoadNetwork, Route};

use crate::scenes::world::WorldScene;

pub(super) fn log(scene: &WorldScene) {
    let race = scene.race.as_ref().unwrap();
    let net = scene.traffic.as_ref().unwrap().road_graph().0;
    let Some(route) = race.route.as_ref() else { return eprintln!("PACE_ROUTE none") };
    line(net, "main", route);
    for (n, shortcut) in race.shortcuts.iter().enumerate() {
        eprintln!("PACE_SHORTCUT {n} legs={:?} required={:?}", shortcut.legs, shortcut.required);
        line(net, "shortcut", &shortcut.line);
    }
}

fn line(net: &RoadNetwork, name: &str, route: &Route) {
    for step in &route.steps {
        let segment = net.segment(step.segment);
        let [a, b] = segment.nodes.map(|node| net.node(node).position);
        eprintln!(
            "PACE_ROUTE {name} leg={} segment={} towards={} from={a:.0} to={b:.0} length={:.0} start={:.0}",
            step.leg, step.segment, step.node_ind, segment.length, step.start
        );
    }
}
