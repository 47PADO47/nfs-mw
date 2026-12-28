//! The picture of a menu entry, beside its label. The menus that have pictures (the main menu, the option categories,
//! the pause menu, the safe house and the career and race menus, whose entries carry the game's own icon textures) show
//! them whatever the HUD theme is: the picture is part of the screen, not a palette's choice. A list in which some
//! entry has a picture gives every entry the room for one, and an entry with none draws the icon the look has for that
//! (`notify/icon/`) in its place, so the labels stay in one column and no row is left bare. A page the game has no
//! pictures for gives its entries the look's own icons by their texture keys.

use blackbox_ui::{Component, DEFAULT_Z, Image, Rect};

use super::Parts;
use super::list::row_colour;
use crate::ui::theme::custom::notify::icon::{icon, painted};
use crate::ui::theme::{MenuEntry, MenuList};

/// A picture's side and the gap after it, at scale 1.
pub(super) const SIZE: f32 = 22.0;
const GAP: f32 = 9.0;
/// The id of the icon an entry with no picture draws: the ringed dot.
const FALLBACK: &str = "entry";
/// Only Custom replaces the added entries' artwork. The stock Blacklist picture says 15 at every rank.
pub(crate) fn menu_texture(texture: u32) -> u32 {
    use crate::ui::theme::custom::notify::icon::key;
    match texture {
        0x2056_3D30 => key("online"),
        crate::ui::discord_icon::TEXTURE => key("presence"),
        crate::ui::mod_icon::TEXTURE => key("mods"),
        0x2C14_AC23 => key("blacklist"),
        _ => texture,
    }
}

/// Whether `list` shows pictures: any of its entries has one.
pub(super) fn shows(list: &MenuList) -> bool {
    list.entries.iter().any(|entry| entry.icon.is_some())
}

/// How far a list's labels move right to make room for a picture, at `scale`; nothing for a list without pictures.
pub(super) fn shift(list: &MenuList, scale: f32) -> f32 {
    match shows(list) {
        true => (SIZE + GAP) * scale,
        false => 0.0,
    }
}

impl Parts<'_, '_> {
    /// The picture of `entry` with its left edge at `(x, y)`: its texture, or the fallback pictogram when it has none.
    /// On the selected row it is in the text colour of the slab. It draws at `come` (0 to 1) of its alpha.
    pub(super) fn picture(&mut self, entry: &MenuEntry, selected: bool, (x, y): (f32, f32), come: f32) {
        let side = SIZE * self.frame().scale() * self.frame().drawn();
        let rect = Rect::new(x + side / 2.0, y, side, side);
        let (key, alpha) = row_colour(entry, selected);
        let tint = self.colour(key, alpha * come);
        let Some(icon_texture) = entry.icon else {
            self.add(icon(FALLBACK, rect_of(rect, 0.7), tint, DEFAULT_Z));
            return;
        };
        let texture = menu_texture(icon_texture.texture);
        if let Some(own) = painted(texture, rect_of(rect, 0.82), tint, DEFAULT_Z) {
            self.add(own);
            return;
        }
        let mut image = Image::raw(texture).with_uv(icon_texture.uv).with_tint(tint);
        image.layout(self.cx(), rect);
        self.add(image);
    }
}

/// The middle `share` of `rect`: a pictogram sits smaller than the textured pictures, which have a margin of their own.
fn rect_of(rect: Rect, share: f32) -> Rect {
    Rect::new(rect.x, rect.y, rect.w * share, rect.h * share)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::theme::custom::menu::tests::{built, list, text_at};
    use crate::ui::theme::custom::notify::icon::key;
    use crate::ui::theme::{ElementId, MenuIcon, MenuStyle};
    use blackbox_ui::{NodeKind, UiNode};

    fn with_picture(label: &str, texture: u32) -> MenuEntry {
        MenuEntry { icon: Some(MenuIcon { texture, uv: [0.0, 0.0, 1.0, 1.0] }), ..MenuEntry::plain(label, true) }
    }

    fn textured(nodes: &[UiNode], texture: u32) -> usize {
        let is = |node: &&UiNode| matches!(node.kind, NodeKind::Image { texture: t, .. } if t == texture);
        nodes.iter().filter(is).count()
    }

    fn pictured() -> MenuList {
        let mut pictured = list(MenuStyle::Main, 0);
        pictured.entries[0] = with_picture("Career", 4242);
        pictured.entries[2] = with_picture("Quick Race", 4343);
        pictured
    }

    #[test]
    fn a_list_with_pictures_draws_them_and_moves_every_label_over() {
        let plain = built(ElementId::MainMenu, list(MenuStyle::Main, 0));
        let nodes = built(ElementId::MainMenu, pictured());
        assert_eq!((textured(&nodes, 4242), textured(&nodes, 4343)), (1, 1), "each picture is drawn once");
        let x = |nodes: &[UiNode], label: &str| text_at(nodes, label).world.w_axis.x;
        assert!(x(&nodes, "CAREER") > x(&plain, "CAREER") + 1.0, "the label makes room for the picture");
        let column = (x(&nodes, "QUICK RACE") - x(&nodes, "CHALLENGE SERIES")).abs();
        assert!(column < 0.5, "an entry without a picture keeps the column: {column}");
    }

    #[test]
    fn an_entry_without_a_picture_in_a_pictured_list_draws_the_fallback_pictogram() {
        let nodes = built(ElementId::MainMenu, pictured());
        assert_eq!(textured(&nodes, key(FALLBACK)), 1, "the bare row has the dot, the other two their own");
        let bare = built(ElementId::MainMenu, list(MenuStyle::Main, 0));
        assert_eq!(textured(&bare, key(FALLBACK)), 0, "a list without pictures stays without");
    }

    #[test]
    fn an_entry_can_have_one_of_the_looks_own_icons() {
        let mut own = pictured();
        own.entries[1] = with_picture("Challenge Series", key("timer"));
        let nodes = built(ElementId::MainMenu, own);
        assert_eq!((textured(&nodes, key("timer")), textured(&nodes, key(FALLBACK))), (1, 0));
    }

    #[test]
    fn a_list_without_pictures_makes_no_room() {
        assert!(!shows(&list(MenuStyle::Main, 0)));
        assert_eq!(shift(&list(MenuStyle::Main, 0), 1.0), 0.0);
        assert!(shift(&pictured(), 1.0) > 0.0);
    }

    #[test]
    fn added_entries_have_their_own_custom_art() {
        let cases = [
            (0x2056_3D30, "online"),
            (crate::ui::discord_icon::TEXTURE, "presence"),
            (crate::ui::mod_icon::TEXTURE, "mods"),
            (0x2C14_AC23, "blacklist"),
        ];
        for (original, id) in cases {
            assert_ne!(key(id), key(FALLBACK));
            assert_eq!(menu_texture(original), key(id));
        }
    }

    #[test]
    fn disabled_online_and_the_blacklist_have_distinct_menu_art() {
        let mut menu = pictured();
        menu.entries[0] = with_picture("Online", 0x2056_3D30);
        menu.entries[0].enabled = false;
        menu.entries[1] = with_picture("Blacklist", 0x2C14_AC23);
        let nodes = built(ElementId::MainMenu, menu);
        assert_eq!(textured(&nodes, key("online")), 1);
        assert_ne!(key("blacklist"), key(FALLBACK));
        assert_eq!(textured(&nodes, key("blacklist")), 1);
        assert_eq!(textured(&nodes, 0x2056_3D30), 0);
        assert_eq!(textured(&nodes, 0x2C14_AC23), 0);
    }
}
