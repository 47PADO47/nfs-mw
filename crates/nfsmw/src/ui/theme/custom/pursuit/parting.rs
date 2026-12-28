//! The way out of the pursuit panel **[ours]**. The chase is gone from the HUD's state from one frame to the next, so there
//! is nothing left to draw the panel and its meter with: what was drawn last fades out in their place.

use blackbox_ui::{DrawList, UiNode};

/// The nodes drawn last while a chase ran, and when that was, elapsed seconds.
#[derive(Clone, Debug, Default)]
pub struct Parting {
    nodes: Vec<UiNode>,
    at: f32,
}

impl Parting {
    /// What to show of the panel at `now`: `drawn` while there is any, else what is left of the last one for `secs`.
    pub fn follow(&mut self, drawn: DrawList, now: f32, secs: f32) -> DrawList {
        if !drawn.is_empty() {
            self.nodes = drawn.iter().cloned().collect();
            self.at = now;
            return drawn;
        }
        let mut left = DrawList::new();
        let share = 1.0 - (now - self.at) / secs;
        // A clock that went back is another drive.
        if !(share > 0.0 && share <= 1.0) {
            self.nodes.clear();
            return left;
        }
        for node in &self.nodes {
            let mut node = node.clone();
            node.world_colour[3] = (f32::from(node.world_colour[3]) * share).round() as u8;
            left.push(node);
        }
        left
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn panel() -> DrawList {
        let mut list = DrawList::new();
        list.push(UiNode { world_colour: [255, 255, 255, 200], ..UiNode::default() });
        list
    }

    #[test]
    fn the_last_panel_fades_out_once_the_chase_is_gone() {
        let mut parting = Parting::default();
        assert!(parting.follow(DrawList::new(), 9.0, 0.2).is_empty(), "nothing before the first chase");
        assert_eq!(parting.follow(panel(), 10.0, 0.2).iter().next().map(|n| n.world_colour[3]), Some(200));
        let half = parting.follow(DrawList::new(), 10.1, 0.2);
        assert_eq!(half.iter().next().map(|n| n.world_colour[3]), Some(100));
        assert!(parting.follow(DrawList::new(), 10.3, 0.2).is_empty());
        assert!(parting.follow(DrawList::new(), 10.1, 0.2).is_empty(), "it does not come back");
    }

    #[test]
    fn another_drive_does_not_see_the_last_ones_panel() {
        let mut parting = Parting::default();
        parting.follow(panel(), 50.0, 0.2);
        assert!(parting.follow(DrawList::new(), 1.0, 0.2).is_empty());
    }
}
