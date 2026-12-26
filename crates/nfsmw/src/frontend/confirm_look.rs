//! What a dialog wears: the header and picture of its kind, and the size its text asks for
//! (`docs/specs/confirmation-dialogs.md` section 8).

use crate::frontend::logic::Cx;
use crate::ui::Text;

/// The header and picture of a dialog (`feDialogScreen`, the dialog's title kind): the alert's "attention" over a
/// triangle with a mark, the notice's "info", the confirmation's "selection" over a question mark.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Look {
    Attention,
    Info,
    Selection,
}

impl Look {
    /// The header label and the picture texture of the look.
    pub(in crate::frontend) fn parts(self) -> (u32, u32) {
        match self {
            Look::Attention => (0x6fd9_1524, 0x6948_e2b3),
            Look::Info => (0xdbe4_19d4, 0x1a7a_fe27),
            Look::Selection => (0x6024_9a74, 0x3994_9433),
        }
    }
}

/// The picture objects of `Dialog.fng` (the header's icon and the big faint one behind the panel).
const ICON_OBJECTS: [u32; 2] = [0x0d4f_4069, 0xfac8_8427];

/// Puts the look's picture on the dialog.
pub(super) fn wear(cx: &mut Cx, look: Look) {
    for name in ICON_OBJECTS {
        if let Some(object) = cx.object(name) {
            cx.rt.set_texture(object, look.parts().1);
        }
    }
}

/// The messages that give the package its small, middle and large size.
const SMALL: u32 = 0x79b0_c1c7;
const MIDDLE: u32 = 0xa13a_dcaf;
const LARGE: u32 = 0x792b_c959;
/// The line height of the dialog's stock font (`FONT_MW_BODY`), and the products of it and the text's length from which the
/// middle and the large size are used.
const LINE_HEIGHT: usize = 23;
const MIDDLE_FROM: usize = 2200;
const LARGE_FROM: usize = 4400;

/// The size message for a text of `characters`.
fn size(characters: usize) -> u32 {
    match characters * LINE_HEIGHT {
        LARGE_FROM.. => LARGE,
        MIDDLE_FROM.. => MIDDLE,
        _ => SMALL,
    }
}

/// Gives the dialog the size its message needs.
pub(super) fn fit(cx: &mut Cx, message: &Text) {
    let characters = message.resolve().map_or(0, |text| text.chars().count());
    cx.rt.post_to_package(cx.package, size(characters));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_size_follows_the_length_of_the_text() {
        assert_eq!([0, 95, 96, 191, 192, 300].map(size), [SMALL, SMALL, MIDDLE, MIDDLE, LARGE, LARGE]);
    }
}
