//! How many new pictures a frame makes.
//!
//! The first frame of a screen decodes its textures and rasterises its strings, and hands them all to the renderer: for the
//! Custom HUD at 4K some 25 ms, a visible hitch as a cutscene hands over to the game. While the screen fades in, its pictures
//! come a few a frame instead; one that is not there yet is left out until it is.

use std::time::{Duration, Instant};

/// What is left for the new pictures of this frame. The default has no limit.
#[derive(Default)]
pub(super) struct Pace {
    until: Option<Instant>,
    made: bool,
}

impl Pace {
    pub fn new(budget: Option<Duration>) -> Self {
        Self { until: budget.map(|budget| Instant::now() + budget), made: false }
    }

    /// Whether a new picture may be made now. The first of a frame always may, so a slow one never holds up the rest.
    pub fn admits(&mut self) -> bool {
        let admitted = !self.made || self.until.is_none_or(|until| Instant::now() < until);
        self.made = true;
        admitted
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_paced_frame_makes_one_picture_at_least_and_an_ordinary_one_all() {
        let mut spent = Pace::new(Some(Duration::ZERO));
        assert_eq!([spent.admits(), spent.admits(), spent.admits()], [true, false, false]);
        let mut free = Pace::new(None);
        assert!((0..100).all(|_| free.admits()));
        let mut roomy = Pace::new(Some(Duration::from_secs(60)));
        assert!((0..100).all(|_| roomy.admits()));
    }
}
