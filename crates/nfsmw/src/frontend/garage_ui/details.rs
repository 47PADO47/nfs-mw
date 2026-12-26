//! Bind the original choice status, performance descriptions, brands and stat strips.

use blackbox_feng::fe_hash_upper;
use blackbox_feng::ids::PAD_ACCEPT;
use nfsmw_data::car::physics::performance::PackageDetails;

use super::choices::marks::{self, Mark};
use crate::audio::menu::{CueNote, request_cue};
use crate::frontend::logic::Cx;
use crate::garage::{Model, Selection, menu_rows::Row};
use crate::ui::Text;

/// Installed or in the cart, and locked or new. A refused Accept blinks the corresponding badge.
const FITTED_MARK: u32 = 0xd058_2feb;
const LOCK_MARK: u32 = 0xcffb_7033;
const LOCK_SCRIPT: u32 = 0x5079_c8f8;
const MARK_SCRIPT: u32 = 0x0280_164f;
/// The front end's "wrong" sound.
const WRONG: i32 = 7;

/// Where a choice stands: a locked, carted or installed one refuses Accept.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct Standing {
    pub installed: bool,
    pub in_cart: bool,
    pub locked: bool,
}

/// Blinks the mark that says why Accept does nothing, with the "wrong" sound. False for a choice that can be taken.
pub(super) fn refuse(cx: &mut Cx, standing: Standing) -> bool {
    let mark = match standing {
        Standing { locked: true, .. } => LOCK_MARK,
        Standing { installed: true, .. } | Standing { in_cart: true, .. } => FITTED_MARK,
        _ => return false,
    };
    cx.script(mark, MARK_SCRIPT);
    let note = CueNote {
        screen: cx.name.to_string(),
        message: PAD_ACCEPT,
        source: "refused",
        candidate: Some(WRONG),
        gate: None,
    };
    request_cue(WRONG, note);
    true
}

/// `option` is the underlying row index, before brand/group filtering.
pub(super) fn standing(model: &Model, row: Row, option: usize, baseline: &Selection, cart: &Selection) -> Standing {
    let mut comparison = model.clone();
    comparison.draft = baseline.clone();
    let same_finish = |other: &Selection| match row {
        Row::Part(nfsmw_data::car::customization::Category::Paint) => {
            model.draft.parts.finishes.body == other.parts.finishes.body && model.draft.color == other.color
        }
        Row::Part(nfsmw_data::car::customization::Category::Vinyl) => {
            model.draft.parts.finishes.vinyl == other.parts.finishes.vinyl
        }
        _ => true,
    };
    let installed = same_finish(baseline)
        && match row {
            Row::Number(_) => {
                [2, 3].into_iter().all(|zone| model.draft.parts.decals[zone][6..8] == baseline.parts.decals[zone][6..8])
            }
            _ => row.options(&comparison).1 == option,
        };
    comparison.draft = cart.clone();
    let in_cart = !installed
        && same_finish(cart)
        && match row {
            Row::Number(_) => {
                [2, 3].into_iter().all(|zone| model.draft.parts.decals[zone][6..8] == cart.parts.decals[zone][6..8])
            }
            _ => row.options(&comparison).1 == option,
        };
    let locked = model.selection_locked
        && (!matches!(row, Row::Number(_)) || model.draft.parts.decals[3][6..8].iter().all(Option::is_some));
    Standing { installed, in_cart, locked }
}

/// `option` is the underlying row index, before brand/group filtering.
pub(super) fn refresh(cx: &mut Cx, model: &Model, row: Row, option: usize, baseline: &Selection, cart: &Selection) {
    let Standing { installed, in_cart, locked } = standing(model, row, option, baseline, cart);
    let new = !locked && marks::part(model, row, option) == Some(Mark::New);
    status(cx, installed, in_cart, locked, new);

    if model.selected().is_none() {
        return;
    }
    let details = package(model, Some(row), Some(option));
    if let Some(details) = &details {
        performance(cx, details);
    }
    if matches!(row, Row::Performance(_)) && crate::garage::menu_slots::label(model, row).is_some() {
        no_package_texts(cx);
    }
    if let Some((labels, _)) = details.is_none().then(|| row.options(model)) {
        cx.text_object(0x5e7b_09c9, labels.get(option).map_or("", String::as_str));
    }
    comparison_bars(cx, model, baseline);
}

/// What the original says of the package `option` of a performance `row`. A slot of the vehicle's own components is named
/// by its components: the original's package texts are the 2005 cars'.
pub(super) fn package(model: &Model, row: Option<Row>, option: Option<usize>) -> Option<PackageDetails> {
    let (row, car) = (row?, model.selected()?);
    let details = match row {
        Row::Performance(category) if crate::garage::menu_slots::label(model, row).is_none() => {
            car.performance_details.packages[category as usize].get(option?)?
        }
        Row::Junkman(category) => &car.performance_details.junkman[category as usize],
        _ => return None,
    };
    Some(reward_details(model, row, *details))
}

/// The lines of the package's description, as the language has them.
pub(super) fn lines(model: &Model, row: Option<Row>, option: Option<usize>) -> Vec<String> {
    let Some(details) = package(model, row, option) else { return Vec::new() };
    details.descriptions.into_iter().filter(|text| *text != 0).filter_map(|text| Text::Game(text).resolve()).collect()
}

/// The car's bars with the shown parts, and as it is (`[top speed, handling, acceleration]`).
pub(super) fn ratings(model: &Model, baseline: &Selection) -> Option<([f32; 3], [f32; 3])> {
    let ratings = model.selected()?.performance_ratings?;
    let as_it_is = match baseline.car == model.draft.car {
        true => baseline.performance,
        false => model.draft.performance,
    };
    Some((ratings.rating(model.draft.performance), ratings.rating(as_it_is)))
}

/// The status markers of the focused choice: installed or in the cart on one marker, locked or new on the other
/// (`docs/specs/garage-part-order.md`, "Unlock progress"). A new choice can also be installed.
fn status(cx: &mut Cx, installed: bool, cart: bool, locked: bool, new: bool) {
    fitted(cx, installed, cart);
    if let Some(object) = cx.object(LOCK_MARK) {
        cx.rt.set_hidden(object, !locked && !new);
        reveal_marker(cx, object, (locked || new).then_some(if locked { LOCK_SCRIPT } else { MARK_SCRIPT }));
        if locked {
            cx.rt.set_texture(object, 0xf057_4bb2);
        } else if new {
            cx.rt.set_texture(object, 0xcffb_7033);
        }
    }
}

/// The installed or cart marker of the focused entry.
pub(super) fn fitted(cx: &mut Cx, installed: bool, cart: bool) {
    let Some(object) = cx.object(FITTED_MARK) else { return };
    cx.rt.set_hidden(object, !installed && !cart);
    reveal_marker(cx, object, (installed || cart).then_some(MARK_SCRIPT));
    if installed {
        cx.rt.set_texture(object, 0x696a_e039);
    }
    if cart {
        cx.rt.set_texture(object, 0x1a77_7e25);
    }
}

/// The marker of the focused category: a lock or NEW, or nothing.
pub(super) fn category_mark(cx: &mut Cx, mark: Option<Mark>, picked: usize) {
    let Some(object) = cx.object(LOCK_MARK) else { return };
    cx.rt.set_hidden(object, mark.is_none());
    let key = format!("garage:category-mark:{:?}:{}", object.package, object.index);
    let texture = match mark {
        Some(Mark::Locked) => 0xf057_4bb2,
        Some(Mark::New) => 0xcffb_7033,
        None => {
            cx.memory.remove(&key);
            return;
        }
    };
    cx.rt.set_texture(object, texture);
    let script = if mark == Some(Mark::New)
        && cx
            .rt
            .package(object.package)
            .is_some_and(|p| p.objects[object.index].scripts.iter().any(|s| s.id == MARK_SCRIPT))
    {
        MARK_SCRIPT
    } else {
        LOCK_SCRIPT
    };
    if cx.memory.insert(key, picked) != Some(picked) || cx.rt.script_of(object) != Some(script) {
        cx.rt.run_script(object, script);
    }
}

fn reveal_marker(cx: &mut Cx, object: blackbox_feng::ObjectRef, script: Option<u32>) {
    let key = format!("garage:marker:{:?}:{}", object.package, object.index);
    let Some(script) = script else {
        cx.memory.remove(&key);
        return;
    };
    // A resumed package replays INIT. Leave the refusal blink alone on subsequent frames.
    if cx.memory.insert(key, script as usize) != Some(script as usize)
        || !matches!(cx.rt.script_of(object), Some(LOCK_SCRIPT | MARK_SCRIPT))
    {
        cx.rt.run_script(object, script);
    }
}

/// Exact RGB comparison for vinyl/gauge palettes, which are not body-paint row indexes.
pub(super) fn color_status(
    cx: &mut Cx,
    row: Row,
    candidate: [u8; 3],
    candidate_hash: Option<u32>,
    model: &Model,
    baseline: &Selection,
    cart: &Selection,
) {
    let installed = color_matches(row, candidate, candidate_hash, baseline);
    let in_cart = !installed && color_matches(row, candidate, candidate_hash, cart);
    status(cx, installed, in_cart, model.selection_locked, false);
}

/// Whether `selection` has the colour `rgb` (the palette's entry `hash`) in `row`.
pub(super) fn color_matches(row: Row, rgb: [u8; 3], hash: Option<u32>, selection: &Selection) -> bool {
    let selected_hash = match row {
        Row::Color(index @ 2..=4) => selection.parts.vinyl_color_parts[index - 2],
        Row::Color(index @ 5..=7) => selection.gauges.color_parts[index - 5],
        _ => None,
    };
    selected_hash == hash && selection_color(row, selection) == Some(rgb)
}

fn selection_color(row: Row, selection: &Selection) -> Option<[u8; 3]> {
    match row {
        Row::Color(0) => selection.color,
        Row::Color(1) => selection.parts.rim_color,
        Row::Color(index @ 2..=4) => selection.parts.vinyl_colors[index - 2],
        Row::Color(5) => selection.gauges.backing,
        Row::Color(6) => selection.gauges.needle,
        Row::Color(7) => selection.gauges.digits,
        _ => None,
    }
}

fn reward_details(model: &Model, row: Row, mut details: PackageDetails) -> PackageDetails {
    use nfsmw_data::car::physics::PerformanceCategory;
    if !model.castrol_unlocked || row != Row::Performance(PerformanceCategory::Engine) {
        return details;
    }
    if !model.selected().is_some_and(|car| car.physics_name.eq_ignore_ascii_case("FORDGT")) {
        return details;
    }
    if details.descriptions[2] != fe_hash_upper("PD_ENGINE_4_3") {
        return details;
    }
    details.brands[2] = 0x0b95_d4df;
    details.descriptions[2] = fe_hash_upper("PD_ENGINE_4_3_CASTROL");
    details
}

/// The package's description lines and brand pictures are the original's: a vehicle's own component has none.
fn no_package_texts(cx: &mut Cx) {
    for line in 0..3 {
        cx.hide(fe_hash_upper(&format!("DETAIL_TEXT_LINE{}", line + 1)), true);
        cx.hide(fe_hash_upper(&format!("PERFORMANCE_DETAILS_ICON{}", line + 1)), true);
        if let Some(object) = cx.named(&format!("BRAND_ICON_{}", line + 1)) {
            cx.rt.set_hidden(object, true);
        }
    }
}

fn performance(cx: &mut Cx, details: &PackageDetails) {
    let name = Text::Game(details.name).resolve().unwrap_or_default();
    for hash in [0x5e7b_09c9, crate::frontend::ids::ICON_TITLE, crate::frontend::ids::ICON_TITLE_SHADOW] {
        cx.text_object(hash, &name);
    }
    for line in 0..3 {
        let text =
            (details.descriptions[line] != 0).then(|| Text::Game(details.descriptions[line]).resolve()).flatten();
        let hash = fe_hash_upper(&format!("DETAIL_TEXT_LINE{}", line + 1));
        cx.hide(hash, text.is_none());
        cx.text_object(hash, text.as_deref().unwrap_or_default());
        cx.hide(fe_hash_upper(&format!("PERFORMANCE_DETAILS_ICON{}", line + 1)), text.is_none());
        if let Some(object) = cx.named(&format!("BRAND_ICON_{}", line + 1)) {
            let texture = details.brands[line];
            let exists = texture != 0 && cx.assets.texture(texture).is_some();
            cx.rt.set_hidden(object, !exists);
            if exists {
                cx.rt.set_texture(object, texture);
            }
        }
    }
}

/// My Cars compares its selected record with itself.
pub(super) fn bars(cx: &mut Cx, model: &Model) {
    comparison_bars(cx, model, &model.draft);
}

pub(super) fn comparison_bars(cx: &mut Cx, model: &Model, baseline: &Selection) {
    let (selected, installed) = ratings(model, baseline).unzip();
    crate::frontend::stat_bars::apply(cx.rt, cx.package, selected, installed);
}

#[cfg(test)]
mod tests {
    use super::*;
    use nfsmw_data::car::physics::PerformanceCategory;

    #[test]
    fn palette_status_keeps_distinct_custom_rgb_values() {
        let mut installed = Selection::default();
        installed.parts.vinyl_colors[0] = Some([12, 34, 56]);
        let mut cart = installed.clone();
        cart.parts.vinyl_colors[0] = Some([65, 43, 21]);
        assert_ne!(selection_color(Row::Color(2), &installed), selection_color(Row::Color(2), &cart));
        assert_eq!(selection_color(Row::Color(2), &installed), Some([12, 34, 56]));
        assert_eq!(selection_color(Row::Color(2), &cart), Some([65, 43, 21]));
        installed.parts.vinyl_color_parts[0] = Some(42);
        assert!(color_matches(Row::Color(2), [12, 34, 56], Some(42), &installed));
        assert!(!color_matches(Row::Color(2), [12, 34, 56], Some(43), &installed));
        assert!(!color_matches(Row::Color(2), [12, 34, 56], None, &installed));
    }

    #[test]
    fn castrol_display_requires_the_entitlement_and_ford_gt_engine_package() {
        let package = PackageDetails { descriptions: [0, 0, fe_hash_upper("PD_ENGINE_4_3")], ..Default::default() };
        let mut model = Model {
            cars: vec![crate::garage::Car {
                folder: "FORDGT".into(),
                physics_name: "fordgt".into(),
                ..Default::default()
            }],
            draft: Selection { car: "FORDGT".into(), ..Default::default() },
            ..Default::default()
        };
        let row = Row::Performance(PerformanceCategory::Engine);
        assert_eq!(reward_details(&model, row, package).descriptions, package.descriptions);
        model.castrol_unlocked = true;
        assert_eq!(reward_details(&model, row, package).brands[2], 0x0b95_d4df);
        assert_eq!(reward_details(&model, row, package).descriptions[2], fe_hash_upper("PD_ENGINE_4_3_CASTROL"));
        assert_eq!(reward_details(&model, Row::Performance(PerformanceCategory::Brakes), package).brands[2], 0);
        model.cars[0].physics_name = "rx7".into();
        assert_eq!(reward_details(&model, row, package).brands[2], 0);
    }
}
