//! Loading the zone a car is about to enter (`docs/specs/visible-sections.md`, "The zone ahead").
//!
//! A zone's own list holds what is seen from inside it, so at a border the road ahead can be missing from the zone the
//! car leaves. Without a head start its tiles are asked for when the car is already there, and at speed they are late.

use glam::Vec2;

use super::Residency;

/// How far ahead in time a car's zone is looked for, and the most distance that gives. The original takes 1.5 s and
/// 100 m; a tile with a mod's scenery takes longer to load than one of its own.
const SECONDS: f32 = 2.0;
const LONGEST: f32 = 200.0;
/// The way there is looked at every so many metres, so a small zone on it is not missed.
const STEP: f32 = 25.0;
/// Under this speed the zone under the car is soon enough, metres per second.
const SLOWEST: f32 = 8.0;
/// Faster than this is a car that was put somewhere else, metres per second.
const FASTEST: f32 = 250.0;
/// A zone that was ahead stays loaded until the car is this far from where it was last seen ahead, so a bend or a weave
/// at a border does not load and drop it over and over.
const KEEP: f32 = 250.0;
/// The most tiles kept for zones ahead. The nearest go first.
const MOST_TILES: usize = 48;
/// The same while the way is known: a cut leads anywhere, so nothing of the next zones is near already.
const MOST_ROUTE_TILES: usize = 160;

/// One streaming centre as it moves.
#[derive(Clone, Copy)]
struct Moving {
    at: Vec2,
    velocity: Vec2,
}

/// A place the view is known to reach soon ([`Residency::follow_route`]).
#[derive(Debug, Clone, Copy, PartialEq)]
pub(in crate::scenes::world) struct RoutePlace {
    /// The camera's map position there.
    pub at: Vec2,
    /// The tangent of half the camera's vertical field of view there; `None` when it is the view's own. A long lens tells
    /// a texture's fine levels apart from much farther off.
    pub half_tangent: Option<f32>,
}

#[derive(Default)]
pub(super) struct Ahead {
    centres: Vec<Moving>,
    /// The places the view is known to reach soon, soonest first ([`Residency::follow_route`]).
    pub(super) route: Vec<RoutePlace>,
    /// The zones ahead, with where the car was when each was last seen ahead.
    zones: Vec<(i16, Vec2)>,
    /// Their tiles that no current zone wants, nearest first.
    pub(super) wanted: Vec<usize>,
    /// `wanted` no longer fits the zones.
    pub(super) stale: bool,
}

impl Ahead {
    /// Follows the centres to where they are now, `dt` seconds after the last call.
    fn follow(&mut self, centres: &[[f32; 2]], dt: f32) {
        let same = self.centres.len() == centres.len();
        self.centres = centres
            .iter()
            .enumerate()
            .map(|(i, &at)| {
                let (at, last) = (Vec2::from_array(at), self.centres.get(i).filter(|_| same));
                let Some(last) = last else { return Moving { at, velocity: Vec2::ZERO } };
                if dt <= 0.0 {
                    return *last;
                }
                let now = (at - last.at) / dt;
                let velocity = match now.length() < FASTEST {
                    // A frame's own motion is uneven: the last few make the direction.
                    true => last.velocity.lerp(now, (dt * 8.0).min(1.0)),
                    false => Vec2::ZERO,
                };
                Moving { at, velocity }
            })
            .collect();
    }

    /// The points each centre is about to pass, and the known ones of the first.
    fn points(&self) -> impl Iterator<Item = (Vec2, Vec2)> + '_ {
        let route =
            self.centres.first().into_iter().flat_map(|centre| self.route.iter().map(|place| (centre.at, place.at)));
        let ways = self.centres.iter().filter(|centre| centre.velocity.length() >= SLOWEST).flat_map(|centre| {
            let speed = centre.velocity.length();
            let reach = (speed * SECONDS).min(LONGEST);
            let steps = (reach / STEP).ceil() as usize;
            let way = centre.velocity / speed;
            (1..=steps).map(move |i| (centre.at, centre.at + way * (i as f32 * STEP).min(reach)))
        });
        route.chain(ways)
    }
}

impl Residency {
    /// Tells where the streaming centres are now, `dt` seconds after the last call: the zones they head for start to load.
    /// A lockstep session loads by the zone under each car alone.
    pub(in crate::scenes::world) fn look_ahead(&mut self, centres: &[[f32; 2]], dt: f32) {
        if self.lockstep || !self.has_zone {
            return;
        }
        self.ahead.follow(centres, dt);
        let mut zones = std::mem::take(&mut self.ahead.zones);
        let before: Vec<i16> = zones.iter().map(|zone| zone.0).collect();
        for (at, point) in self.ahead.points() {
            let Some(zone) = self.zones.inside(point.to_array()) else { continue };
            match zones.iter_mut().find(|known| known.0 == zone) {
                Some(known) => known.1 = at,
                None => zones.push((zone, at)),
            }
        }
        let centres = &self.ahead.centres;
        zones.retain(|(_, seen)| centres.iter().any(|centre| centre.at.distance(*seen) < KEEP));
        self.ahead.stale |= !zones.iter().map(|zone| zone.0).eq(before);
        self.ahead.zones = zones;
    }

    /// Names the places the view reaches soon, soonest first, when they are known: a scene's camera cuts across the city,
    /// and no direction tells where to. Empty when nothing is known.
    pub(in crate::scenes::world) fn follow_route(&mut self, places: &[RoutePlace]) {
        self.ahead.route.clear();
        self.ahead.route.extend(places);
    }

    /// Works out the tiles of the zones ahead again after those or the current zone changed.
    pub(super) fn update_ahead(&mut self) {
        if !std::mem::take(&mut self.ahead.stale) {
            return;
        }
        let zones = self.ahead.zones.iter().map(|zone| zone.0);
        let mut wanted = self.zones.wanted_from(zones);
        wanted.retain(|i| !self.wanted_set.contains(i));
        let distance = |i: usize| {
            let places = self.ahead.centres.iter().map(|centre| centre.at).chain(self.ahead.route.iter().map(|p| p.at));
            places.map(|at| self.sections[i].distance_to(at.x, at.y)).fold(f32::INFINITY, f32::min)
        };
        wanted.sort_by(|&a, &b| distance(a).total_cmp(&distance(b)));
        wanted.truncate(if self.ahead.route.is_empty() { MOST_TILES } else { MOST_ROUTE_TILES });
        self.ahead.wanted = wanted;
    }
}

#[cfg(test)]
mod tests {
    use super::super::shadow_tests::fixture;
    use super::super::{Residency, TileState};
    use super::{RoutePlace, Vec2};

    /// Drives from `from` along x for `frames` frames of 1/60 s.
    fn drive(residency: &mut Residency, from: f32, speed: f32, frames: usize) -> f32 {
        let at = |frame: usize| from + speed * frame as f32 / 60.0;
        for frame in 0..=frames {
            residency.look_ahead(&[[at(frame), 0.0]], 1.0 / 60.0);
            residency.update_ahead();
        }
        at(frames)
    }

    /// The fixture's two zones, where A2 also needs tile 3, which A1 does not list.
    fn two_zones() -> (Residency, crate::app::test_backend::NullBackend) {
        let (mut residency, mut renderer) = fixture();
        residency.zones.list_for_test(102, 104);
        residency.update(&mut renderer, -400.0, 0.0);
        assert_eq!(residency.zone().as_deref(), Some("A1"));
        assert!(!residency.wanted.contains(&3));
        (residency, renderer)
    }

    #[test]
    fn the_zone_a_fast_car_heads_for_is_loaded_before_the_border() {
        let (mut residency, mut renderer) = two_zones();
        let x = drive(&mut residency, -400.0, 74.0, 60);
        assert!(residency.ahead.wanted.is_empty(), "the border is still further than the car gets in time");
        let x = drive(&mut residency, x, 74.0, 180);
        assert!(x < 0.0, "still in A1");
        assert_eq!(residency.ahead.wanted, [3]);
        residency.update(&mut renderer, x, 0.0);
        assert!(matches!(residency.tiles.get(&3), Some(TileState::Requested)), "asked for in time");
        assert!(residency.complete(), "the zone the car is in does not wait for it");
    }

    #[test]
    fn a_slow_car_a_turned_away_car_and_a_moved_car_load_nothing_extra() {
        for (from, speed) in [(-30.0, 4.0), (-30.0, -74.0)] {
            let (mut residency, _) = two_zones();
            drive(&mut residency, from, speed, 30);
            assert!(residency.ahead.wanted.is_empty(), "{speed} m/s");
        }
        let (mut residency, _) = two_zones();
        residency.look_ahead(&[[-900.0, 0.0]], 1.0 / 60.0);
        residency.look_ahead(&[[-100.0, 0.0]], 1.0 / 60.0);
        residency.update_ahead();
        assert!(residency.ahead.wanted.is_empty(), "a car put elsewhere has no direction");
    }

    #[test]
    fn a_zone_ahead_is_kept_through_a_turn_and_dropped_far_away() {
        let (mut residency, _) = two_zones();
        let x = drive(&mut residency, -300.0, 74.0, 180);
        assert_eq!(residency.ahead.wanted, [3]);
        let x = drive(&mut residency, x, -40.0, 60);
        assert_eq!(residency.ahead.wanted, [3], "turning at the border does not drop it");
        drive(&mut residency, x, -74.0, 240);
        assert!(residency.ahead.wanted.is_empty());
    }

    #[test]
    fn a_known_route_loads_its_places_without_any_motion() {
        let (mut residency, _) = two_zones();
        residency.follow_route(&[-350.0, 900.0].map(|x| RoutePlace { at: Vec2::new(x, 0.0), half_tangent: None }));
        residency.look_ahead(&[[-400.0, 0.0]], 1.0 / 60.0);
        residency.update_ahead();
        assert_eq!(residency.ahead.wanted, [3], "a cut to the other zone is prepared");
        residency.follow_route(&[]);
        residency.look_ahead(&[[-900.0, 0.0]], 1.0 / 60.0);
        residency.update_ahead();
        assert!(residency.ahead.wanted.is_empty());
    }

    #[test]
    fn a_lockstep_session_does_not_look_ahead() {
        let (mut residency, _) = two_zones();
        residency.set_lockstep(true);
        drive(&mut residency, -200.0, 74.0, 120);
        assert!(residency.ahead.wanted.is_empty());
    }
}
