//! The Custom EA Trax list. Song titles keep the same size, with a quiet source column
//! in mixed lists. Selecting an overflowing title reveals the full text.

use blackbox_ui::Rect;

use super::layout::MenuFrame;
use super::{Align, Parts};
use crate::ui::theme::MenuList;
use crate::ui::theme::custom::shape::Shape;
use crate::ui::theme::custom::text::{Label, Role, Sizing, size};
use crate::ui::theme::custom::tokens::keys;

const SOURCE_SIZE: f32 = 12.0;
const MODE_WIDTH: f32 = 100.0;
const GAP: f32 = 12.0;
const HOLD: f32 = 1.1;
const SPEED: f32 = 42.0;

pub(super) fn mode_column(frame: MenuFrame, y: f32) -> Rect {
    let column = frame.value_column(y);
    let width = (MODE_WIDTH * frame.scale()).min(column.w);
    Rect::new(column.max_x() - width / 2.0, y, width, column.h)
}

impl Parts<'_, '_> {
    pub(super) fn jukebox(&mut self, list: &MenuList, plate_y: Option<f32>) {
        let playlist = MenuList { message: String::new(), ..list.clone() };
        self.list(&playlist, plate_y);
        self.subtitle(&list.message);
    }

    pub(super) fn song(&mut self, name: &str, source: Option<&str>, selected: bool, y: f32, travel: f32, come: f32) {
        let frame = self.frame();
        let sizing = frame.sizing();
        let gap = GAP * frame.scale();
        let mode = mode_column(frame, y);
        let lit = self.on_slab(y);
        let (ink, opacity) = match lit {
            true => (keys::ON_ACCENT, 1.0),
            false => (keys::TEXT, 0.86),
        };
        let mut end = mode.min_x();
        if let Some(source) = source {
            let column = frame.value_column(y);
            end = column.min_x();
            let colour = if lit { keys::ON_ACCENT } else { keys::TEXT_SECONDARY };
            let label = Label::label(source.to_uppercase(), SOURCE_SIZE)
                .fitted(mode.min_x() - end - gap, sizing)
                .colour(colour)
                .opacity(0.9 * come);
            self.text(label, (end, y), Align::Left);
        }
        let room = (end - gap - frame.text_left()).max(0.0);
        let text = name.to_uppercase();
        let width = Role::Label.width(&text, size::SETTING_ROW, sizing);
        let left = frame.text_left() + travel;
        let label = |value| Label::label(value, size::SETTING_ROW).colour(ink).opacity(opacity * come);
        if width <= room {
            return self.text(label(text), (left, y), Align::Left);
        }
        let age = match (selected, self.words.is_some()) {
            (true, true) => self.told("song", &text).min(self.pace().moved),
            (true, false) => {
                self.full_song(&text);
                0.0
            }
            _ => 0.0,
        };
        let (visible, offset) = window(&text, width, room, age, sizing);
        self.text(label(visible), (left + offset, y), Align::Left);
    }

    /// With reduced motion the full caption stays beside the playlist.
    fn full_song(&mut self, text: &str) {
        let frame = self.frame();
        let sizing = frame.sizing();
        let left = frame.row_right(true) + 24.0 * frame.scale();
        let pad = GAP * frame.scale();
        let width = frame.safe().max_x() - left;
        let room = width - 2.0 * pad;
        if room < sizing.units(size::SETTING_ROW) {
            return;
        }
        let pitch = sizing.units(size::SETTING_ROW + 3.0);
        let lines = wrap(text, room, sizing);
        let height = lines.len() as f32 * pitch + 2.0 * pad;
        let top = frame.list_top();
        let panel = Rect::new(left + width / 2.0, top + height / 2.0, width, height);
        let ink = self.colour(keys::INK, 0.84);
        self.shape(Shape::new().upright().slab(panel, ink));
        for (i, line) in lines.into_iter().enumerate() {
            let y = top + pad + pitch * (i as f32 + 0.5);
            self.text(Label::label(line, size::SETTING_ROW), (left + pad, y), Align::Left);
        }
    }
}

/// Search UTF-8 boundaries, keeping the width measurement in the same font as the row.
fn prefix(text: &str, room: f32, sizing: Sizing) -> usize {
    let mut lo = 0;
    let mut hi = text.len();
    while lo < hi {
        let mid = text.ceil_char_boundary(lo + (hi - lo).div_ceil(2));
        if Role::Label.width(&text[..mid], size::SETTING_ROW, sizing) <= room {
            lo = mid;
            continue;
        }
        hi = text.floor_char_boundary(mid - 1);
    }
    lo
}

/// Rest on the beginning and end. Between them only whole glyphs enter the title column.
/// The fractional offset keeps the motion smooth as a glyph leaves the left side.
fn window(text: &str, width: f32, room: f32, age: f32, sizing: Sizing) -> (String, f32) {
    let speed = sizing.units(SPEED);
    let duration = (width - room) / speed;
    let elapsed = age.rem_euclid(duration + 2.0 * HOLD) - HOLD;
    if elapsed <= 0.0 {
        let dots = "…";
        let available = room - Role::Label.width(dots, size::SETTING_ROW, sizing);
        let end = prefix(text, available, sizing);
        return (format!("{}{dots}", text[..end].trim_end()), 0.0);
    }
    let distance = elapsed.min(duration) * speed;
    let start = prefix(text, distance, sizing);
    let start = text.ceil_char_boundary((start + 1).min(text.len()));
    let tail = &text[start..];
    let offset = (width - distance - Role::Label.width(tail, size::SETTING_ROW, sizing)).max(0.0);
    if elapsed >= duration {
        return (tail.to_owned(), offset);
    }
    let end = prefix(tail, room - offset, sizing);
    (tail[..end].to_owned(), offset)
}

fn wrap(mut text: &str, room: f32, sizing: Sizing) -> Vec<&str> {
    let mut lines = Vec::new();
    while !text.is_empty() {
        let fit = prefix(text, room, sizing);
        if fit == 0 || fit == text.len() {
            lines.push(text);
            break;
        }
        let end = text[..fit].rfind(' ').filter(|&i| i > 0).unwrap_or(fit);
        lines.push(&text[..end]);
        text = text[end..].trim_start();
    }
    lines
}

#[cfg(test)]
mod tests {
    use super::super::tests::{built, list, text_at, texts};
    use super::*;
    use crate::ui::theme::{ElementId, MenuEntry, MenuStyle, MenuValue};

    fn song(name: &str, source: Option<&str>) -> MenuEntry {
        MenuEntry {
            value: MenuValue::Song { text: "All".into(), source: source.map(str::to_owned) },
            ..MenuEntry::plain(name, true)
        }
    }

    #[test]
    fn song_labels_share_one_size_and_sources_have_their_own_column() {
        let long = "A VERY LONG TEST TITLE ".repeat(6);
        let playlist = MenuList {
            entries: vec![song("Short", Some("My Music")), song(&long, Some("Most Wanted"))],
            ..list(MenuStyle::Sub, 0)
        };
        let nodes = built(ElementId::Jukebox, playlist);
        let short = text_at(&nodes, "SHORT");
        let truncated = nodes.iter().find(|n| n.text.as_deref().is_some_and(|s| s.ends_with('…'))).unwrap();
        assert_eq!(short.world.x_axis.x, truncated.world.x_axis.x);
        assert_eq!(short.world.w_axis.x, truncated.world.w_axis.x);
        let source = text_at(&nodes, "MY MUSIC");
        assert!(source.world.x_axis.x < short.world.x_axis.x);
        assert_eq!(source.world.w_axis.x, text_at(&nodes, "MOST WANTED").world.w_axis.x);
        assert!(source.world.w_axis.x > short.world.w_axis.x);
        assert!(source.world.w_axis.x < text_at(&nodes, "ALL").world.w_axis.x);
    }

    #[test]
    fn filtered_rows_reclaim_space_and_reduced_motion_reveals_the_whole_selection() {
        let long = ["A LONG TEST CAPTION WITH AN UNMISTAKABLE FINAL WORD"; 3].join(" ");
        let page = |source| MenuList { entries: vec![song(&long, source)], ..list(MenuStyle::Sub, 0) };
        let mixed = built(ElementId::Jukebox, page(Some("Carbon")));
        let single = built(ElementId::Jukebox, page(None));
        let cut = |nodes: &[blackbox_ui::UiNode]| texts(nodes).into_iter().find(|s| s.ends_with('…')).unwrap().len();
        assert!(cut(&single) > cut(&mixed));
        assert!(!texts(&single).contains(&"CARBON"));
        let frame = MenuFrame::new(super::super::tests::ASPECT, 1.0);
        let lines: Vec<_> = single
            .iter()
            .filter(|n| n.world.w_axis.x > frame.row_right(true) && n.world.w_axis.y < frame.footer_y() - 15.0)
            .filter_map(|n| n.text.as_deref())
            .collect();
        assert_eq!(lines.join(" "), long);
    }

    #[test]
    fn scrolling_holds_the_start_then_reveals_the_end_within_the_column() {
        let text = "TÉST - MIXED WIDTHS AND A LONG CAPTION / END";
        for scale in [0.8, 1.0, 1.5] {
            let sizing = Sizing::new(1.0, scale);
            let measure = |s: &str| Role::Label.width(s, size::SETTING_ROW, sizing);
            let width = measure(text);
            let room = width * 0.48;
            let duration = (width - room) / sizing.units(SPEED);
            let sample = |age| window(text, width, room, age, sizing);
            assert!(sample(0.0).0.ends_with('…'));
            assert_eq!(sample(0.0), sample(HOLD));
            assert!(sample(HOLD + duration + 0.5).0.ends_with("END"));
            for step in 0..=100 {
                let (visible, offset) = sample(HOLD + duration * step as f32 / 100.0);
                assert!(!visible.is_empty());
                assert!(measure(&visible) + offset <= room + 0.25, "{visible} at {step}");
            }
        }
    }
}
