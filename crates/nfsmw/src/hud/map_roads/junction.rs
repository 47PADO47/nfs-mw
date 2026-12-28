//! The map's junctions: the roads that meet in one are carried on to a single point, and what is only clutter on a map is
//! left out.
//!
//! The network joins every way into a junction to every way out with a connector of its own, so its roads stop short of
//! each other and the connectors cross in a fan. On a map a junction is where lines meet. The nodes that connectors join
//! are one junction ([`Junctions`]); its roads are drawn on to the middle of their ends, and its connectors are not drawn.
//! In a junction wider than [`MEET_M`] (an interchange) the middle is no place any road goes, so there the connectors
//! that go through are kept as they are.
//!
//! Left out are a spur shorter than [`SPUR_M`] that ends nowhere, and an island: roads that hang together, but not with
//! the rest, and span less than [`ISLAND_M`] (a car park's ramps, a yard). The widest piece always stays.

use blackbox_roads::RoadNetwork;
use glam::Vec2;

use super::MapRoad;

/// How far from the middle of a junction its roads may end to be drawn on to it, metres.
pub const MEET_M: f32 = 45.0;
/// The length under which a dead end is left out, metres.
pub const SPUR_M: f32 = 45.0;
/// The span (the diagonal of its bounds) under which an island of roads is left out, metres.
pub const ISLAND_M: f32 = 400.0;
/// How often the spurs are looked for: leaving one out may bare another behind it.
const SPUR_PASSES: usize = 2;

/// A drawable road and the segment of the network it is.
pub(super) struct Drawable {
    pub segment: u16,
    pub road: MapRoad,
}

/// Sets of numbers that are joined one pair at a time (union-find).
struct Sets(Vec<usize>);

impl Sets {
    fn new(count: usize) -> Self {
        Self((0..count).collect())
    }

    fn root(&mut self, mut at: usize) -> usize {
        while self.0[at] != at {
            self.0[at] = self.0[self.0[at]];
            at = self.0[at];
        }
        at
    }

    fn join(&mut self, a: usize, b: usize) {
        let (a, b) = (self.root(a), self.root(b));
        self.0[a.max(b)] = a.min(b);
    }
}

/// Which junction each node of the network belongs to: the nodes a connector joins share one, any other is its own.
struct Junctions(Vec<usize>);

impl Junctions {
    fn of(net: &RoadNetwork) -> Self {
        let mut sets = Sets::new(net.nodes.len());
        for segment in net.segments.iter().filter(|segment| segment.is_decision()) {
            sets.join(usize::from(segment.nodes[0]), usize::from(segment.nodes[1]));
        }
        Self((0..net.nodes.len()).map(|node| sets.root(node)).collect())
    }

    /// The junctions at the two ends of `segment`.
    fn ends(&self, net: &RoadNetwork, segment: u16) -> [usize; 2] {
        net.segment(segment).nodes.map(|node| self.0[usize::from(node)])
    }
}

/// The map's roads from the drawable segments of `net`: met at their junctions, without the clutter.
pub(super) fn tidy(net: &RoadNetwork, drawables: Vec<Drawable>) -> Vec<MapRoad> {
    let junctions = Junctions::of(net);
    let (connectors, mut roads): (Vec<_>, Vec<_>) =
        drawables.into_iter().partition(|drawable| net.segment(drawable.segment).is_decision());
    let middles = middles(net, &junctions, &roads);
    for drawable in &mut roads {
        let [start, end] = junctions.ends(net, drawable.segment);
        if let Some(middle) = middles[start] {
            meet(&mut drawable.road.points, middle, false);
        }
        if let Some(middle) = middles[end] {
            meet(&mut drawable.road.points, middle, true);
        }
    }
    let wide = |drawable: &Drawable| middles[junctions.ends(net, drawable.segment)[0]].is_none();
    for _ in 0..SPUR_PASSES {
        let degrees = degrees(net, &junctions, &roads);
        roads.retain(|drawable| {
            let bare = junctions.ends(net, drawable.segment).iter().any(|end| degrees[*end] == 1);
            !bare || length(&drawable.road.points) >= SPUR_M || roads_are_few(&degrees)
        });
    }
    let kept = without_islands(net, &junctions, roads);
    let through = connectors.into_iter().filter(wide);
    kept.into_iter().chain(through).map(|drawable| drawable.road).collect()
}

/// Whether the network is a single road, whose ends are both bare and which is no spur of anything.
fn roads_are_few(degrees: &[usize]) -> bool {
    degrees.iter().sum::<usize>() <= 2
}

/// Where the roads of each junction meet: the middle of their ends, or `None` for a junction that has no two ends to
/// join or is too wide.
fn middles(net: &RoadNetwork, junctions: &Junctions, roads: &[Drawable]) -> Vec<Option<[f32; 2]>> {
    let mut ends: Vec<Vec<[f32; 2]>> = vec![Vec::new(); net.nodes.len()];
    for Drawable { segment, road } in roads {
        let [start, end] = junctions.ends(net, *segment);
        ends[start].extend(road.points.first());
        ends[end].extend(road.points.last());
    }
    ends.into_iter()
        .map(|ends| {
            if ends.len() < 2 {
                return None;
            }
            let count = ends.len() as f32;
            let sum = ends.iter().fold([0.0; 2], |sum, at| [sum[0] + at[0], sum[1] + at[1]]);
            let middle = [sum[0] / count, sum[1] / count];
            ends.iter().all(|at| gap(*at, middle) <= MEET_M).then_some(middle)
        })
        .collect()
}

/// Carries a road on to `middle` at its last point (`end`) or its first.
fn meet(points: &mut Vec<[f32; 2]>, middle: [f32; 2], end: bool) {
    let at = match end {
        true => points.len(),
        false => 0,
    };
    let near = match end {
        true => points.last(),
        false => points.first(),
    };
    if near.is_some_and(|near| gap(*near, middle) > 0.1) {
        points.insert(at, middle);
    }
}

/// How many roads end at each junction.
fn degrees(net: &RoadNetwork, junctions: &Junctions, roads: &[Drawable]) -> Vec<usize> {
    let mut degrees = vec![0; net.nodes.len()];
    for end in roads.iter().flat_map(|road| junctions.ends(net, road.segment)) {
        degrees[end] += 1;
    }
    degrees
}

/// `roads` without the islands that span less than [`ISLAND_M`]; the widest piece stays whatever its span.
fn without_islands(net: &RoadNetwork, junctions: &Junctions, roads: Vec<Drawable>) -> Vec<Drawable> {
    let mut pieces = Sets::new(net.nodes.len());
    for road in &roads {
        let [start, end] = junctions.ends(net, road.segment);
        pieces.join(start, end);
    }
    let piece_of: Vec<usize> = roads.iter().map(|road| pieces.root(junctions.ends(net, road.segment)[0])).collect();
    let mut bounds = vec![[Vec2::INFINITY, Vec2::NEG_INFINITY]; net.nodes.len()];
    for (road, piece) in roads.iter().zip(&piece_of) {
        for at in road.road.points.iter().copied().map(Vec2::from) {
            let [least, most] = bounds[*piece];
            bounds[*piece] = [least.min(at), most.max(at)];
        }
    }
    // A piece with no road has empty bounds, and spans nothing.
    let spans: Vec<f32> = bounds.iter().map(|[least, most]| (*most - *least).max(Vec2::ZERO).length()).collect();
    let least = spans.iter().copied().fold(0.0, f32::max).min(ISLAND_M);
    roads.into_iter().zip(piece_of).filter(|(_, piece)| spans[*piece] >= least).map(|(road, _)| road).collect()
}

fn length(points: &[[f32; 2]]) -> f32 {
    points.windows(2).map(|pair| gap(pair[0], pair[1])).sum()
}

fn gap(a: [f32; 2], b: [f32; 2]) -> f32 {
    (a[0] - b[0]).hypot(a[1] - b[1])
}
