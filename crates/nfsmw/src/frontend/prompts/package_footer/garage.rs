//! The garage's own button bars (`docs/specs/garage-game-ui.md`). Only the keyboard's copies are drawn: the pad copies of
//! these packages put several buttons in one group, so with a pad the screens keep the host's hint row.

use blackbox_feng::{ObjectRef, PackageId, Runtime, UiTree};

use super::{Button, Footer, legacy};
use crate::frontend::prompts::HintLabel;
use crate::input::{Action, Bindings, InputDevice};
use crate::ui::prompts::for_action;

const fn key(keys: u32, action: Action) -> Button {
    Button { keys, pad: 0, action }
}

const SHOWCASE: Button = key(0x18A4_384F, Action::MenuButton3);
const VIEW_CART: Button = key(0xD646_3100, Action::MenuStart);
const ACCEPT: Button = key(0x73DC_B662, Action::MenuAccept);
const BACK: Button = key(0xC0A3_2823, Action::MenuBack);

const MAIN: [Button; 2] = [BACK, SHOWCASE];
const CATEGORIES: [Button; 3] = [key(0x4170_D94F, Action::MenuBack), SHOWCASE, MAX_PERFORMANCE];
const MAX_PERFORMANCE: Button = key(0x8805_E665, Action::MenuButton2);
const PARTS: [Button; 4] = [BACK, ACCEPT, VIEW_CART, SHOWCASE];
const PERFORMANCE: [Button; 3] = [BACK, ACCEPT, VIEW_CART];
const NUMBERS: [Button; 5] = [BACK, ACCEPT, VIEW_CART, SHOWCASE, key(0xAFC8_2772, Action::MenuButton2)];
const GAUGES: [Button; 3] = [key(0x4170_D8CB, Action::MenuBack), ACCEPT, key(0x01BC_F3E9, Action::MenuStart)];
const GAUGE_COLORS: [Button; 3] =
    [key(0x4170_D8EC, Action::MenuBack), key(0xAFC8_26AC, Action::MenuAccept), key(0x01BC_F42B, Action::MenuStart)];
/// The cart's Remove, which reads Add on a row that is switched off. The package's own caption is Add.
const CART_ROW: u32 = 0x9EE0_B6C3;
const CART: [Button; 4] = [BACK, ACCEPT, key(CART_ROW, Action::MenuButton2), key(0x3F90_8C31, Action::MenuButton1)];

/// The groups with the pad's buttons. Other pad objects of these packages belong to the screens themselves.
const PAD_GROUPS: [u32; 5] = [0x84BC_F2B5, 0x17B1_F254, 0x9DE0_9BE9, 0x5AEC_8D91, 0x7A83_55D9];

/// The packages and their buttons.
const SCREENS: [(&str, &[Button]); 14] = [
    ("CustomizeMain.fng", &MAIN),
    ("CustomizeCategory.fng", &CATEGORIES),
    ("CustomizeGenericTop.fng", &PARTS),
    ("CustomizeParts.fng", &PARTS),
    ("Spoilers.fng", &PARTS),
    ("Rims.fng", &PARTS),
    ("Paint.fng", &PARTS),
    ("Decals.fng", &PARTS),
    ("CustomizePerformance.fng", &PERFORMANCE),
    ("Numbers.fng", &NUMBERS),
    ("CustomHUD.fng", &GAUGES),
    ("CustomHUDColor.fng", &GAUGE_COLORS),
    ("ShoppingCart.fng", &CART),
    ("ShoppingCart_QR.fng", &CART),
];

fn of(name: &str) -> Option<&'static [Button]> {
    SCREENS.iter().find(|(file, _)| name.eq_ignore_ascii_case(file)).map(|(_, buttons)| *buttons)
}

pub(super) fn buttons(name: &str, footer: Footer) -> Option<&'static [Button]> {
    match footer {
        // The shop's main screen adds the way to the back room, which the host's row names.
        Footer::GarageMain { shop: true } => None,
        Footer::GarageMain { .. }
        | Footer::GarageCategories { .. }
        | Footer::GarageParts
        | Footer::GarageSelect
        | Footer::GarageLoading
        | Footer::GarageNumbers
        | Footer::GarageCart { .. } => of(name),
        _ => None,
    }
}

/// Whether a garage page draws its own bar. The keys in it are pictures, so a player who moved one of them gets the
/// host's row, which names the key in use.
pub(super) fn owns(name: &str, footer: Footer, bindings: &Bindings) -> bool {
    let original = Bindings::default();
    let kept = |action| {
        for_action(bindings, action, InputDevice::Keyboard) == for_action(&original, action, InputDevice::Keyboard)
    };
    buttons(name, footer).is_some_and(|buttons| buttons.iter().all(|button| kept(button.action)))
}

/// Shows the keyboard's buttons of a garage package as it loads.
pub(super) fn reveal(rt: &mut Runtime, package: PackageId, name: &str) {
    for button in of(name).unwrap_or_default() {
        if let Some(object) = rt.find(package, button.keys) {
            rt.set_hidden(ObjectRef { package, index: object.index }, false);
        }
    }
}

/// Takes out the pad's buttons, and those the page does not offer.
pub(super) fn hide(tree: &mut UiTree, footer: Footer) {
    legacy::hide_roots(tree, &PAD_GROUPS);
    if !matches!(footer, Footer::GarageCategories { max_performance: true }) {
        legacy::hide_roots(tree, &[MAX_PERFORMANCE.keys]);
    }
    match footer {
        Footer::GarageCart { active: true } => caption(tree, CART_ROW, &HintLabel::Remove.text()),
        Footer::GarageCart { active: false } => caption(tree, CART_ROW, &HintLabel::Add.text()),
        _ => {}
    }
}

/// Names a button. A text of one letter is the button's key, not its caption.
fn caption(tree: &mut UiTree, button: u32, text: &str) {
    for i in super::descendants(tree, button) {
        if let Some(shown) = tree.nodes[i].text.as_mut().filter(|shown| shown.chars().count() > 1) {
            text.clone_into(shown);
        }
    }
}
