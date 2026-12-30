//! The GPS route of the drive: a route from the car to a point on the road, followed by the `blackbox_roads` GPS
//! navigator, drawn as the original's direction arrow in front of the camera and as a blip on the minimap. Spec:
//! `docs/specs/gps-route.md`.
//!
//! The route is set from the world map (Activate GPS), the console (`gps <x> <y>`) and the mods (`set_waypoint`).

mod arrow;
mod hud;
mod trace;
mod trail;

use blackbox_gfx::{Instance, Shading, ShadowFlags};
use blackbox_hash::bstring_hash;
use blackbox_roads::{Gps, GpsEnd};
use glam::Vec3;

use super::drive::Drive;
use super::players::{LEAD, PlayerId};
use super::{View, WorldScene, ai, space};
use crate::hud::{GPS, MapBlip};
use crate::viewer::camera::Lens;

/// The original's arrow model: `MARKER_DIRECTION_AID` in `GLOBAL/InGameA.bun`, loaded with the shared models.
const ARROW_MODEL: &str = "MARKER_DIRECTION_AID";

/// The camera marker takes the world's ambient and sun without the car's local lights.
pub(super) fn arrow_material(name: &str, groups: &mut [Option<Shading>]) {
    if name == ARROW_MODEL {
        groups.fill(Some(Shading::WorldMarker));
    }
}

/// The route being followed and the arrow's animation. The lead's guide also holds one guide per co-op guest, each routed
/// from its own car to the same target; a guest's guide keeps no guests of its own.
#[derive(Default)]
pub struct Guide {
    route: Option<Gps>,
    course: Option<Course>,
    paused: bool,
    trail: trail::Trail,
    max_deviation: f32,
    motion: arrow::Motion,
    /// Real seconds since the arrow was last drawn.
    undrawn: f32,
    guests: Vec<(PlayerId, Guide)>,
    /// Seconds since the career-flow trace's last sample of the arrow (`trace.rs`).
    sample_clock: f32,
}

/// The race owns the road sequence. A waypoint along it never becomes a GPS destination.
struct Course {
    route: std::sync::Arc<blackbox_roads::Route>,
    map: crate::hud::RaceRouteHandle,
    distance: f32,
}

impl Guide {
    pub(super) fn set_course(
        &mut self,
        net: &blackbox_roads::RoadNetwork,
        route: std::sync::Arc<blackbox_roads::Route>,
    ) -> Option<()> {
        let map = crate::hud::RaceRoute::build(net, &route, (route.legs.len(), false), |p| {
            space::to_render(p.to_array()).truncate().to_array()
        })?;
        self.course = Some(Course { route, map: crate::hud::RaceRouteHandle::new(map), distance: 0. });
        Some(())
    }

    pub(super) fn course_map(&self) -> Option<crate::hud::RaceRouteHandle> {
        self.course.as_ref().map(|course| course.map.clone())
    }

    pub(super) fn follow_course(&mut self, distance: f32) {
        if let Some(course) = &mut self.course {
            course.distance = distance;
        }
    }

    /// Pause drawing for all seats, keeping each route and its turn animation.
    pub(super) fn set_paused(&mut self, paused: bool) -> bool {
        let changed = self.paused != paused;
        self.paused = paused;
        changed && (self.course.is_some() || self.route.is_some() || self.guests.iter().any(|(_, g)| g.route.is_some()))
    }

    /// The guide of player `id`: the lead's own, or the guest's.
    fn of_mut(&mut self, id: PlayerId) -> Option<&mut Guide> {
        if id == LEAD {
            return Some(self);
        }
        self.guests.iter_mut().find(|(guest, _)| *guest == id).map(|(_, guide)| guide)
    }
}

impl WorldScene {
    /// Sets the route to the point `target` (render space x, y, on the road the car is near), or clears it with
    /// `None`. Every co-op guest gets the same target from their own car. Returns whether the lead's route is now set: a
    /// point with no road or no way to it sets nothing.
    pub(super) fn route_to(&mut self, target: Option<[f32; 2]>) -> bool {
        self.route_to_within(target, 0.0)
    }

    /// [`WorldScene::route_to`] with the largest deviation from the route before it is lost, metres; below 0.1 the
    /// GPS's default (`blackbox_roads::MAX_DEVIATION`).
    pub(super) fn route_to_within(&mut self, target: Option<[f32; 2]>, max_deviation: f32) -> bool {
        if self.guide.course.is_some() {
            return false;
        }
        let Some(target) = target else {
            if self.guide.route.take().is_some() {
                Self::trace_gps_end("cleared");
            }
            self.guide.guests.clear();
            return true;
        };
        let (Some(lead), Some(traffic)) = (self.players.lead(), self.traffic.as_ref()) else {
            return false;
        };
        if !engage(&mut self.guide, lead, traffic, target, max_deviation) {
            return false;
        }
        self.trace_gps_route(target);
        for player in self.players.guests() {
            let guide = guest_slot(&mut self.guide.guests, player.id);
            // A guest with no way to the point keeps no route, but the lead's answer stands.
            engage(guide, &player.drive, traffic, target, max_deviation);
        }
        true
    }

    /// One frame of the routes: follows each car and clears a route when it ends. A guest who has left the
    /// world loses their guide.
    pub(super) fn update_route(&mut self, dt: f32) {
        let Some(traffic) = self.traffic.as_ref() else { return };
        let visible = self.tuning.gps_guidance.trail(self.split_on());
        self.guide.trail.set_enabled(visible);
        keep_present(&mut self.guide.guests, |id| self.players.get(id).is_some());
        if let Some(drive) = self.players.lead() {
            follow(&mut self.guide, drive, traffic, dt);
        }
        for (id, guide) in self.guide.guests.iter_mut() {
            let Some(drive) = self.players.get(*id) else { continue };
            follow(guide, drive, traffic, dt);
        }
        self.trace_gps_sample(dt);
    }

    /// The minimap blip of the route's target, if a route is set.
    pub(super) fn route_blip(&self) -> Option<MapBlip> {
        let target = match &self.guide.course {
            Some(course) => course.route.legs.last()?.to.position,
            None => self.guide.route.as_ref()?.target(),
        };
        let [x, y, _] = space::to_render(target.to_array()).to_array();
        Some(MapBlip { style: GPS, position: [x, y], active: true, heading: None })
    }

    /// The arrow of player `id`'s route for this frame, in front of the camera `lens` they look through, turned and pulsed by
    /// the time since it was last drawn. `None` without a route for them, or when the game's arrow model is not in the
    /// install.
    pub(super) fn draw_route_arrow(&mut self, id: PlayerId, lens: &Lens) -> Option<Instance> {
        if !self.tuning.gps_guidance.arrow(self.split_on()) {
            return None;
        }
        let mesh = self.residency.shared.meshes.get(&bstring_hash(ARROW_MODEL))?.0;
        let picture = match (self.split_on(), self.tuning.rear_view_mirror) {
            (true, _) => arrow::Picture::Split,
            (false, true) => arrow::Picture::WithMirror,
            (false, false) => arrow::Picture::Whole,
        };
        let native = id == LEAD
            && crate::viewer::camera::original::index_of(self.camera_mode).is_some()
            && self.bike_shot().is_none();
        let guide = self.guide.of_mut(id)?;
        if guide.course.is_none() && guide.route.is_none() {
            return None;
        }
        let drive = self.players.get(id)?;
        let native_angle = if native {
            drive.original_body(true).and_then(|body| self.original_camera.sample(body, true)).map(|s| s.fov_bangle)
        } else {
            None
        };
        let origin = arrow::place(lens, picture, native_angle);
        let dt = std::mem::take(&mut guide.undrawn);
        let speed = guide.motion.camera_speed(lens.position, dt, drive.player_view().velocity.length());
        let (at, state, deviation) = match &guide.course {
            Some(course) => {
                let net = self.traffic.as_ref()?.road_graph().0;
                let (point, _) = course.route.point_at(net, course.distance + (speed * 2.).clamp(25., 105.))?;
                (space::to_render(point.to_array()), blackbox_roads::GpsState::Tracking, 0.)
            }
            None => {
                let route = guide.route.as_ref()?;
                (aim(route, speed), route.state(), route.deviation())
            }
        };
        guide.motion.advance((at - origin).truncate(), state, deviation, dt);
        let shadows = ShadowFlags { cast: false, receive: false };
        Some(Instance::new(mesh, guide.motion.transform(origin)).with_shadow(shadows))
    }

    /// Whether the picture is one of the driving cameras on the car: the arrow shows in those only.
    pub(super) fn drive_camera_shown(&self) -> bool {
        let staged = self.guide.paused
            || self.cutscene_playing()
            || self.photo_shot.is_some()
            || self.moment.lens(1.0).is_some()
            || self.moment_cams_lens(1.0).is_some();
        let tool =
            self.extra_lens(1.0).is_some() || self.garage_lens(1.0).is_some() || self.extra_view_lens(1.0).is_some();
        self.view == View::Chase && !staged && !tool
    }
}

/// Routes `guide` from `drive`'s car to the render-space point `target`. Returns whether the route is now set; a failed
/// search leaves the guide's route as it was.
fn engage(guide: &mut Guide, drive: &Drive, traffic: &ai::TrafficWorld, [x, y]: [f32; 2], max_deviation: f32) -> bool {
    let pose = drive.physics_pose();
    let (net, index) = traffic.road_graph();
    // The target is taken at the car's height; the route's own search puts it on the road.
    let goal = physics_point(Vec3::new(x, y, pose.position.z));
    let heading = physics_direction(pose.rotation * Vec3::X);
    let route = Gps::engage(net, index, physics_point(pose.position), heading, goal, max_deviation);
    let Some(route) = route else {
        log::info!("gps: no route to ({x:.0}, {y:.0})");
        return false;
    };
    log::info!("gps: route to ({x:.0}, {y:.0}), {} segments", route.path().len());
    guide.motion = arrow::Motion::default();
    guide.trail.reset();
    guide.max_deviation = max_deviation;
    guide.route = Some(route);
    true
}

/// One frame of one car's route: follows the car and clears the route when it ends.
fn follow(guide: &mut Guide, drive: &Drive, traffic: &ai::TrafficWorld, dt: f32) {
    guide.undrawn += dt;
    if guide.course.is_some() {
        guide.trail.advance(dt, blackbox_roads::GpsState::Tracking);
        return;
    }
    let Some(route) = guide.route.as_mut() else { return };
    let pose = drive.physics_pose();
    let (net, index) = traffic.road_graph();
    let heading = physics_direction(pose.rotation * Vec3::X);
    let velocity = physics_direction(drive.player_view().velocity);
    let ended = route.update(net, index, physics_point(pose.position), heading, velocity, dt);
    if guide.trail.advance(dt, route.state())
        && ended.is_none()
        && let Some(replacement) =
            Gps::engage(net, index, physics_point(pose.position), heading, route.target(), guide.max_deviation)
    {
        guide.trail.reset();
        guide.route = Some(replacement);
        return;
    }
    if let Some(end) = ended {
        let text = match end {
            GpsEnd::Finished => "finished",
            GpsEnd::Lost => "lost",
        };
        log::info!("gps: route {text}");
        WorldScene::trace_gps_end(text);
        guide.route = None;
    }
}

/// The guide of co-op guest `id`, made empty the first time it is asked for.
fn guest_slot(guests: &mut Vec<(PlayerId, Guide)>, id: PlayerId) -> &mut Guide {
    if let Some(at) = guests.iter().position(|(guest, _)| *guest == id) {
        return &mut guests[at].1;
    }
    guests.push((id, Guide::default()));
    let last = guests.len() - 1;
    &mut guests[last].1
}

/// Drops the guides of the guests `is_present` no longer finds in the world.
fn keep_present(guests: &mut Vec<(PlayerId, Guide)>, is_present: impl Fn(PlayerId) -> bool) {
    guests.retain(|(id, _)| is_present(*id));
}

/// A render-space point as physics space.
fn physics_point(p: Vec3) -> Vec3 {
    Vec3::from_array(space::to_physics(p))
}

/// A render-space direction as physics space: the conversion is linear, so a direction takes the same map.
fn physics_direction(d: Vec3) -> Vec3 {
    Vec3::from_array(space::to_physics(d))
}

/// The render-space point the arrow aims at: the route's look-ahead point, `metres` further along the route's direction.
fn aim(route: &Gps, metres: f32) -> Vec3 {
    space::to_render((route.arrow_point() + route.arrow_heading() * metres).to_array())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_camera_marker_uses_isolated_world_light() {
        let mut groups = [None, Some(Shading::World)];
        arrow_material("CHECKPOINT", &mut groups);
        assert!(groups[0].is_none() && matches!(groups[1], Some(Shading::World)));
        arrow_material(ARROW_MODEL, &mut groups);
        assert!(groups.iter().all(|m| matches!(m, Some(Shading::WorldMarker))));
    }

    #[test]
    fn pausing_without_a_route_keeps_animation_and_needs_no_effect_refresh() {
        let mut guide = Guide { undrawn: 0.125, ..Default::default() };
        assert!(!guide.set_paused(true));
        assert!(guide.paused);
        assert!(!guide.set_paused(false));
        assert!(!guide.paused);
        assert_eq!(guide.undrawn, 0.125);
    }

    #[test]
    fn a_guest_gets_one_guide_that_is_kept_between_targets() {
        let mut guests = Vec::new();
        guest_slot(&mut guests, PlayerId(1)).undrawn = 0.5;
        assert_eq!(guests.len(), 1);
        assert_eq!(guest_slot(&mut guests, PlayerId(1)).undrawn, 0.5, "the same guide comes back");
        guest_slot(&mut guests, PlayerId(2));
        assert_eq!(guests.len(), 2);
        assert!(guests[1].0 == PlayerId(2) && guests[1].1.route.is_none());
    }

    #[test]
    fn a_guest_who_left_loses_their_guide() {
        let mut guests = vec![(PlayerId(1), Guide::default()), (PlayerId(2), Guide::default())];
        keep_present(&mut guests, |id| id == PlayerId(2));
        assert_eq!(guests.len(), 1);
        assert!(guests[0].0 == PlayerId(2));
    }

    #[test]
    fn the_lead_and_each_guest_find_their_own_guide() {
        let mut guide = Guide { undrawn: 1.0, ..Default::default() };
        guest_slot(&mut guide.guests, PlayerId(1)).undrawn = 0.5;
        assert!(guide.of_mut(LEAD).is_some_and(|own| own.undrawn == 1.0), "the lead's guide is the one it sits in");
        assert!(guide.of_mut(PlayerId(1)).is_some_and(|own| own.undrawn == 0.5));
        assert!(guide.of_mut(PlayerId(2)).is_none(), "no guide for a player who has none");
    }
}
