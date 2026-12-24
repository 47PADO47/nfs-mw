use blackbox_feng::fe_hash_upper;
use blackbox_feng::font::TextStyle;

use super::*;

/// A stock font of plain boxes: capitals 14 pixels high standing on line 16, every letter `advance` wide.
fn stock(name: &str, advance: i16) -> Font {
    let glyph = |ch: char| Glyph {
        unicode: ch as u16,
        width: 8,
        height: 14,
        u: 0,
        v: 0,
        advance_y: 0,
        offset_x: 0,
        offset_y: 2,
        kern_count: 0,
        kern_index: 0,
        advance_x: advance,
    };
    Font::from_glyphs(name, name, (18, 5), (' '..='~').map(glyph).collect())
}

fn made(name: &str, advance: i16) -> LookFont {
    make(&stock(name, advance)).expect("the bundled faces load")
}

#[test]
fn a_made_font_answers_to_the_stock_name_with_a_texture_of_its_own() {
    let font = made("FONT_BODY", 14).font;
    assert_eq!(font.hash, fe_hash_upper("FONT_BODY"));
    assert_eq!(font.texture_hash, fe_hash_upper("LOOK_FONT_BODY"));
    assert_eq!((font.ascent, font.descent), (18, 5));
}

#[test]
fn capitals_stand_where_the_stock_ones_stood() {
    let font = made("FONT_BODY", 14).font;
    let capital = font.glyph(u16::from(b'H')).unwrap();
    assert!((i16::from(capital.offset_y) - 2).abs() <= 1, "top {}", capital.offset_y);
    assert!((i16::from(capital.offset_y) + i16::from(capital.height) - 16).abs() <= 1);
}

#[test]
fn text_takes_no_more_room_than_before() {
    let text = "Complete this race in under 2:40 to win";
    let narrow = stock("FONT_BODY", 7);
    let width = |font: &Font| font.layout(text, TextStyle::default(), (512, 512)).width;
    let ours = made("FONT_BODY", 7).font;
    assert!(width(&ours) <= 1.08 * width(&narrow), "{} against {}", width(&ours), width(&narrow));
}

#[test]
fn digits_are_equally_wide_and_a_title_is_all_capitals() {
    let body = made("FONT_BODY", 14).font;
    let advances: Vec<i16> = ('0'..='9').map(|ch| body.glyph(ch as u16).unwrap().advance_x).collect();
    assert!(advances.iter().all(|advance| *advance == advances[0]), "{advances:?}");
    let title = made("FONT_TITLE", 14).font;
    let of = |ch: char| title.glyph(ch as u16).unwrap();
    assert_eq!((of('a').width, of('a').height), (of('A').width, of('A').height));
}

#[test]
fn every_letter_is_painted_inside_the_picture() {
    let made = made("FONT_BODY", 14);
    let (width, height) = made.size();
    for glyph in made.font.glyphs() {
        assert!(u32::from(glyph.u) + u32::from(glyph.width) < width);
        assert!(u32::from(glyph.v) + u32::from(glyph.height) < height);
    }
    assert!(made.picture().rgba.as_chunks::<4>().0.iter().filter(|pixel| pixel[3] == 255).count() > 1000);
}

#[test]
fn only_a_stock_font_has_a_stand_in() {
    let fonts = LookFonts::new([fe_hash_upper("FONT_BODY")]);
    assert!(fonts.get(&stock("FONT_OTHER", 14)).is_none());
    assert!(fonts.by_texture(fe_hash_upper("LOOK_FONT_BODY")).is_none(), "not made yet");
    assert!(fonts.get(&stock("FONT_BODY", 14)).is_some());
    assert!(fonts.by_texture(fe_hash_upper("LOOK_FONT_BODY")).is_some());
}
