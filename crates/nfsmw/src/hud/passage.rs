//! The HUD's way in and out under the Custom look **[ours]** (`docs/specs/custom-hud/menus.md` section 2.1). A menu
//! that opens over the game, a cutscene and the way back from both take the HUD off or put it on from one frame to the
//! next. The look fades it instead, for about as long as its menu pages take (`frontend/screens/leaving.rs`). The HUD that
//! goes is the one that was drawn last: nothing is bound or composed while it is hidden.

use std::time::Duration;

use blackbox_ui::UiTree;

use super::frame_cache::FrameCache;
use crate::ui::present::Screen;
use crate::ui::theme::faded;
use crate::ui::{Presenter, UiAssets};

/// How long the HUD takes to go and to come, in seconds, and the longest step of a frame.
const OUT_SECS: f32 = 0.13;
const IN_SECS: f32 = 0.18;
const LONGEST_STEP: f32 = 1.0 / 20.0;
/// What a frame spends on the pictures of a HUD on its way in.
const PICTURES: Duration = Duration::from_micros(1500);

/// How much of the HUD shows, 0 to 1.
#[derive(Debug, Default, Clone, Copy, PartialEq)]
pub(super) struct Passage(f32);

impl Passage {
    /// A frame of `dt` seconds with the HUD up. Without `fades` it is there at once.
    pub fn come(&mut self, dt: f32, fades: bool) -> f32 {
        self.0 = match fades {
            true => (self.0 + dt.min(LONGEST_STEP) / IN_SECS).min(1.0),
            false => 1.0,
        };
        self.0
    }

    /// A frame of `dt` seconds with the HUD hidden. Without `fades` it is gone at once.
    pub fn go(&mut self, dt: f32, fades: bool) -> f32 {
        self.0 = match fades {
            true => (self.0 - dt.min(LONGEST_STEP) / OUT_SECS).max(0.0),
            false => 0.0,
        };
        self.0
    }

    /// The time a frame has for new pictures: little while the HUD comes, which hides the ones that are late.
    pub fn pictures(self) -> Option<Duration> {
        (self.0 < 1.0).then_some(PICTURES)
    }

    /// The HUD's layer `tree` as much as it shows; `None` when that is all of it.
    pub fn over(self, tree: Option<&UiTree>) -> Option<UiTree> {
        tree.filter(|_| self.0 < 1.0).map(|tree| faded(tree, self.0, 0.0, |_| true))
    }

    /// The layers of the last HUD drawn, on their way out.
    pub fn leaving(self, cache: &FrameCache) -> Vec<UiTree> {
        let last = cache.last().filter(|_| self.0 > 0.0);
        last.map(|[radio, hud, _]| [radio, hud].map(|tree| faded(tree, self.0, 0.0, |_| true)).into())
            .unwrap_or_default()
    }

    /// A frame of `dt` seconds with the HUD hidden: what is left of it goes on the frame.
    pub fn draw_leaving(
        &mut self,
        (dt, fades): (f32, bool),
        cache: &FrameCache,
        (presenter, assets): (&mut Presenter, &UiAssets),
        screen: Screen,
        out: &mut crate::gui::UiOutput,
    ) {
        self.go(dt, fades);
        for layer in self.leaving(cache).iter().filter(|layer| !layer.nodes.is_empty()) {
            presenter.0.present(layer, assets, screen, out);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use blackbox_ui::UiNode;

    const FRAME: f32 = 1.0 / 60.0;

    #[test]
    fn the_hud_comes_and_goes_over_a_few_frames_and_can_turn_round() {
        let mut passage = Passage::default();
        assert!(passage.come(FRAME, true) < 0.2);
        for _ in 0..20 {
            passage.come(FRAME, true);
        }
        assert_eq!((passage, passage.pictures()), (Passage(1.0), None));
        let left = passage.go(FRAME, true);
        assert!(left > 0.8 && left < 1.0 && passage.pictures().is_some());
        assert!(passage.come(FRAME, true) > left, "back before it was gone");
        for _ in 0..20 {
            passage.go(FRAME, true);
        }
        assert_eq!(passage, Passage(0.0));
        assert!(passage.come(5.0, true) < 0.5, "a frame that loads something does not eat the way in");
    }

    #[test]
    fn a_look_that_does_not_fade_it_has_it_at_once() {
        let mut passage = Passage::default();
        assert_eq!((passage.come(FRAME, false), passage.go(FRAME, false)), (1.0, 0.0));
    }

    #[test]
    fn a_hud_that_is_all_there_is_not_copied() {
        let tree = UiTree { nodes: vec![UiNode { world_colour: [255; 4], ..UiNode::default() }], draw_order: vec![0] };
        assert!(Passage(1.0).over(Some(&tree)).is_none());
        assert_eq!(Passage(0.5).over(Some(&tree)).map(|tree| tree.nodes[0].world_colour[3]), Some(128));
    }
}
