//! The Custom look's own icons: solid pictograms painted in code (`art.rs`), which take the token colour of their plate or
//! row. Every notice carries one beside its text, so that no state is told by colour alone
//! (`docs/specs/custom-hud/visual-identity.md` section 1, rule 4), and so do the menu rows the game has no picture for.
//! The ids are the catalogue's (`hud/notify/catalog.rs`) and the menus' own; an id with no icon draws a ringed dot.

mod menu;
mod paint;
mod shapes;

use blackbox_ui::Rect;

use crate::ui::assets::Image;
use crate::ui::theme::custom::art;
use crate::ui::theme::custom::shape::Shape;
use shapes::ICONS;

/// The texture key of the first icon; the others follow in the order of [`ICONS`].
const FIRST: u32 = 0xE0C2_0000;

/// Where `id` is in the table.
fn place(id: &str) -> Option<usize> {
    ICONS.iter().position(|(known, _)| *known == id)
}

/// Whether `id` has an icon of its own (not the fallback dot).
#[cfg(test)]
pub fn known(id: &str) -> bool {
    place(id).is_some()
}

/// The picture of the icon with the texture key `key`, `None` for another key.
pub fn image(key: u32) -> Option<Image> {
    let (_, pieces) = ICONS.get(key.checked_sub(FIRST)? as usize)?;
    Some(art::paint(paint::SIDE, paint::SIDE, |u, v| paint::coverage(pieces, (u, v))))
}

/// The texture key of the icon `id`, for a menu entry's picture ([`painted`] draws it).
pub fn key(id: &str) -> u32 {
    FIRST + place(id).unwrap_or(0) as u32
}

/// The icon `id` in `colour` (straight RGBA) inside `rect` (canvas units), at depth `z`.
pub fn icon(id: &str, rect: Rect, colour: [u8; 4], z: f32) -> Shape {
    draw(key(id), rect, colour, z)
}

/// The same by its texture key, `None` for a key that is not an icon's.
pub fn painted(key: u32, rect: Rect, colour: [u8; 4], z: f32) -> Option<Shape> {
    let ours = (FIRST..FIRST + ICONS.len() as u32).contains(&key);
    ours.then(|| draw(key, rect, colour, z))
}

fn draw(key: u32, rect: Rect, colour: [u8; 4], z: f32) -> Shape {
    let side = rect.w.min(rect.h) * (1.0 + 2.0 * paint::MARGIN);
    Shape::new().upright().at_depth(z).texture(key, Rect::new(rect.x, rect.y, side, side), colour)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn alpha(id: &str, (x, y): (f32, f32)) -> u8 {
        let image = image(key(id)).expect("its picture");
        let pixel = |v: f32| ((v / (1.0 + 2.0 * paint::MARGIN) + 1.0) / 2.0 * image.width as f32) as u32;
        image.rgba[((pixel(y) * image.width + pixel(x)) * 4 + 3) as usize]
    }

    #[test]
    fn the_padlock_is_solid_with_a_keyhole_and_an_open_shackle() {
        assert_eq!(alpha("locked", (-0.5, 0.3)), 255, "its body");
        assert_eq!(alpha("locked", (0.44, -0.12)), 255, "where the shackle meets the body");
        assert_eq!(alpha("locked", (0.0, 0.3)), 0, "the keyhole");
        assert_eq!(alpha("locked", (0.0, -0.36)), 0, "inside the shackle");
    }

    #[test]
    fn every_icon_is_a_shape_of_its_own_that_stays_inside_its_picture() {
        for (at, (id, _)) in ICONS.iter().enumerate() {
            assert_eq!(place(id), Some(at), "{id} is in the table twice");
            let image = image(FIRST + at as u32).expect("a picture");
            let side = image.width as usize;
            let alpha = |x: usize, y: usize| image.rgba[(y * side + x) * 4 + 3];
            let solid = image.rgba.as_chunks::<4>().0.iter().filter(|pixel| pixel[3] == 255).count();
            assert!(solid > side * side / 12, "{id} is too thin to read: {solid}");
            let last = side - 1;
            let cut_off = (0..side).any(|i| [alpha(i, 0), alpha(i, last), alpha(0, i), alpha(last, i)] != [0; 4]);
            assert!(!cut_off, "{id} runs off its picture");
        }
        assert!(image(FIRST + ICONS.len() as u32).is_none());
    }
}
