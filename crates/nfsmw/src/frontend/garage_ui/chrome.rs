//! Bind the installed header, costs, unlock notice and heat meter.

use super::Page;
use crate::frontend::{heat_meter, ids, logic::Cx};
use crate::garage::Model;
use blackbox_feng::fe_hash_upper;

/// A retained parent has finished its leave fade; replay its own entrance scripts on return.
pub(super) fn restore(cx: &mut Cx) {
    let init = fe_hash_upper("INIT");
    let objects: Vec<_> = cx
        .rt
        .package(cx.package)
        .into_iter()
        .flat_map(|p| p.objects.iter().enumerate())
        .filter(|(_, object)| object.scripts.iter().any(|script| script.id == init))
        .map(|(index, _)| blackbox_feng::ObjectRef { package: cx.package, index })
        .collect();
    for object in objects {
        cx.rt.run_script(object, init);
    }
}

/// Use the game label for a locked choice and the shop message for other refusals.
pub(super) fn notice(model: &Model) -> Option<String> {
    let blurb = model.lock_blurb.filter(|_| model.selection_locked);
    let failed = model.message.as_ref().and_then(|message| message.as_ref().err());
    blurb
        .map(crate::i18n::game_or_error)
        .filter(|text| !text.is_empty())
        .or_else(|| model.shop_error.as_ref().or(failed).cloned())
}

pub(super) fn refresh(cx: &mut Cx, page: Page, model: &Model, blocked: Option<&str>) {
    cx.hide(0xd058_2feb, true);
    cx.hide(0xcffb_7033, true);
    let component = page.component_title(model);
    let title =
        component.or_else(|| page.heading_label(model).and_then(crate::i18n::game)).unwrap_or_else(|| page.title());
    let title = title_case(title, crate::i18n::current().locale.language());
    cx.text_group(ids::TITLE_GROUP, &title);
    cx.text_group(0x2426_57ce, &title);
    if let Some(group) = cx.object(0xebc3_e6b7) {
        const SHOW: u32 = 0x5079_c8f8;
        const EXIT: u32 = 0x0331_13ac;
        let script = cx.rt.script_of(group);
        let reason = blocked.map(str::to_owned).or_else(|| notice(model));
        if let Some(reason) = reason {
            cx.text_object(0xa629_8e25, &reason);
            cx.rt.set_hidden(group, false);
            if script != Some(SHOW) {
                cx.rt.run_script(group, SHOW);
            }
        } else if script == Some(SHOW) {
            // Keep the last text while the package fades its parent out.
            cx.rt.run_script(group, EXIT);
        }
    }
    // Runtime text placeholders and the original's hidden global-sound/event objects are never user content.
    for hash in [0x8c4c_1d77, 0x8c4c_1d35, 0x8c4c_1cf3, 0x5b9d_88b9] {
        cx.hide(hash, true);
    }
    match model.shop_heat {
        Some((current, preview)) => heat_meter::draw(cx, current, preview),
        None => cx.hide(heat_meter::GROUP, true),
    }
    cx.hide(0x8d15_59a4, !model.shop);
    cx.hide(0x1e61_6c7a, !model.shop);
    cx.hide(0x5aec_8d91, true);
    cx.hide(0xdc6e_e739, !super::backroom::offered(model));
}

/// The original writes its garage titles in small letters, in every language but German.
fn title_case(title: String, language: &str) -> String {
    match language {
        "de" => title,
        _ => title.to_ascii_lowercase(),
    }
}

/// The selected item's caption stays its plain name while its preview loads: the original shows no status text here.
pub(super) fn selection(cx: &mut Cx, label: &str, number: usize, count: usize) {
    for hash in [ids::ICON_TITLE, ids::ICON_TITLE_SHADOW] {
        cx.text_object(hash, label);
    }
    for hash in [0x5b80_5ee5, 0x40d2_3023] {
        cx.text_object(hash, &number.to_string());
    }
    for hash in [0x2e48_1779, 0x5e7b_2637] {
        cx.text_object(hash, &count.to_string());
    }
}

pub(super) fn text(cx: &mut Cx, name: &str, value: &str) {
    if let Some(object) = cx.named(name) {
        cx.rt.set_text(object, value);
    }
}

pub(super) fn focus(cx: &mut Cx, object: blackbox_feng::ObjectRef, selected: bool) {
    if native_focus(cx, object, selected) {
        return;
    }
    cx.rt.set_colour_rgba(
        object,
        match selected {
            true => [255, 174, 64, 255],
            false => [255; 4],
        },
    );
}

/// Some garage controls expose highlight scripts without generic gain/lose-focus responses.
pub(super) fn native_focus(cx: &mut Cx, object: blackbox_feng::ObjectRef, selected: bool) -> bool {
    let script = match selected {
        true => ids::SCRIPT_HIGHLIGHT,
        false => ids::SCRIPT_UNHIGHLIGHT,
    };
    let authored = cx
        .rt
        .package(object.package)
        .and_then(|package| package.objects.get(object.index))
        .is_some_and(|definition| definition.scripts.iter().any(|track| track.id == script));
    if authored {
        if cx.rt.script_of(object) != Some(script) {
            cx.rt.run_script(object, script);
        }
        return true;
    }
    false
}
