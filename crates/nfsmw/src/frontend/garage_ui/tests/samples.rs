//! Gauge and status assertions on the actual presented tree, including ancestor fades.

use super::{Harness, Page, Row, model};
use blackbox_feng::{NodeKind, runtime::pad};

fn shown(h: &Harness) -> std::sync::Arc<blackbox_feng::UiTree> {
    h.screens
        .presented(&crate::input::Bindings::default(), crate::input::InputDevice::Keyboard)
        .last()
        .unwrap()
        .tree
        .clone()
}

#[test]
#[ignore = "requires installed original garage packages"]
fn installed_garage_gauge_samples_are_visible_after_native_entrance_and_resume() {
    for backroom in [false, true] {
        for color in [false, true] {
            let mut model = model();
            model.shop = backroom;
            model.backroom = backroom;
            model.shop_marker_counts[13] = 1;
            model.gauge_has_turbo = true;
            model.gauge_max_rpm = 8250.0;
            model.draft.gauges.skin = 1;
            model.cars[0].parts.as_mut().unwrap().gauge_skins = vec![1];
            let page = match color {
                true => Page::GaugeColors { backroom },
                false => Page::Choices { row: Row::Gauge, backroom },
            };
            let mut h = Harness::open(page, model);
            for resume in [false, true] {
                if resume {
                    h.press(pad::BUTTON0);
                    assert_eq!(h.top(), "Showcase.fng");
                    h.press(pad::BACK);
                    assert_eq!(h.top().to_ascii_lowercase(), page.package().to_ascii_lowercase());
                }
                let tree = shown(&h);
                for hash in [0xc072_1eb9, 0x05d1_9f25, 0xd312_f0cb, 0xc62a_d685, 0x8fe2_a217] {
                    let node = tree.nodes.iter().find(|node| node.name_hash == hash).unwrap();
                    assert!(
                        node.visible && node.world_colour[3] > 0,
                        "{} gauge {hash:08x} after resume={resume}",
                        h.top()
                    );
                    let NodeKind::Image { texture, .. } = node.kind else { panic!("gauge sample is an image") };
                    assert!(h.screens.assets().texture(texture).is_some());
                }
            }
        }
    }
}

#[test]
#[ignore = "requires installed original garage packages"]
fn installed_garage_stock_vinyl_entry_and_unset_numbers_only_show_installed() {
    let h = Harness::open(Page::VinylGroups { backroom: false }, model());
    let tree = shown(&h);
    let fitted = tree.nodes.iter().find(|node| node.name_hash == 0xd058_2feb).unwrap();
    assert!(fitted.visible && matches!(fitted.kind, NodeKind::Image { texture: 0x696a_e039, .. }));
    assert!(!tree.nodes.iter().find(|node| node.name_hash == 0xcffb_7033).unwrap().visible);
    let h = Harness::open(Page::Numbers, model());
    let tree = shown(&h);
    let installed = tree.nodes.iter().find(|node| node.name_hash == 0xd058_2feb).unwrap();
    assert!(installed.visible);
    assert!(matches!(installed.kind, NodeKind::Image { texture: 0x696a_e039, .. }));
    assert!(!tree.nodes.iter().find(|node| node.name_hash == 0xcffb_7033).unwrap().visible);
    for hash in [0x2a08_ba92, 0x1a88_dc05] {
        assert_eq!(tree.nodes.iter().find(|node| node.name_hash == hash).unwrap().text.as_deref(), Some("-"));
    }
}

#[test]
#[ignore = "requires installed garage marker scripts"]
fn batch12_garage_status_markers_are_drawable_for_installed_cart_and_locked_items() {
    for row in [Row::Part(super::Part::Body), Row::Gauge] {
        let mut initial = model();
        initial.cars[0].parts.as_mut().unwrap().gauge_skins.push(1);
        let mut h = Harness::open(Page::Choices { row, backroom: false }, initial);
        for (hash, texture) in [(0xd058_2feb, 0x696a_e039), (0xcffb_7033, 0xf057_4bb2)] {
            if hash == 0xcffb_7033 {
                h.model.selection_locked = true;
                h.ui.sync(&h.model);
                h.run(0, 60);
            }
            let tree = shown(&h);
            let node = tree.nodes.iter().find(|n| n.name_hash == hash).unwrap();
            assert!(node.visible && node.world_colour[3] > 0, "marker {hash:08x} must draw after native reveal");
            assert!(node.world.x_axis.length() > 0.01 && node.world.y_axis.length() > 0.01);
            assert!(matches!(node.kind, NodeKind::Image { texture: actual, .. } if actual == texture));
        }
        h.model.selection_locked = false;
        h.ui.sync(&h.model);
        h.press(pad::RIGHT);
        let tree = shown(&h);
        assert!(!tree.nodes.iter().find(|n| n.name_hash == 0xd058_2feb).unwrap().visible);
        h.ui.add_to_cart();
        h.run(0, 60);
        let tree = shown(&h);
        let node = tree.nodes.iter().find(|n| n.name_hash == 0xd058_2feb).unwrap();
        assert!(node.visible && node.world_colour[3] > 0);
        assert!(matches!(node.kind, NodeKind::Image { texture: 0x1a77_7e25, .. }));
    }
}

#[test]
#[ignore = "requires installed garage notice scripts and language"]
fn installed_garage_reveals_the_unlock_notice_and_fades_it_after_leaving_the_choice() {
    let page = Page::Choices { row: Row::Part(super::Part::Body), backroom: false };
    let mut h = Harness::open(page, model());
    let label = nfsmw_data::car::shop::unlock_label(11, 3, true).unwrap();
    let expected = crate::i18n::game(label).unwrap();
    h.press(pad::RIGHT);
    h.model.selection_locked = true;
    h.model.lock_blurb = Some(label);
    h.model.shop_error = Some("locked".to_owned());
    h.ui.sync(&h.model);
    h.run(0, 60);
    let tree = shown(&h);
    let text = tree.nodes.iter().find(|node| node.name_hash == 0xa629_8e25).unwrap();
    assert_eq!(text.text.as_deref(), Some(expected.as_str()));
    assert!(tree.draw_order.contains(&text.index) && text.world_colour[3] > 0);
    h.model.selection_locked = false;
    h.model.shop_error = None;
    h.ui.sync(&h.model);
    h.press(pad::LEFT);
    h.run(0, 60);
    let tree = shown(&h);
    let text = tree.nodes.iter().find(|node| node.name_hash == 0xa629_8e25).unwrap();
    assert!(!tree.draw_order.contains(&text.index) || text.world_colour[3] == 0);
}

#[test]
#[ignore = "requires installed garage marker scripts"]
fn installed_garage_restores_new_when_backing_out_of_the_part_list() {
    use nfsmw_career::economy::unlocks::{Filter, View, enter_bin};
    let mut model = model();
    let mut settings = nfsmw_career::settings::CareerSettings::new_career();
    enter_bin(&mut settings, [(11, 1)]);
    model.unlocks = Some(View::new(&settings, Filter::Career { backroom: false }, false));
    let mut h = Harness::open(Page::Main, model);
    let new = |h: &Harness| {
        let tree = shown(h);
        tree.nodes.iter().any(|node| {
            node.name_hash == 0xcffb_7033
                && tree.draw_order.contains(&node.index)
                && node.world_colour[3] > 0
                && matches!(node.kind, NodeKind::Image { texture: 0xcffb_7033, .. })
        })
    };
    assert!(new(&h));
    h.press(pad::ACCEPT);
    assert!(new(&h));
    h.press(pad::ACCEPT);
    assert!(!new(&h));
    h.press(pad::BACK);
    assert!(new(&h));
    h.press(pad::BACK);
    assert!(new(&h));
}
