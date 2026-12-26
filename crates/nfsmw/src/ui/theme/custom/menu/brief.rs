//! The race of a showroom that offers a car and a race together (Quick Play's brief): the kind of race with its picture,
//! the track's name, and the length, the laps and the opponents, under the title, where a car select has its lists.
//! Another draw brings the race in again, a moment before its car.

use blackbox_ui::{Component, Image, Rect};

use super::shade::Kind;
use super::{Align, Parts};
use crate::ui::theme::custom::parts::edges;
use crate::ui::theme::custom::shape::{Shape, clear, ease_back, ease_out};
use crate::ui::theme::custom::text::Label;
use crate::ui::theme::custom::tokens::{fade, keys};
use crate::ui::theme::{CarRace, MenuIcon};

/// The picture of the kind of race and the gap after it.
const PICTURE: f32 = 48.0;
const GAP: f32 = 11.0;
/// Under the first row's top: the middles of the kind, of the track's name, and of the facts' names.
const KIND_DOWN: f32 = 9.0;
const TRACK_DOWN: f32 = 33.0;
const FACTS_DOWN: f32 = 68.0;
const KIND_SIZE: f32 = 13.0;
const TRACK_SIZE: f32 = 27.0;
/// How wide the block may get, and the shade behind it: how far past the block it runs out, and its foot.
const WIDTH: f32 = 330.0;
const SHADE_PAST: f32 = 120.0;
const SHADE_DOWN: f32 = 150.0;
/// How far the words travel as another race comes in, and how long that and the picture's landing take.
const TRAVEL: f32 = 30.0;
const COME_SECS: f32 = 0.18;
const LAND_SECS: f32 = 0.26;

impl Parts<'_, '_> {
    /// The dark beside and under the race, clear towards the car.
    pub(super) fn race_shade(&mut self) {
        let frame = self.frame();
        let (s, window) = (frame.scale(), frame.window());
        let ink = self.colour(keys::INK, 1.0);
        let (left, top) = (window.min_x(), window.min_y());
        let right = frame.plate_left() + (WIDTH + SHADE_PAST) * s;
        let foot = frame.list_top() + SHADE_DOWN * s;
        let (dark, none) = (fade(ink, 0.60), clear(ink));
        let block = edges(left, top, right, frame.list_top() + FACTS_DOWN * s);
        let under = edges(left, block.max_y(), right, foot);
        // Clear at the right and at the foot, and so at the lower right corner too.
        let [strength, ..] = self.shade(Kind::Showroom, [0.0; 4]);
        let shade = Shape::new().upright().across(block, dark, none).blend(under, [dark, none, none, none]);
        self.shape(shade.named(Kind::Showroom.name(), strength));
    }

    /// The race, from the first row's top down.
    pub(super) fn race(&mut self, race: &CarRace) {
        let frame = self.frame();
        let (s, sizing) = (frame.scale(), frame.sizing());
        let pace = self.pace();
        let age = self.told("race", (&race.kind, &race.track)).min(pace.open);
        let come = ease_out(age, COME_SECS);
        let line = |down: f32| frame.list_top() + sizing.units(down);
        let side = sizing.units(PICTURE);
        let left = frame.text_left();
        let middle = (line(KIND_DOWN) + line(TRACK_DOWN)) / 2.0;
        self.race_picture(race.icon, Rect::new(left + side / 2.0, middle, side, side), age);

        let x = left + side + GAP * s;
        let room = WIDTH * s - side - GAP * s;
        let slide = -TRAVEL * s * (1.0 - come);
        let kind = Label::heading(race.kind.to_uppercase(), KIND_SIZE).colour(keys::ACCENT).opacity(come);
        self.text(kind.fitted(room, sizing), (x + 0.4 * slide, line(KIND_DOWN)), Align::Left);
        let track = Label::display(race.track.to_uppercase(), TRACK_SIZE).opacity(come);
        self.text(track.fitted(room, sizing), (x + slide, line(TRACK_DOWN)), Align::Left);
        self.fact_row(&race.facts, (left, line(FACTS_DOWN)), ease_out(age - 0.05, COME_SECS));
    }

    /// The picture of the kind of race over `at`. It lands as the race comes in.
    fn race_picture(&mut self, icon: MenuIcon, at: Rect, age: f32) {
        let large = 1.0 + 0.35 * (1.0 - ease_back(age, LAND_SECS));
        let tint = self.colour(keys::TEXT, ease_out(age, 0.12));
        let mut image = Image::raw(icon.texture).with_uv(icon.uv).with_tint(tint);
        image.layout(self.cx(), Rect { w: at.w * large, h: at.h * large, ..at });
        self.add(image);
    }
}

#[cfg(test)]
mod tests {
    use blackbox_ui::NodeKind;

    use super::super::tests::{built, list, text_at, texts};
    use crate::ui::theme::{CarCard, CarFact, CarRace, ElementId, MenuEntry, MenuIcon, MenuList, MenuStyle, MenuValue};

    fn brief() -> MenuList {
        let fact = |name: &str, value: &str| CarFact { name: name.into(), value: value.into(), short: false };
        let race = CarRace {
            icon: MenuIcon { texture: 0x1234, uv: [0.0, 0.0, 1.0, 1.0] },
            kind: "Circuit".into(),
            track: "Ironwood estates".into(),
            facts: vec![fact("Length:", "4.2 KMs"), fact("Laps:", "3"), fact("Opponents:", "5")],
        };
        let card = CarCard { maker: "Porsche".into(), place: 7, count: 1, race: Some(race), ..CarCard::default() };
        let entry = MenuEntry { value: MenuValue::Car(Box::new(card)), ..MenuEntry::plain("Carrera GT", true) };
        MenuList { title: "Quick play".into(), entries: vec![entry], ..list(MenuStyle::Showroom, 0) }
    }

    #[test]
    fn a_brief_shows_the_race_under_the_title_and_the_car_along_the_foot() {
        let nodes = built(ElementId::CarLot, brief());
        let drawn = texts(&nodes);
        let said = ["QUICK PLAY", "CIRCUIT", "IRONWOOD ESTATES", "LENGTH", "4.2 KMs", "LAPS", "3", "OPPONENTS", "5"];
        for text in said.into_iter().chain(["PORSCHE", "CARRERA GT"]) {
            assert!(drawn.contains(&text), "{text:?} in {drawn:?}");
        }
        let pictures = nodes.iter().filter(|n| matches!(n.kind, NodeKind::Image { texture: 0x1234, .. }));
        assert_eq!(pictures.count(), 1);
        let y = |text: &str| text_at(&nodes, text).world.w_axis.y;
        assert!(y("QUICK PLAY") < y("CIRCUIT") && y("CIRCUIT") < y("IRONWOOD ESTATES"));
        assert!(y("LENGTH") < y("CARRERA GT"), "the race is over the car");
    }

    #[test]
    fn a_drawn_car_has_no_place_in_a_list() {
        let drawn = built(ElementId::CarLot, brief());
        assert!(!texts(&drawn).iter().any(|text| *text == "7" || text.contains('/')), "{:?}", texts(&drawn));
    }
}
