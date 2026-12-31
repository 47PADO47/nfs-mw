//! The player's own tracks on the radio (`docs/specs/custom-music.md`).
//!
//! [`Library`] holds the tracks of the folders and playlists the config names; [`Queue`] orders one list's tracks;
//! [`choose_source`] decides whether the next track is an EA Trax song or a custom one; [`catalog`] opens each source as blocks
//! of frames; [`caption`] gives the title and artist the HUD shows. [`Custom`] keeps these for the radio.

mod carbon;
pub(crate) mod catalog;
mod decode;
mod label;
mod library;
mod play;
mod queue;
mod rotation;
#[cfg(test)]
pub(crate) mod test_files;
mod wave;

use std::path::PathBuf;

use catalog::Catalog;
pub use label::{Caption, caption};
pub use library::Library;
pub use queue::Queue;
pub use rotation::{Source, choose as choose_source};
use std::sync::Arc;

use crate::audio::radio::Mode;
use crate::settings::CustomMode;

/// One audio file of the library.
#[derive(Debug, Clone, PartialEq)]
pub struct CustomTrack {
    pub path: PathBuf,
    /// The title a playlist gave the file (`#EXTINF`), when one did.
    pub title: Option<String>,
    /// The artist a playlist gave the file, when one did.
    pub artist: Option<String>,
    /// The length a playlist gave, in seconds.
    pub length_secs: Option<f32>,
}

/// The custom side of the radio: the library, one queue per list, the source last chosen, and how the two are mixed.
#[derive(Debug, Default)]
pub struct Custom {
    pub(super) library: Arc<Catalog>,
    lists: [Vec<usize>; 2],
    /// One queue per list, in the radio's list order (front end, then in game).
    queues: [Queue; 2],
    /// The source of the last track picked fresh (not from the history); the mix alternates from it.
    last: Option<Source>,
    mode: CustomMode,
    /// The fade-out of a custom track stopped before its end, in seconds.
    fade_secs: f32,
}

impl Custom {
    pub fn new(library: Arc<Catalog>) -> Self {
        let lists = library.lists();
        let queues = [Queue::new(lists[0].len()), Queue::new(lists[1].len())];
        Self { mode: library.rotation, fade_secs: library.fade, library, lists, queues, last: None }
    }

    /// Whether the library has no tracks (the feature is off, or nothing was found).
    pub fn is_empty(&self) -> bool {
        self.library.tracks.is_empty()
    }

    /// The tracks of list `list` (0 front end, 1 in game): track numbers in list order.
    pub fn list(&self, list: usize) -> &[usize] {
        &self.lists[list]
    }

    pub(super) fn remove(&mut self, n: usize) {
        for (list, queue) in self.lists.iter_mut().zip(&mut self.queues) {
            list.retain(|&i| i != n);
            *queue = Queue::new(list.len());
        }
    }

    pub fn track_count(&self) -> usize {
        self.library.tracks.len()
    }

    pub fn mode(&self) -> CustomMode {
        self.mode
    }

    pub fn fade_secs(&self) -> f32 {
        self.fade_secs
    }

    /// The source of the next track of list `list`, when a fresh pick is made. `has_trax` says whether the EA Trax
    /// list of the same context has songs.
    pub fn choose(&mut self, list: usize, has_trax: bool) -> Option<Source> {
        let has_custom = !self.lists[list].is_empty();
        let source = choose_source(self.mode, has_trax, has_custom, self.last)?;
        self.last = Some(source);
        Some(source)
    }

    /// The next custom track of list `list`, as a track number, in the radio's order.
    pub fn next_track(&mut self, list: usize, mode: Mode, random: &mut dyn FnMut(usize) -> usize) -> Option<usize> {
        let position = self.queues[list].next(mode, random)?;
        self.lists[list].get(position).copied()
    }
}
