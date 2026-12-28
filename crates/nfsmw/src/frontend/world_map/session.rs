//! One open map: the filter tab, the camera and the blip the cursor is focused on. [`WorldMap::frame`] takes one
//! frame of input and says whether the map stays, closes, or asks for a GPS route on the focused blip.

use super::legend::VISIBLE_ROWS;
use super::{Camera, Filter, PICK_RADIUS, nearest};

/// A blip on the map. `world` is metres in render space (x forward, y left); `map` is its place on the picture,
/// 0..1 on both axes (`blackbox_minimap::Calibration::to_map`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PlacedBlip {
    pub style: &'static str,
    pub world: [f32; 2],
    pub map: [f32; 2],
}

/// One frame of player input, already mapped to the map's controls. Callers fill only what they read.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct MapInput {
    /// The cursor in view units (0..1, top left origin), `None` while it is outside the map.
    pub cursor: Option<[f32; 2]>,
    /// The pan this frame, in view units (a drag moves the picture with the pointer).
    pub drag: [f32; 2],
    /// A pad owns the pointer until the mouse moves. Delta is in view widths.
    pub pad_delta: Option<[f32; 2]>,
    /// Step through this tab's icons in list order.
    pub jump: i8,
    pub clear: bool,
    pub visibility: bool,
    /// Scroll lines this frame: positive zooms in.
    pub zoom_lines: f32,
    /// "Zoom All" was pressed: back to the whole picture.
    pub zoom_all: bool,
    pub next_filter: bool,
    pub previous_filter: bool,
    /// A tab that was clicked, by its place among [`Filter::ALL`].
    pub filter: Option<usize>,
    /// A left click: asks for GPS on the blip the cursor is on (the hovered/attached blip).
    pub click: bool,
    /// Enter: asks for GPS on the attached blip.
    pub accept: bool,
    /// Right click: the same as Enter.
    pub secondary: bool,
    /// Escape or the back button: unfocuses the blip, or closes the map.
    pub back: bool,
    /// The legend key: shows or hides the themed map's legend.
    pub toggle_legend: bool,
    /// The picture is the whole screen (the themed full-screen map): the cursor is over it wherever it is in the window,
    /// not only inside the square view.
    pub full_screen: bool,
}

/// What the map does after a frame.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Outcome {
    /// Keep the map open.
    Stay,
    /// Close the map.
    Close,
    /// The player asked for GPS on the focused blip at this index into the slice given to [`WorldMap::frame`]. The
    /// caller opens the game's `Dialog.fng` Yes/No confirm; Yes closes the map (setting the route is a later step).
    AskGps(usize),
    AskClear,
    /// A click on the picture away from every blip, in a world with Carbon's city joined (`free_pick`): asks for GPS to that
    /// place, in picture units.
    AskGpsAt([f32; 2]),
}

/// The state of an open map. A new one is [`WorldMap::new`]: the Locations tab, the whole picture, nothing attached.
#[derive(Debug, Clone, PartialEq)]
pub struct WorldMap {
    pub filter: Filter,
    pub camera: Camera,
    /// The blip the cursor is on (an index into the blips given to [`WorldMap::frame`]). Hovering the map over a blip
    /// of the filter focuses it; moving away unfocuses. The cursor snaps onto it (the "square"); the GPS confirm names it.
    pub attached: Option<usize>,
    /// The mouse's place in the view (0..1 on each axis over the picture), for drawing the free cross cursor. `None`
    /// off the window.
    pub cursor: Option<[f32; 2]>,
    /// The first row the themed legend shows: the scroll offset into the current filter's blips. Scrolling while the
    /// cursor is off the picture moves it; switching the tab resets it.
    pub list_scroll: usize,
    /// Whether the themed full-screen map shows its legend of icons.
    pub legend_open: bool,
    /// A click away from the blips asks for GPS to that place (a joined world, whose other city has no blips).
    pub free_pick: bool,
    /// Do not immediately reattach after Back, or lose a chosen icon in a stack.
    pub(super) hold_focus: bool,
    /// Physical pointer before a keyboard jump moved the map cursor onto a blip.
    pointer: Option<[f32; 2]>,
    pub editing: Option<usize>,
    pub hidden: Vec<&'static str>,
}

impl Default for WorldMap {
    fn default() -> Self {
        Self::new()
    }
}

impl WorldMap {
    pub fn new() -> Self {
        Self {
            filter: Filter::DEFAULT,
            camera: Camera::zoom_all(),
            attached: None,
            cursor: None,
            list_scroll: 0,
            legend_open: true,
            free_pick: false,
            hold_focus: false,
            pointer: None,
            editing: None,
            hidden: Vec::new(),
        }
    }

    /// The indices of the blips the current filter shows, in the order given. This is the right-side list.
    pub fn listed(&self, blips: &[PlacedBlip]) -> Vec<usize> {
        blips
            .iter()
            .enumerate()
            .filter(|(_, b)| self.filter.contains(b.style) && !self.hidden.contains(&b.style))
            .map(|(i, _)| i)
            .collect()
    }

    /// One frame: zoom/pan or scroll the list, switch the tab, focus the blip under the cursor, and handle the GPS
    /// press and back. Hovering the picture over a blip of the filter focuses it (the cursor snaps onto it); a left
    /// click, Enter or a right click on the focused blip asks for GPS (the caller opens the Yes/No dialog).
    pub fn frame(&mut self, input: &MapInput, blips: &[PlacedBlip]) -> Outcome {
        if self.visibility_input(input, blips) {
            return Outcome::Stay;
        }
        let previous = (self.cursor, self.camera, self.filter);
        let mut on_map = match input.full_screen {
            true => input.cursor.is_some(),
            false => input.cursor.is_some_and(on_picture),
        };
        if input.toggle_legend {
            self.legend_open = !self.legend_open;
        }
        self.switch_filter(input);
        match input.pad_delta {
            Some(delta) => {
                if input.zoom_lines != 0.0
                    && let Some(blip) = self.attached.and_then(|i| blips.get(i))
                {
                    self.cursor = Some(self.camera.to_view(blip.map));
                }
                self.move_stick(delta, input);
                on_map = true;
            }
            None => {
                let moved = self.pointer != input.cursor || input.click || input.secondary;
                let zoom = input.zoom_lines != 0.0 || input.zoom_all;
                if !self.hold_focus || moved || zoom || self.filter != previous.2 {
                    self.cursor = input.cursor;
                    self.hold_focus = false;
                }
                self.move_or_scroll(input, on_map, blips);
            }
        }
        self.pointer = input.cursor;
        if previous != (self.cursor, self.camera, self.filter) || input.click || input.secondary {
            self.hold_focus = false;
        }
        if input.jump != 0 {
            self.jump(input.jump, blips);
        }
        // Hovering the picture focuses the nearest blip of the filter; moving off a blip (still on the picture)
        // unfocuses. Off the picture (over the legend) the focus is left as it was.
        if let (true, Some(cursor)) = (on_map, self.cursor)
            && !self.hold_focus
        {
            self.attached = self.pick(cursor, blips);
        }
        if input.back {
            if input.pad_delta.is_some() {
                return Outcome::Close;
            }
            self.hold_focus = true;
            return self.back();
        }
        if input.clear {
            return Outcome::AskClear;
        }
        if (input.click || input.accept || input.secondary)
            && let Some(index) = self.attached
        {
            return Outcome::AskGps(index);
        }
        if (input.click || input.accept)
            && self.free_pick
            && on_map
            && self.attached.is_none()
            && let Some(cursor) = self.cursor
        {
            return Outcome::AskGpsAt(self.camera.to_picture(cursor));
        }
        Outcome::Stay
    }

    /// The scroll wheel zooms the map when the cursor is over the picture, and scrolls the themed legend's list when
    /// it is off it. A drag pans the picture. Zoom All (the Z key) always resets the camera.
    fn move_or_scroll(&mut self, input: &MapInput, on_map: bool, blips: &[PlacedBlip]) {
        if input.zoom_all {
            self.camera = self.camera.go_home();
            return;
        }
        if on_map {
            self.camera.step(input.zoom_lines);
            self.camera.pan(input.drag);
            return;
        }
        self.scroll_list(input.zoom_lines, blips);
    }

    /// Scrolls the themed legend's list (the map's own FEng list is never scrolled). Wheel up shows earlier rows.
    fn scroll_list(&mut self, lines: f32, blips: &[PlacedBlip]) {
        let step = lines.round() as i32;
        if step == 0 {
            return;
        }
        let max = self.listed(blips).len().saturating_sub(VISIBLE_ROWS) as i32;
        self.list_scroll = (self.list_scroll as i32 - step).clamp(0, max) as usize;
    }

    /// A new tab unfocuses (it named a blip the tab may no longer show) and resets the list scroll.
    fn switch_filter(&mut self, input: &MapInput) {
        let clicked = input.filter.and_then(|at| Filter::ALL.get(at)).filter(|filter| **filter != self.filter);
        let next = if let Some(filter) = clicked {
            *filter
        } else if input.next_filter {
            self.filter.next()
        } else if input.previous_filter {
            self.filter.previous()
        } else {
            return;
        };
        self.filter = next;
        self.attached = None;
        self.list_scroll = 0;
    }

    /// The nearest blip of the filter to the cursor, as an index into `blips`.
    fn pick(&self, cursor: [f32; 2], blips: &[PlacedBlip]) -> Option<usize> {
        let shown = self.listed(blips);
        let views: Vec<[f32; 2]> = shown.iter().map(|&i| self.camera.to_view(blips[i].map)).collect();
        nearest(&views, cursor, PICK_RADIUS).map(|at| shown[at])
    }

    /// Back: unfocuses the blip, then closes the map.
    fn back(&mut self) -> Outcome {
        if self.attached.is_some() {
            self.attached = None;
            return Outcome::Stay;
        }
        Outcome::Close
    }
}

/// Whether a cursor (view units) is over the picture (0..1 on both axes); off it, it is over the chrome/legend.
fn on_picture(cursor: [f32; 2]) -> bool {
    cursor.iter().all(|v| (0.0..=1.0).contains(v))
}

/// The distance in metres from the player to `blip`, both in render space.
pub fn distance_metres(player: [f32; 2], blip: &PlacedBlip) -> f32 {
    let dx = blip.world[0] - player[0];
    let dy = blip.world[1] - player[1];
    (dx * dx + dy * dy).sqrt()
}
