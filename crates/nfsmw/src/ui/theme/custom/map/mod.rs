//! The Custom map (`docs/specs/custom-hud-map-impl.md`). In the bottom-left corner it is the game's own minimap, its tiles,
//! icons and arrow, in the look's round frame. Over the upper middle of the view it is that map redrawn in the look and
//! faded, with marks of its own. It fills the `Minimap` slot; the `Blips` slot is left empty, since the map draws them.
//!
//! `layout` does the frame's work: it reads the feed (`CustomFeedCell`), moves the mode change and the zoom spring on,
//! and projects the map's tiles, the race and GPS routes, the marks and the player's arrowhead into canvas units, clipped
//! to the map's edge. `build` emits what `layout` made. Until the redrawn map is there the roads of the loaded network
//! stand in as lines.
//!
//! - [`backdrop`]: what the map lies on, and the ring round the minimap with the heat and a cop ahead.
//! - [`modes`]: the four modes, the change from one to the next, and the map's keys.
//! - [`memory`]: what the map keeps between frames (the local set, the zoom spring, the mode change).
//! - [`place`]: where the map sits, its shape, and the corner the minimap takes.
//! - [`view`]: the projection (north-up or heading-up) and holding a mark at the edge.
//! - [`picture`]: the map's tiles.
//! - [`game`]: the game's own icons and arrow in the round face, as the HUD places them.
//! - [`icons`]: the game's icons for the on-screen map's marks, found in the HUD package.
//! - [`roads`]: the local set's cache rule and the road strokes.
//! - [`route`]: the GPS and race routes and their dots.
//! - [`marks`]: the marks as data, under the fair-knowledge rules.
//! - [`draw`]: the marks (the game's icons, or shapes) and the arrowhead.
//! - [`cue`]: the route's next turn and its length, at the top left.

pub mod backdrop;
#[cfg(test)]
mod component_tests;
pub mod cue;
pub mod draw;
mod game;
mod heat;
pub mod icons;
pub mod marks;
pub mod memory;
pub mod modes;
pub mod picture;
pub mod place;
#[cfg(test)]
mod place_tests;
pub mod roads;
pub mod route;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod theme_tests;
pub mod view;
#[cfg(test)]
mod view_tests;

use blackbox_minimap::Orientation;
use blackbox_ui::{Component, DrawList, LayoutCx, Polylines, Rect, token_keys};

use self::draw::{ARROW_SIZE, Art, SMALL_ARROW_SIZE, Stage, arrow, colour, draw_marks};
use self::memory::{MapMemory, MapMemoryCell};
use self::modes::{Overlay, Spot, transition};
use self::place::Area;
use self::roads::{RoadLook, road_lines};
use self::route::{RouteLook, race_route_lines, route_lines};
use self::view::MapView;
use super::feed::{CustomFeed, CustomFeedCell};
use super::pursuit::end_card::end_kind;
use super::tokens::{Motion, fade};
use crate::ui::theme::original::{FengSource, FrameCell};

/// Depths of the map's layers: far behind the HUD's other elements (`DEFAULT_Z`), the roads farthest, the arrow nearest.
pub const ROAD_Z: f32 = 60.0;
pub const ROUTE_Z: f32 = 59.0;
pub const MARK_Z: f32 = 58.0;
pub const ARROW_Z: f32 = 57.0;
/// How much more opaque the route is than the roads, and the share of that the stretch already driven keeps.
pub const ROUTE_GAIN: f32 = 0.6;
pub const DRIVEN_SHARE: f32 = 0.35;
/// The tint of the game's own tiles in the corner: none.
const WHITE: [u8; 4] = [255; 4];
/// The dark ring round a route's dots, as a share of the theme's overlay colour.
pub const DOT_EDGE_SHARE: f32 = 0.7;
/// The share of itself the on-screen map keeps while the countdown or the end of a chase stands over it.
pub const COVERED_SHARE: f32 = 0.2;
/// The alpha of the dark stroke under a road as a share of the road's; high contrast draws it at the full share.
pub const UNDER_SHARE: f32 = 0.55;
/// The side roads' alpha as a share of the main roads'.
pub const SIDE_SHARE: f32 = 0.6;

/// The Custom map component. Built per resolve from the shared feed; its state between frames is the feed cell's
/// map memory.
pub struct CustomMap {
    feed: CustomFeedCell,
    /// The HUD package's frame, where the game's icons are. `None` draws the marks as shapes.
    frame: Option<FrameCell>,
    memory: MapMemoryCell,
    lines: Polylines,
    parts: Vec<Box<dyn Component>>,
}

impl CustomMap {
    /// The map that reads `feed` and keeps its state in the feed cell's map memory.
    pub fn new(feed: CustomFeedCell) -> Self {
        let memory = feed.map_memory();
        Self { feed, frame: None, memory, lines: Polylines::new(), parts: Vec::new() }
    }

    /// This map with the game's icons for its marks, taken from `frame`'s HUD tree.
    pub fn with_frame(self, frame: FrameCell) -> Self {
        Self { frame: Some(frame), ..self }
    }
}

impl Component for CustomMap {
    /// The map does not use `bounds`: its place comes from the feed's window and the map's mode.
    fn layout(&mut self, cx: &LayoutCx<'_>, _bounds: Rect) {
        let feed = self.feed.get();
        self.lines.clear();
        self.parts.clear();
        let (lines, parts) = (&mut self.lines, &mut self.parts);
        let tree = self.frame.as_ref().and_then(|frame| Some((frame, frame.get(FengSource::Hud)?)));
        let art = tree.as_ref().map(|(frame, tree)| Art {
            frame,
            tree,
            elapsed_s: feed.elapsed_s,
            reduced: feed.settings.motion_reduction,
        });
        self.memory.with(|memory| compose(&feed, memory, cx, art.as_ref(), (lines, parts)));
    }

    fn build(&self, out: &mut DrawList) {
        self.lines.build(out);
        for part in &self.parts {
            part.build(out);
        }
    }
}

/// The map for one frame of `feed`, into the strokes `lines` and the other parts `parts`.
pub fn compose(
    feed: &CustomFeed,
    memory: &mut MapMemory,
    cx: &LayoutCx<'_>,
    art: Option<&Art<'_>>,
    (lines, parts): (&mut Polylines, &mut Vec<Box<dyn Component>>),
) {
    let (hud, settings) = (&*feed.hud, &feed.settings);
    // The drag strip is a straight line to its end: like the original's, its HUD has no map.
    if !hud.visible || hud.drag || feed.shown <= 0.0 {
        return;
    }
    let motion = Motion::for_settings(settings);
    memory.mode.update(settings.map_mode, feed.elapsed_s);
    let progress = memory.mode.progress(feed.elapsed_s, motion.map_mode);
    let from = Overlay::of(memory.mode.previous(), settings.map_opacity);
    let to = Overlay::of(memory.mode.current(), settings.map_opacity);
    let overlay = transition(from, to, progress, settings.motion_reduction);
    if let Some(route) = hud.route.as_ref().filter(|_| cue::shown(feed)) {
        parts.push(Box::new(cue::cue(route, hud.map_car.or(hud.minimap), feed, feed.frame(), cx)));
    }
    // What shows of the HUD is in `alpha` here, for the pieces that are not drawn as `Parts`.
    let frame = feed.frame().with_shown(1.0);
    if overlay.shown <= 0.0 {
        return;
    }
    let Some(car) = hud.map_car.or(hud.minimap) else { return };
    let heading_up = hud.minimap.is_some_and(|map| map.orientation == Orientation::Heading);
    let reduced = settings.motion_reduction;
    let zoom = memory.zoom.step(settings.map_zoom, feed.delta_s, feed.elapsed_s, motion.map_zoom, reduced);
    // The countdown and the end card stand over the on-screen map, which steps back for them.
    let counting = hud.race.is_some_and(|race| race.count.is_some());
    let ended = hud.context.pursuit_end.as_ref().is_some_and(|end| end_kind(end, hud.busted_overlay).is_some());
    let stand_back = match (counting || ended) && overlay.spot == Spot::Screen {
        true => COVERED_SHARE,
        false => 1.0,
    };
    let alpha =
        feed.shown * stand_back * overlay.shown * memory.zoom.crossfade(feed.elapsed_s, motion.map_zoom, reduced);
    let area = Area::of(&overlay, &frame, heading_up);
    let heat = memory.heat.step(backdrop::heat(hud), (feed.elapsed_s, feed.delta_s), &motion);
    // The corner map is the game's own wherever the HUD has it.
    let game = feed.map_face.as_ref().filter(|_| overlay.spot == Spot::Corner).zip(art);
    let view_radius = game.map_or(overlay.base_m / zoom.max(0.01), |(face, _)| face.reach_m());
    let view = MapView::new(car.position, car.heading, heading_up, area.half.x / view_radius, area.car);
    let stage = Stage {
        view: &view,
        clip: area.clip,
        lines: area.lines,
        band: area.band,
        route_band: area.route_band,
        inner: area.inner,
        reach: area.reach(),
        scale: frame.scale(),
    };
    backdrop::ground(&area, (overlay.spot, alpha), (frame, settings), cx, parts);
    let roads_opacity = overlay.road_opacity * alpha;
    let redrawn = || hud.map_picture.as_ref().map(|picture| (picture, colour(cx, token_keys::LINE)));
    let picture = game.map(|(face, _)| (&face.picture, WHITE)).or_else(redrawn);
    if let Some((picture, tint)) = picture {
        parts.extend(picture::picture_part(picture, &stage, (fade(tint, roads_opacity), ROAD_Z)));
    }
    if let Some(roads) = hud.map_roads.as_ref().filter(|_| picture.is_none()) {
        memory.local.refresh(roads, car.position, stage.reach / view.scale);
        let look = road_look(cx, settings.high_contrast, (roads_opacity, overlay.detail), stage.scale);
        road_lines(roads, &memory.local, &view, (stage.lines, stage.band), &look, ROAD_Z, lines);
    }
    let ahead = fade(colour(cx, token_keys::GUIDE), (overlay.road_opacity + ROUTE_GAIN).min(1.0) * alpha);
    let look = RouteLook {
        ahead,
        behind: fade(ahead, DRIVEN_SHARE),
        edge: fade(colour(cx, token_keys::OVERLAY), DOT_EDGE_SHARE * alpha),
    };
    let drawn = game.is_some_and(|(face, _)| game::has_route(&face.picture, hud));
    if let Some(race) = hud.race_route.as_ref().filter(|_| !drawn) {
        let left = hud.race_info.as_ref().and_then(|info| info.remaining_m);
        // On the game's own map it is as the game draws it: the whole lap in white.
        let (along, look) = match game {
            Some(_) => (None, RouteLook { ahead: fade(WHITE, alpha), ..look }),
            None => (left.and_then(|left| race.route().along(left)), look),
        };
        race_route_lines(race.route(), along, &stage, look, ROUTE_Z, lines);
    }
    if let Some(route) = &hud.route {
        let look = RouteLook { behind: fade(look.behind, overlay.detail), ..look };
        parts.push(Box::new(route_lines(route, car.position, &stage, look, ROUTE_Z, lines)));
    }
    let marks_alpha = settings.opacity * alpha;
    if let Some((face, art)) = game {
        game::icons(art.frame, face, (&area, marks_alpha), parts);
        backdrop::rim(&area, alpha, heat, (frame, settings), cx, parts);
        return;
    }
    draw_marks(&marks::marks(hud), &stage, (marks_alpha, MARK_Z), art, cx, parts);
    let size = match overlay.spot {
        Spot::Screen => ARROW_SIZE,
        Spot::Corner => SMALL_ARROW_SIZE,
    };
    let tones = [token_keys::PRIMARY, token_keys::OVERLAY].map(|key| fade(colour(cx, key), marks_alpha));
    let head = arrow(area.car, view.direction(car.heading), size * stage.scale, (tones[0], tones[1]), (ARROW_Z, cx));
    parts.extend(head.map(|image| Box::new(image) as Box<dyn Component>));
    if overlay.spot == Spot::Corner {
        backdrop::rim(&area, alpha, heat, (frame, settings), cx, parts);
    }
}

/// Whether the ring round the corner map shows the car's heat, so nothing else has to.
pub fn shows_heat(feed: &CustomFeed) -> bool {
    let hud = &feed.hud;
    let corner = Overlay::of(feed.settings.map_mode, feed.settings.map_opacity).spot == Spot::Corner;
    corner && !hud.drag && hud.map_car.or(hud.minimap).is_some() && backdrop::heat(hud).is_some()
}

/// The road colours for `opacity` (the roads' opacity times the overlay's fade) and `detail` (the Expanded map's
/// paths), from the active theme's tokens (`theme.line`, `theme.line_minor`, `theme.line_faint`, `theme.overlay`). The
/// full-screen map (`custom/full_map`) draws its roads in the same look.
pub fn road_look(cx: &LayoutCx<'_>, high_contrast: bool, (opacity, detail): (f32, f32), scale: f32) -> RoadLook {
    let under = match high_contrast {
        true => 1.0,
        false => UNDER_SHARE,
    };
    RoadLook {
        main: fade(colour(cx, token_keys::LINE), opacity),
        side: fade(colour(cx, token_keys::LINE_MINOR), opacity * SIDE_SHARE),
        path: fade(colour(cx, token_keys::LINE_FAINT), opacity * detail),
        under: fade(colour(cx, token_keys::OVERLAY), opacity * under),
        scale,
    }
}
