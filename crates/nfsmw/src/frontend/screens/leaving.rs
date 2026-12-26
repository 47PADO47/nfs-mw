//! The pages that have just gone, on their way out (`docs/specs/custom-hud/menus.md` section 2.1).
//!
//! A look that draws its pages itself has nothing to draw a closed page with: its list is gone with it. So the layer each
//! page was last drawn as is kept, and when the page is no longer up that layer is drawn over the next one for
//! [`LEAVE_SECS`], fainter every frame and moving a little to the left. It is a picture and nothing more: the next page
//! has the input from its first frame, and a page that opens in between is not held up.
//!
//! The dark under a page stays with the page that comes, when that one stands on the same kind (`menu/shade.rs`).

use std::sync::Arc;

use blackbox_ui::{UiNode, UiTree};

use crate::ui::theme::custom::menu::SHADES;
use crate::ui::theme::{ElementId, HintPlace, MenuList, MenuStyle, faded};

/// How long a page takes to leave, in seconds: about half of what one takes to come.
const LEAVE_SECS: f32 = 0.13;
/// How far it moves on the way, canvas units.
const TRAVEL: f32 = 20.0;
/// The line of the hints and the description is below this, canvas units from the middle. It is in the same place on every
/// page, so it changes over at once: two of them in one another are a smear.
const FOOT: f32 = 190.0;
/// The longest step the menus' clock takes for a frame, in seconds. A page is often opened by a frame that loads
/// something: the page's movement waits for it, where the wall clock would be past its end.
const LONGEST_STEP: f32 = 1.0 / 20.0;

/// The clock the menus move by.
#[derive(Default)]
pub struct MenuClock(f32);

impl MenuClock {
    /// The time after a frame of `dt` seconds.
    pub fn tick(&mut self, dt: f32) -> f32 {
        self.0 += dt.clamp(0.0, LONGEST_STEP);
        self.0
    }
}

/// A page as it was last drawn. The slot and the title tell it from the next one.
pub struct Page {
    slot: ElementId,
    title: String,
    style: MenuStyle,
    layer: Arc<UiTree>,
}

impl Page {
    pub fn new(slot: ElementId, title: String, style: MenuStyle, layer: Arc<UiTree>) -> Self {
        Self { slot, title, style, layer }
    }

    fn is(&self, other: &Page) -> bool {
        self.slot == other.slot && self.title == other.title
    }
}

/// The pages of the last frame, and the ones that are leaving.
#[derive(Default)]
pub struct Leaving {
    up: Vec<Page>,
    gone: Vec<(Page, f32)>,
}

/// Whether a page of `style` is seen off. The others end by themselves: what is on them has faded or something covers them.
fn leaves(style: MenuStyle) -> bool {
    !matches!(style, MenuStyle::Loading | MenuStyle::Splash | MenuStyle::Story | MenuStyle::Photo | MenuStyle::Credits)
}

/// Leaves the line of the hints to the topmost page that has one: `taken` says whether a page over `list` has it. Two of
/// them on that line would show through each other while the upper page comes in.
pub fn one_foot(list: &mut MenuList, taken: &mut bool) {
    if *taken {
        list.hints.retain(|hint| hint.place != HintPlace::Foot);
        return;
    }
    *taken = list.hints.iter().any(|hint| hint.place == HintPlace::Foot);
}

impl Leaving {
    /// Takes the pages of the frame at `time`, topmost first, and returns the layers to draw over them, the last one gone
    /// on top.
    pub fn follow(&mut self, pages: Vec<Page>, time: f32) -> Vec<UiTree> {
        for page in std::mem::replace(&mut self.up, pages) {
            if leaves(page.style) && !self.up.iter().any(|up| up.is(&page)) {
                self.gone.push((page, time));
            }
        }
        // A page that is back is not leaving any more.
        let up = &self.up;
        let on_its_way = |since: f32| (0.0..LEAVE_SECS).contains(&(time - since));
        self.gone.retain(|(page, since)| on_its_way(*since) && !up.iter().any(|up| up.is(page)));
        self.gone.iter().rev().map(|(page, since)| self.leave(page, (time - since) / LEAVE_SECS)).collect()
    }

    /// The layer of `page` when it is `along` its way, 0 to 1.
    fn leave(&self, page: &Page, along: f32) -> UiTree {
        let up = |name: u32| self.up.iter().any(|up| up.layer.nodes.iter().any(|node| node.name_hash == name));
        let kept = SHADES.map(|name| (name, up(name)));
        let stays = |name: u32| kept.contains(&(name, true));
        let foot =
            |node: &UiNode| !self.up.is_empty() && node.world.w_axis.y > FOOT && !SHADES.contains(&node.name_hash);
        let goes = |node: &UiNode| !stays(node.name_hash) && !foot(node);
        // Most of it is gone in the first half, before the words of the next page are there to be read.
        faded(&page.layer, (1.0 - along).powi(3), -TRAVEL * along * along, goes)
    }
}

#[cfg(test)]
#[path = "leaving_tests.rs"]
mod tests;
