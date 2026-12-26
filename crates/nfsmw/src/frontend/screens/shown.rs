//! The trees the stack shows, kept from one frame to the next.
//!
//! A screen's tree is its package's tree with the footer hints drawn on it. The runtime counts the changes to a package
//! (`Runtime::revision`), and the hints are a function of the screen's name, its footer, the bindings, the input device,
//! the custom font state (the hint widths are laid out with the fonts) and, on the main menu, whether a profile is
//! loaded (`prompts::hint_set`). Nothing else reaches the tree, so while that key holds, the decorated tree of the last
//! frame is still the right one and is handed on by cloning its `Arc` instead of being built again.

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use blackbox_feng::{PackageId, UiTree};
use glam::Vec2;

use super::{Screen, Screens};
use crate::career::CareerHandle;
use crate::frontend::logic::Footer;
use crate::frontend::prompts::{self, HintArea};
use crate::input::{Action, Bindings, InputDevice};
use crate::settings::custom_fonts;
use crate::ui::theme::{ElementId, MenuList, MenuStyle};

/// Numbers the trees that were built, across all screens, so a number names one tree's content for good (an `Arc` can be
/// rebuilt in place at the same address, a number is never used twice).
static SERIAL: AtomicU64 = AtomicU64::new(1);

/// One stack screen's tree for the frame, with the menu slot it is drawn for.
pub struct Presented {
    /// The decorated tree. The same `Arc` as last frame's while the screen did not change.
    pub tree: Arc<UiTree>,
    /// Names the content of `tree` (see [`SERIAL`]): equal numbers mean equal trees.
    pub serial: u64,
    pub slot: Option<ElementId>,
    /// The screen's entries, for a theme that lays them out itself (icon menus only).
    pub list: Option<MenuList>,
    /// The screen's file name.
    pub name: String,
}

/// What a decorated tree was built from, apart from the bindings.
#[derive(Clone, Copy, PartialEq)]
struct Key {
    package: PackageId,
    revision: u64,
    footer: Footer,
    device: InputDevice,
    fonts: custom_fonts::Active,
    signed_in: bool,
    covered_photo: bool,
    covered_sheet: bool,
    /// The window's width over its height, for the dim panel's stretch (bits of the f32).
    aspect: u32,
}

/// The last decorated tree of a screen, and what it was built from.
#[derive(Default)]
pub(super) struct Cache {
    key: Option<Key>,
    bindings: Option<Bindings>,
    pub tree: Arc<UiTree>,
    /// The hints of the tree that a click presses.
    pub hints: Vec<HintArea>,
    pub serial: u64,
    /// How many times the tree was built (the tests count them).
    #[cfg(test)]
    builds: u64,
}

impl Cache {
    /// Whether the tree was built from `key` and `bindings`.
    fn is_current(&self, key: &Key, bindings: &Bindings) -> bool {
        self.key.as_ref() == Some(key) && self.bindings.as_ref().is_some_and(|kept| kept.0 == bindings.0)
    }
}

/// A screen's cache. The tree is looked up through `&Screens` (the frame's systems only read the stack), so it is behind
/// a lock that only that one caller takes.
#[derive(Default)]
pub(super) struct Shown {
    cache: Mutex<Cache>,
}

impl Shown {
    pub(super) fn lock(&self) -> MutexGuard<'_, Cache> {
        // Each write replaces whole fields, so a poisoned cache is still one that rebuilds on a key it does not hold.
        self.cache.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl Screens {
    /// Whether a screen of the rap sheet is anywhere in the stack.
    pub fn rap_sheet_open(&self) -> bool {
        self.stack
            .iter()
            .any(|s| crate::frontend::career_screens::rap_sheet::is_rap_sheet_screen(&s.name.to_ascii_lowercase()))
    }

    /// The screen's decorated tree, built again only when what it was built from changed.
    fn shown<'s>(&self, screen: &'s Screen, bindings: &Bindings, device: InputDevice) -> MutexGuard<'s, Cache> {
        let key = Key {
            package: screen.id,
            revision: self.runtime.revision(screen.id),
            footer: screen.logic.footer(),
            device,
            fonts: custom_fonts::active(),
            signed_in: CareerHandle::shared().is_loaded(),
            covered_sheet: self.stack.last().is_some_and(|top| prompts::sheets::covered(&screen.name, &top.name)),
            covered_photo: screen.name.eq_ignore_ascii_case(super::super::ids::screen::PHOTO)
                && self.stack.last().is_some_and(|top| top.id != screen.id),
            aspect: self.aspect.to_bits(),
        };
        let mut guard = screen.shown.lock();
        if guard.is_current(&key, bindings) {
            return guard;
        }
        let cache = &mut *guard;
        // The frame cell may still hold the last tree; then it is left alone and this one is built from scratch.
        if Arc::get_mut(&mut cache.tree).is_none() {
            cache.tree = Arc::new(UiTree::default());
        }
        let tree = Arc::get_mut(&mut cache.tree).expect("a tree nobody else holds");
        self.runtime.tree_into(screen.id, tree);
        crate::frontend::captions::challenge_text(tree, &screen.name);
        if screen.name.eq_ignore_ascii_case(super::pause_background::NAME) {
            super::pause_background::stretch_to_window(tree, self.aspect);
        }
        let own_footer = prompts::package_footer::owns(&screen.name, key.footer, bindings, device);
        cache.hints = match (key.covered_photo, own_footer) {
            (true, _) => {
                prompts::race::cover_photo(tree);
                Vec::new()
            }
            // The package's own footer, as the original draws it (`prompts/package_footer.rs`).
            (false, true) => {
                let def = self.runtime.package(screen.id);
                let flags = |node: &blackbox_feng::UiNode| {
                    def.and_then(|d| d.objects.get(node.index)).filter(|o| o.guid == node.guid).map_or(0, |o| o.flags)
                };
                crate::frontend::garage_ui::prompts::paint_controls(tree, &screen.name, bindings, device);
                let hits = prompts::package_footer::apply(tree, flags, &screen.name, key.footer, bindings, device);
                prompts::package_footer::update_bindings(
                    tree,
                    &screen.name,
                    key.footer,
                    bindings,
                    device,
                    &self.assets,
                );
                hits
            }
            (false, false) if key.covered_sheet => {
                prompts::sheets::cover(tree);
                Vec::new()
            }
            (false, false) => prompts::decorate(tree, &screen.name, key.footer, bindings, device, &self.assets),
        };
        cache.key = Some(key);
        match cache.bindings.as_mut() {
            Some(kept) => kept.0.clone_from(&bindings.0),
            None => cache.bindings = Some(bindings.clone()),
        }
        cache.serial = SERIAL.fetch_add(1, Ordering::Relaxed);
        #[cfg(test)]
        {
            cache.builds += 1;
        }
        guard
    }

    /// The trees to draw, lowest screen first.
    #[cfg(test)]
    pub fn trees(&self) -> Vec<UiTree> {
        self.visible_screens().map(|s| self.runtime.tree(s.id)).collect()
    }

    /// The trees to draw this frame, lowest first, each with its menu slot. The decorated trees are what the presenter
    /// gets, so the menu cell (`ui/theme/original/frame.rs`) holds the same ones. A screen that did not change since the
    /// last call hands over the same `Arc`.
    pub fn presented(&self, bindings: &Bindings, device: InputDevice) -> Vec<Presented> {
        let mut presented = Vec::with_capacity(self.stack.len());
        for screen in self.visible_screens() {
            let (tree, serial) = {
                let shown = self.shown(screen, bindings, device);
                (shown.tree.clone(), shown.serial)
            };
            // Most of the garage's pages, the loading screens, the inbox, the lists of races, the rap sheet and the pages behind
            // the Blacklist are lists under the Custom look. The others keep their package, on no slot.
            let mut list = self.list_of(screen, bindings, device);
            // Another screen is over the photo: its print stays, without its figures and its hints.
            if let Some(photo) = list.as_mut().filter(|list| list.style == MenuStyle::Photo)
                && self.stack.last().is_some_and(|top| top.id != screen.id)
            {
                photo.entries.clear();
                photo.hints.clear();
            }
            presented.push(Presented {
                tree,
                serial,
                slot: screen.slot.filter(|slot| !takes_list(*slot, &screen.name) || list.is_some()),
                list,
                name: screen.name.clone(),
            });
        }
        presented
    }

    pub(super) fn visible_start(&self) -> usize {
        self.stack.iter().rposition(|screen| screen.logic.covers_screens()).unwrap_or(0)
    }

    /// The trees alone, lowest first (the tests read them; the presenter takes [`Self::presented`]).
    #[cfg(test)]
    pub fn presented_trees(&self, bindings: &Bindings, device: InputDevice) -> Vec<UiTree> {
        self.presented(bindings, device).into_iter().map(|presented| (*presented.tree).clone()).collect()
    }

    /// How many decorated trees the screens of the stack have built (the tests compare it between frames).
    #[cfg(test)]
    pub fn tree_builds(&self) -> u64 {
        self.stack.iter().map(|screen| screen.shown.lock().builds).sum()
    }

    /// The footer hint of the top screen under a point that a click presses, as the screen draws it now.
    pub fn hint_at(&self, point: Vec2, bindings: &Bindings, device: InputDevice) -> Option<Action> {
        let top = self.stack.last()?;
        if top.logic.vertical() {
            let list = self.list_of(top, bindings, device)?;
            return self.geometry.hint_at(&list, point, self.aspect);
        }
        let shown = self.shown(top, bindings, device);
        shown.hints.iter().find(|h| h.covers(point)).map(|h| h.action)
    }
}

/// Whether the screen called `name` is only on `slot` while it publishes a list. The tuning page's questions share the
/// dialogs' slot, but only Custom draws them.
fn takes_list(slot: ElementId, name: &str) -> bool {
    if name.eq_ignore_ascii_case(super::super::ids::screen::IN_GAME_DIALOG) {
        return true;
    }
    matches!(
        slot,
        ElementId::Blacklist
            | ElementId::Garage
            | ElementId::Loading
            | ElementId::Photo
            | ElementId::RaceResults
            | ElementId::RapSheet
            | ElementId::RegionUnlock
            | ElementId::Sms
            | ElementId::TrackSelect
    )
}

#[cfg(test)]
mod tests {
    use bevy_input::keyboard::KeyCode;

    use super::*;

    fn key(revision: u64) -> Key {
        Key {
            package: PackageId(1),
            revision,
            footer: Footer::Standard,
            device: InputDevice::Keyboard,
            fonts: custom_fonts::active(),
            signed_in: false,
            covered_photo: false,
            covered_sheet: false,
            aspect: 0,
        }
    }

    fn built(key: Key, bindings: &Bindings) -> Cache {
        Cache { key: Some(key), bindings: Some(bindings.clone()), ..Cache::default() }
    }

    #[test]
    fn a_tree_is_current_for_the_key_and_bindings_it_was_built_from() {
        let bindings = Bindings::default();
        let cache = built(key(3), &bindings);
        assert!(cache.is_current(&key(3), &bindings));
        assert!(!cache.is_current(&key(4), &bindings), "the package moved");
        assert!(!Cache::default().is_current(&key(3), &bindings), "nothing was built yet");
    }

    #[test]
    fn another_footer_device_or_font_state_is_not_current() {
        let bindings = Bindings::default();
        let cache = built(key(1), &bindings);
        assert!(!cache.is_current(&Key { footer: Footer::BackOnly, ..key(1) }, &bindings));
        assert!(!cache.is_current(&Key { device: InputDevice::Xbox, ..key(1) }, &bindings));
        assert!(!cache.is_current(&Key { signed_in: true, ..key(1) }, &bindings));
        let fonts = custom_fonts::Active { enabled: !key(1).fonts.enabled, ..key(1).fonts };
        assert!(!cache.is_current(&Key { fonts, ..key(1) }, &bindings));
    }

    #[test]
    fn a_rebound_key_is_not_current() {
        let bindings = Bindings::default();
        let cache = built(key(1), &bindings);
        let mut rebound = bindings.clone();
        rebound.rebind_key(Action::MenuAccept, KeyCode::KeyQ);
        assert!(!cache.is_current(&key(1), &rebound));
    }
}
