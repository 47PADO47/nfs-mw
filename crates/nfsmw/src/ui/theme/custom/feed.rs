//! The one shared cell every Custom HUD component reads (ADR 0013, decision 2): the frame's [`HudState`], the
//! `[custom_hud]` options, the speed unit, the frame clock and the window.
//!
//! The same producer rule as `drive_feed.rs` and `radio_feed.rs`: the HUD plugin sets the cell once per frame
//! (`hud/plugin.rs`, `present`), and the components only read it. The HUD state is behind an `Arc`, so the plugin
//! clones it once per frame and a component's read is a reference count, not a copy. The cell is `Send + Sync`, as
//! `Theme` requires.
//!
//! The Remastered theme does not read this cell: it keeps `DriveFeedCell`.

use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use blackbox_ui::notify::Priority;

use crate::hud::{ChipKind, HudState, MapFace, NoticeCategory, NoticeId};
use crate::settings::hud::HudSettings;
use crate::settings::{SpeedUnits, Transmission};
use crate::ui::present::{FENG_HEIGHT, Screen};

use super::cluster::ClusterMemory;
use super::layout::{CANVAS, HudBox, SAFE_INSET};
use super::map::memory::MapMemoryCell;
use super::markers::MarkerMemoryCell;
use super::memory::LayoutMemory;
use super::police_camera::memory::CameraCell;
use crate::ui::prompts::Prompt;

/// What the notification manager shows this frame (`hud/notify/view.rs` fills it from the queue and the feedback lane):
/// the notices, the lane's chip and the nitrous pulse, with their text already in the current language.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct NotificationView {
    /// The visible notices, top down: the most urgent first, then the oldest.
    pub notices: Vec<NoticeView>,
    /// The feedback lane's chip, if one is up.
    pub chip: Option<ChipView>,
    /// Seconds since the nitrous came on, while its pulse runs; the cluster's nitrous bar pulses from it.
    pub nitrous_age: Option<f32>,
}

/// One notice on the screen.
#[derive(Clone, Debug, PartialEq)]
pub struct NoticeView {
    pub id: NoticeId,
    pub priority: Priority,
    pub category: NoticeCategory,
    /// The text, in the current language, with its values.
    pub text: String,
    /// The second line, in the current language.
    pub secondary: Option<String>,
    /// The icon drawn beside the text (`custom/notify/icon.rs`).
    pub icon: &'static str,
    /// Seconds since it came up: its entry runs from 0, and a repeat folded into it does not reset it.
    pub age: f32,
    /// Seconds until it goes (infinite for one that stays until dismissed): its exit fade runs to 0.
    pub remaining: f32,
    /// The pushes folded into it, 1 for the first: the count badge shows more.
    pub count: u32,
}

/// The feedback lane's chip.
#[derive(Clone, Debug, PartialEq)]
pub struct ChipView {
    pub kind: ChipKind,
    /// The text, in the current language: the bounty delta as it counts up.
    pub text: String,
    pub icon: &'static str,
    /// Seconds since it came up; a repeat folded into it does not reset it.
    pub age: f32,
    /// Seconds until it goes.
    pub remaining: f32,
    /// The events folded into it (`Near miss ×3`).
    pub count: u32,
}

/// One frame of what the Custom HUD draws from.
#[derive(Clone, Debug, PartialEq)]
pub struct CustomFeed {
    /// The frame's HUD state, shared: cloning the feed does not copy it.
    pub hud: Arc<HudState>,
    /// The `[custom_hud]` options (`Settings::hud_options`).
    pub settings: HudSettings,
    /// The unit the player reads speed in (`Settings::speed_units`).
    pub units: SpeedUnits,
    /// Who changes gear (`Settings::transmission`): the cluster's shift cue also shows for a manual box past the shift
    /// point.
    pub transmission: Transmission,
    /// Seconds since the game started, on the frame clock. Animation runs on this, never on frame counts.
    pub elapsed_s: f32,
    /// The frame's length, in seconds, for the springs that integrate over time.
    pub delta_s: f32,
    /// The window, in points: the layout's content box comes from it (`layout.rs`).
    pub screen: Screen,
    /// The notifications on screen. `None` before the HUD plugin fills it (a viewer without the notification manager).
    pub notifications: Option<NotificationView>,
    /// The live binding of the Interact action on the device the player uses (`ui/prompts.rs`), for the entry card;
    /// `None` before the input is set up.
    pub interact: Option<Prompt>,
    /// The same of the action that opens the phone's messages.
    pub inbox: Option<Prompt>,
    /// Seconds the race's message card ("Six days later") has been up; it covers the whole window (`message_card.rs`).
    pub card_age: Option<f32>,
    /// Seconds since the police detector's last click, or since it saw the cop (`hud/radar.rs`).
    pub radar_beat: f32,
    /// The game's minimap in the HUD's tree, for the round map (`map/game.rs`). `None` without one: the drag HUD, or an
    /// install without the map.
    pub map_face: Option<MapFace>,
    /// The career's total bounty while the end of a chase tells it, and the seconds it has been up (`hud/total_bounty.rs`).
    pub total_bounty: Option<(u32, f32)>,
    /// Whether the rear-view mirror is on (`Settings::rear_view_mirror`).
    pub mirror: bool,
    /// How far down the top-left corner the performance readout reaches (`devtools/overlay.rs`), canvas units from the
    /// safe area's top; 0 without one. [`CustomFeedCell::get`] fills it.
    pub readout: f32,
    /// How much of the HUD shows, 0 to 1: it makes way for the Speedbreaker's bar (`speedbreaker.rs`).
    /// [`CustomFeedCell::get`] fills it.
    pub shown: f32,
}

impl CustomFeed {
    /// The HUD's frame for the feed's window and scale, clear of the performance readout, at what shows of the HUD.
    pub fn frame(&self) -> HudBox {
        HudBox::new(self.screen, self.settings.scale).with_top_clearance(self.readout).with_shown(self.shown)
    }
}

impl Default for CustomFeed {
    /// The empty feed the components read before the first frame: a default HUD state on the FEng canvas.
    fn default() -> Self {
        Self {
            hud: Arc::default(),
            settings: HudSettings::default(),
            units: SpeedUnits::default(),
            transmission: Transmission::default(),
            elapsed_s: 0.0,
            delta_s: 0.0,
            screen: CANVAS,
            notifications: None,
            interact: None,
            inbox: None,
            card_age: None,
            radar_beat: 0.0,
            map_face: None,
            total_bounty: None,
            mirror: false,
            readout: 0.0,
            shown: 1.0,
        }
    }
}

/// The shared cell. Clones share one feed, and one memory of the cluster's animation.
#[derive(Clone, Debug, Default)]
pub struct CustomFeedCell {
    feed: Arc<Mutex<CustomFeed>>,
    cluster: ClusterMemory,
    /// What the world markers keep between frames (`markers/memory.rs`): the components are rebuilt every frame.
    markers: MarkerMemoryCell,
    /// What the free-roam, race and pursuit layouts remember across frames (`memory.rs`): the components are rebuilt
    /// every frame, so their memory travels with the feed they read.
    memory: LayoutMemory,
    /// The state the map keeps between frames (`map/memory.rs`), since the theme makes a fresh map component every frame.
    map: MapMemoryCell,
    /// What a showing of the police camera keeps (`police_camera/memory.rs`).
    camera: CameraCell,
    /// What [`CustomFeed::readout`] is, as the bits of an `f32`: the overlay is drawn by another system than the HUD.
    readout: Arc<AtomicU32>,
}

/// The room left under the performance readout, canvas units.
const READOUT_GAP: f32 = 5.0;

impl CustomFeedCell {
    /// An empty cell: the components read [`CustomFeed::default`] until the plugin sets it.
    pub fn new() -> Self {
        Self::default()
    }

    /// Stores this frame's feed, replacing the previous frame's.
    pub fn set(&self, feed: CustomFeed) {
        *self.lock() = feed;
    }

    /// This frame's feed. The HUD state is shared, so the copy is cheap.
    pub fn get(&self) -> CustomFeed {
        let readout = f32::from_bits(self.readout.load(Ordering::Relaxed));
        let feed = CustomFeed { readout, ..self.lock().clone() };
        CustomFeed { shown: 1.0 - self.memory.frame(&feed).breaker, ..feed }
    }

    /// Says how much of the window's height, from its top, the readout in the top-left corner takes: 0 for none.
    pub fn set_readout(&self, share: f32) {
        let taken = match share > 0.0 {
            true => (share * FENG_HEIGHT - SAFE_INSET * FENG_HEIGHT + READOUT_GAP).max(0.0),
            false => 0.0,
        };
        self.readout.store(taken.to_bits(), Ordering::Relaxed);
    }

    /// What the cluster keeps between frames (its springs and pulses). The theme builds a new cluster each frame, so
    /// the memory lives with the feed it is stepped from.
    pub fn cluster(&self) -> &ClusterMemory {
        &self.cluster
    }

    /// The world markers' memory, shared by every clone of the cell.
    pub(super) fn markers(&self) -> MarkerMemoryCell {
        self.markers.clone()
    }

    /// The contextual layouts' memory.
    pub fn memory(&self) -> &LayoutMemory {
        &self.memory
    }

    /// The map's memory between frames, shared by every clone of the cell.
    pub fn map_memory(&self) -> MapMemoryCell {
        self.map.clone()
    }

    /// The police camera's memory.
    pub(super) fn camera(&self) -> &CameraCell {
        &self.camera
    }

    /// Ends the police camera's showing, so the next arrest starts its own. The HUD plugin says so on every frame without
    /// the camera, also on those it draws nothing.
    pub fn end_camera(&self) {
        self.camera.end();
    }

    /// The feed lock. A poisoned lock still holds a whole feed (each write replaces all of it), so the poison is
    /// ignored.
    fn lock(&self) -> MutexGuard<'_, CustomFeed> {
        self.feed.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

#[cfg(test)]
mod tests {
    use super::super::layout::Anchor;
    use super::*;

    #[test]
    fn an_empty_cell_reads_the_default_feed() {
        let feed = CustomFeedCell::new().get();
        assert_eq!(feed, CustomFeed::default());
        assert!(feed.notifications.is_none(), "no notification view before the plugin fills it");
    }

    #[test]
    fn a_readout_in_the_corner_lowers_the_top_left_only() {
        let cell = CustomFeedCell::new();
        let top = |anchor| cell.get().frame().place(anchor, (0.0, 0.0), (10.0, 10.0)).min_y();
        let (left, right) = (top(Anchor::TopLeft), top(Anchor::TopRight));
        cell.set_readout(0.1);
        assert!((top(Anchor::TopLeft) - (0.1 * FENG_HEIGHT - FENG_HEIGHT / 2.0 + READOUT_GAP)).abs() < 1e-3);
        assert_eq!(top(Anchor::TopRight), right);
        cell.set_readout(0.0);
        assert_eq!(top(Anchor::TopLeft), left);
    }

    #[test]
    fn set_replaces_the_feed_and_every_clone_reads_it() {
        let cell = CustomFeedCell::new();
        let reader = cell.clone();
        let hud = Arc::new(HudState { speed: 30.0, ..HudState::default() });
        let feed = CustomFeed {
            hud: Arc::clone(&hud),
            units: SpeedUnits::Imperial,
            elapsed_s: 12.5,
            delta_s: 1.0 / 60.0,
            screen: Screen { width: 2560.0, height: 1080.0, pixels_per_point: 1.0 },
            ..CustomFeed::default()
        };
        cell.set(feed.clone());
        let read = reader.get();
        assert_eq!(read, feed);
        assert!(Arc::ptr_eq(&read.hud, &hud), "the HUD state is shared, not copied");
        cell.set(CustomFeed::default());
        assert_eq!(reader.get(), CustomFeed::default(), "the next set replaces the whole feed");
    }
}
