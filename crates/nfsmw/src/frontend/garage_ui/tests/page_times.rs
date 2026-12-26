//! From page to page in the garage (`frontend/tests/page_times.rs`).

use super::{Harness, Page, model};
use crate::frontend::tests::page_times::{Path, SOON, Times, Way, follow, print};
use crate::garage::menu_rows::Row;
use blackbox_feng::runtime::pad;
use nfsmw_data::car::customization::Category as Part;

/// Parts with two of its pages, Performance and Visual with one each, and Showcase, each with the way back.
const TOUR: Path = &[
    (0, pad::ACCEPT),
    (0, pad::ACCEPT),
    (0, pad::BACK),
    (1, pad::ACCEPT),
    (0, pad::BACK),
    (0, pad::BACK),
    (1, pad::ACCEPT),
    (0, pad::ACCEPT),
    (0, pad::BACK),
    (0, pad::BACK),
    (1, pad::ACCEPT),
    (0, pad::ACCEPT),
    (0, pad::BACK),
    (0, pad::BACK),
    (0, pad::BUTTON0),
];

fn walk(way: Way) -> Vec<Times> {
    let mut h = Harness::open_as(Page::Main, model(), way.style(), way == Way::Waiting);
    let mut times = Vec::new();
    for &(moves, button) in TOUR {
        for _ in 0..moves {
            h.press(way.next());
        }
        times.push(follow(button, 6, |mask| {
            h.run(mask, 1);
            (h.top().to_owned(), h.screens.listens())
        }));
        h.run(0, 60);
    }
    times
}

#[test]
#[ignore = "requires installed original garage packages"]
fn installed_garage_pages_come_up_and_listen_at_once_under_custom() {
    for way in Way::ALL {
        let times = walk(way);
        print(way, &times);
        if way == Way::Custom {
            // Showcase keeps its package, whose own entrance the player sees.
            let mut listed = times.iter().filter(|t| t.to != Page::Showcase.package());
            assert!(listed.all(|t| t.up <= SOON && t.listens <= SOON), "{times:?}");
        }
    }
}

#[test]
#[ignore = "requires installed original garage packages"]
fn installed_garage_keeps_an_accept_until_the_car_wears_the_choice() {
    let body = |h: &Harness| h.ui.0.lock().unwrap().cart.parts.parts[Part::Body as usize];
    let mut h = Harness::open(Page::Choices { row: Row::Part(Part::Body), backroom: false }, model());
    h.press(pad::RIGHT);
    h.model.preview_loading = true;
    h.ui.sync(&h.model);
    h.press(pad::ACCEPT);
    assert_eq!(body(&h), None, "the car is not ready");
    h.model.preview_loading = false;
    h.ui.sync(&h.model);
    h.run(0, 1);
    assert_eq!(body(&h), Some(100));
}

#[test]
#[ignore = "requires installed original garage packages"]
fn installed_garage_goes_to_another_page_while_the_car_is_made_up() {
    let mut h = Harness::open(Page::Main, model());
    h.model.preview_loading = true;
    h.ui.sync(&h.model);
    h.press(pad::ACCEPT);
    assert_eq!(h.top(), "CustomizeCategory.fng");
}
