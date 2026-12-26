//! How long a press takes from one page to the next: until the next page is on top, and until it listens. The installed
//! tests print it as a table for the Original look, for Custom as its packages would have it, and for Custom
//! (`screens/quick.rs`).

use super::*;
use crate::settings::UiStyle;
use std::time::Instant;

/// A player's press: 100 ms, at 60 frames a second.
const HELD: usize = 6;
/// The slowest frame a page may take to come up and to listen, for a press of a frame or two.
pub(in crate::frontend) const SOON: usize = 4;

/// The way a table's rows are measured.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(in crate::frontend) enum Way {
    Original,
    /// Custom, waiting for its unseen packages.
    Waiting,
    Custom,
}

impl Way {
    pub(in crate::frontend) const ALL: [Self; 3] = [Self::Original, Self::Waiting, Self::Custom];

    pub(in crate::frontend) fn style(self) -> UiStyle {
        match self {
            Self::Original => UiStyle::Original,
            Self::Waiting | Self::Custom => UiStyle::Custom,
        }
    }

    /// The direction that goes to the next entry.
    pub(in crate::frontend) fn next(self) -> u32 {
        match self {
            Self::Original => pad::RIGHT,
            Self::Waiting | Self::Custom => pad::DOWN,
        }
    }
}

/// What came of a press: the page before and after it, the frames until that page was up and until it listened, and the
/// longest frame of the menu's own work in between.
#[derive(Debug)]
pub(in crate::frontend) struct Times {
    pub from: String,
    pub to: String,
    pub up: usize,
    pub listens: usize,
    pub longest_ms: f32,
}

/// Presses `button` for `held` frames and follows the menu with `frame`, which runs one frame with a pad and returns the
/// page on top with whether it listens.
pub(in crate::frontend) fn follow(button: u32, held: usize, mut frame: impl FnMut(u32) -> (String, bool)) -> Times {
    let (from, _) = frame(0);
    let (mut up, mut longest_ms) = (None, 0.0_f32);
    for count in 1..=240 {
        let start = Instant::now();
        let (to, listens) = frame(if count <= held { button } else { 0 });
        longest_ms = longest_ms.max(start.elapsed().as_secs_f32() * 1000.0);
        if up.is_none() && to != from {
            up = Some(count);
        }
        if let Some(up) = up
            && listens
        {
            return Times { from, to, up, listens: count, longest_ms };
        }
    }
    panic!("{from}: pressing {button:#x} led nowhere");
}

pub(in crate::frontend) fn print(way: Way, times: &[Times]) {
    for t in times {
        let ms = |frames: usize| frames * 1000 / 60;
        println!("{way:?} | {} > {} | {} ms | {} ms | {:.1} ms", t.from, t.to, ms(t.up), ms(t.listens), t.longest_ms);
    }
}

/// The presses that go through a menu's pages: how many entries on, then the button.
pub(in crate::frontend) type Path<'a> = &'a [(usize, u32)];

fn walk(way: Way, name: &str, args: Args, path: Path, held: usize) -> Option<Vec<Times>> {
    let mut h = Harness::open(name, args)?;
    h.settings.ui_style = way.style();
    h.screens.wait_for_packages(way == Way::Waiting);
    let mut env = Env { settings: &mut h.settings, changed: &mut h.changed, caps: test_caps::native(), mods: None };
    h.screens.open(name, args, true, &mut env);
    h.wait(1.5);
    let mut times = Vec::new();
    for &(moves, button) in path {
        for _ in 0..moves {
            h.press(way.next());
        }
        h.wait(0.5);
        times.push(follow(button, held, |mask| {
            h.run(mask, 1);
            (h.screens.top().unwrap_or_default().to_owned(), h.screens.listens())
        }));
        h.wait(1.0);
    }
    Some(times)
}

const OPTIONS: Path =
    &[(0, pad::ACCEPT), (0, pad::BACK), (1, pad::ACCEPT), (0, pad::BACK), (4, pad::ACCEPT), (0, pad::BACK)];

#[test]
fn the_option_pages_come_up_and_listen_at_once_under_custom() {
    for (menu, pause) in [(screen::MAIN_MENU_SUB, false), (screen::PAUSE_MENU, true)] {
        let args = Args { options: true, pause, ..Args::default() };
        for way in Way::ALL {
            let Some(times) = walk(way, menu, args, OPTIONS, HELD) else { return };
            print(way, &times);
            if way == Way::Custom {
                assert!(times.iter().all(|t| t.up <= SOON && t.listens <= SOON), "{times:?}");
            }
        }
    }
}

#[test]
fn a_press_held_on_goes_one_page_on_and_no_further() {
    let args = Args { options: true, ..Args::default() };
    let Some(mut h) = Harness::open(screen::MAIN_MENU_SUB, args) else { return };
    h.settings.ui_style = UiStyle::Custom;
    h.wait(1.5);
    h.run(pad::ACCEPT, 120);
    assert_eq!(h.screens.top(), Some(screen::OPTIONS));
    assert!(h.changed == Partial::default(), "the page's first row must not take the press: {:?}", h.changed);
    h.run(pad::ACCEPT | pad::BACK, 60);
    assert_eq!(h.screens.top(), Some(screen::MAIN_MENU_SUB), "Back works while Accept is still down");
}

#[test]
fn two_quick_presses_are_two_presses() {
    let args = Args { options: true, ..Args::default() };
    let Some(mut h) = Harness::open(screen::MAIN_MENU_SUB, args) else { return };
    h.settings.ui_style = UiStyle::Custom;
    h.wait(1.5);
    h.run(pad::ACCEPT, 2);
    h.run(0, 1);
    h.run(pad::BACK, 2);
    h.run(0, 6);
    assert_eq!(h.screens.top(), Some(screen::MAIN_MENU_SUB));
}
