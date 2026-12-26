//! A category's replacement hints must leave its native item caption readable.
use super::{Harness, Page, Section, model};
use crate::input::{Bindings, InputDevice};
use blackbox_feng::{NodeKind, font::TextStyle, runtime::pad};

#[test]
#[ignore = "requires installed category packages and fonts"]
fn batch12_category_footer_glyphs_do_not_overlap_the_selected_item_caption() {
    let mut h = Harness::open(Page::Categories { section: Section::Performance, backroom: false }, model());
    for _ in 0..4 {
        for device in [InputDevice::Xbox] {
            let raw = h.screens.trees().pop().unwrap();
            let pages = h.screens.presented(&Bindings::default(), device);
            let tree = &pages.last().unwrap().tree;
            let Some((left, y0, y1)) = crate::frontend::prompt_layout::caption_left(tree, h.screens.assets()) else {
                panic!("caption must be visible")
            };
            let mut checked = 0;
            for n in &tree.nodes[raw.nodes.len()..] {
                if !n.visible {
                    continue;
                }
                let NodeKind::Text { font, justification, leading, max_width } = n.kind else { continue };
                let assets = h.screens.assets();
                let font = assets.font(font).unwrap();
                let layout = font.layout_scaled(
                    n.text.as_deref().unwrap(),
                    TextStyle { justification, leading, max_width },
                    assets.texture_size(assets.resolve(font.texture_hash)).unwrap(),
                    assets.font_scale(font.hash),
                );
                for q in layout.quads {
                    let a = n.world.transform_point3(glam::Vec3::new(q.x0, q.y0, 0.0));
                    let b = n.world.transform_point3(glam::Vec3::new(q.x1, q.y1, 0.0));
                    if b.y >= y0 && a.y <= y1 {
                        assert!(b.x <= left, "hint {:?} overlaps caption at {left}", n.text);
                    }
                }
                checked += 1;
            }
            assert!(checked > 0, "replacement footer must remain visible");
        }
        h.press(pad::RIGHT);
    }
}

#[test]
#[ignore = "requires installed garage packages and fonts"]
fn installed_garage_switches_device_and_rebinds_while_the_page_stays_open() {
    use super::{Part, Row};
    use crate::input::Action;
    use bevy_input::keyboard::KeyCode;
    use nfsmw_data::car::physics::PerformanceCategory;
    let defaults = Bindings::default();
    let mut moved = defaults.clone();
    for action in [
        Action::MenuAccept,
        Action::MenuBack,
        Action::MenuButton1,
        Action::MenuButton2,
        Action::MenuButton3,
        Action::MenuStart,
    ] {
        moved.rebind_key(action, KeyCode::KeyZ);
    }
    let mut pages = vec![Page::Main, Page::Manager, Page::AddCar, Page::Numbers, Page::Tuning, Page::Showcase];
    for backroom in [false, true] {
        for section in [Section::Parts, Section::Performance, Section::Visual] {
            pages.push(Page::Categories { section, backroom });
        }
        pages.extend([
            Page::Choices { row: Row::Part(Part::Body), backroom },
            Page::Choices { row: Row::Performance(PerformanceCategory::Engine), backroom },
            Page::Choices { row: Row::Decal(0, 0), backroom },
            Page::Choices { row: Row::Gauge, backroom },
            Page::GaugeColors { backroom },
            Page::RimBrands { backroom },
            Page::Rims { brand: 0, radius: 0, backroom },
            Page::Spoilers { group: 0, backroom },
            Page::VinylGroups { backroom },
            Page::Vinyls { group: 0, backroom },
            Page::DecalZones { backroom },
            Page::DecalSlots { zone: 0, backroom },
            Page::Paint { color: 0, backroom },
            Page::Cart { backroom, quick: false },
        ]);
    }
    let mut stale = Vec::new();
    for page in pages {
        let mut model = model();
        model.shop = page.backroom();
        model.backroom = page.backroom();
        let h = Harness::open(page, model);
        let sample = |bindings: &Bindings, device| {
            let frame = h.screens.presented(bindings, device).pop().expect("visible page");
            let tree = &frame.tree;
            tree.draw_order
                .iter()
                .filter_map(|&i| match tree.nodes[i].kind {
                    NodeKind::Image { texture: t, .. }
                        if crate::frontend::prompts::package_footer::KEY_ART.contains(&t) || t == 0x68A2_9A8D =>
                    {
                        Some(t)
                    }
                    _ => None,
                })
                .collect::<Vec<_>>()
        };
        let original = sample(&defaults, InputDevice::Keyboard);
        for (bindings, device) in [(&defaults, InputDevice::Xbox), (&moved, InputDevice::Keyboard)] {
            let keys = sample(bindings, device);
            if !keys.is_empty() {
                stale.push((page, device, keys));
            }
        }
        assert_eq!(original, sample(&defaults, InputDevice::Keyboard), "{page:?}");
    }
    assert!(stale.is_empty(), "old keyboard art still drawn on {stale:?}");
}
