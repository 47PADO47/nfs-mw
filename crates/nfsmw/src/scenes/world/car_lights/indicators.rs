//! A car's indicators: the lenses it states (`INDICATORS.TOML`, or the built-in table), and for a traffic car that states
//! none the ones its lamp art shows. A car with neither has no indicator there: none is better than one in a wrong place.

use glam::Vec3;
use nfsmw_data::car::CarModel;
use nfsmw_data::car::indicators::{Colour, End, Place};

use super::{Kind, Lamp};

mod lens;
mod search;
pub use lens::Lens;
#[cfg(test)]
pub use lens::Point;

/// One indicator lamp, in the car model's frame.
#[derive(Debug, Clone, PartialEq)]
pub struct Indicator {
    pub left: bool,
    pub end: End,
    pub colour: Colour,
    pub lens: Lens,
    /// The damage bits of the lamp it belongs to.
    pub flags: u32,
}

/// The indicators of `model`, whose lamps are `lamps`. Only the art of a traffic model is searched (`search`).
pub(super) fn find(model: &CarModel, lamps: &[Lamp], search: bool) -> Vec<Indicator> {
    let mut art = lens::Art::default();
    let places = match &model.indicators {
        Some(places) => places.clone(),
        None if search => search::places(model, lamps, &mut art),
        None => return Vec::new(),
    };
    let lit = |place: &Place| {
        let lens = lens::cut(model, &mut art, place);
        if lens.is_none() {
            log::debug!("{}: no {:?} lens at {:?}", model.name, place.paint, place.at);
        }
        let flags = host(lamps, place).map_or(0, |lamp| lamp.flags);
        Some(Indicator { left: place.left, end: place.end, colour: place.colour, lens: lens?, flags })
    };
    places.iter().filter_map(lit).collect()
}

/// The lamp whose damage puts out the indicator at `place`: the nearest one at its corner of the car.
fn host<'a>(lamps: &'a [Lamp], place: &Place) -> Option<&'a Lamp> {
    let kind = match place.end {
        End::Rear => Kind::Tail,
        End::Front | End::Side => Kind::Head,
    };
    let at = Vec3::from_array(place.at);
    lamps
        .iter()
        .filter(|lamp| lamp.kind == kind && (lamp.at.y > 0.0) == place.left)
        .min_by(|a, b| a.at.distance(at).total_cmp(&b.at.distance(at)))
}

#[cfg(test)]
mod tests {
    use nfsmw_data::car::indicators::{Paint, Shape};

    use super::*;

    #[test]
    fn an_indicator_goes_out_with_the_lamp_at_its_corner() {
        let lamp = |x: f32, y: f32, kind, flags| Lamp { at: Vec3::new(x, y, 0.6), direction: Vec3::X, kind, flags };
        let lamps = [
            lamp(2.0, 0.7, Kind::Head, 1),
            lamp(2.0, -0.7, Kind::Head, 2),
            lamp(-2.0, 0.7, Kind::Tail, 8),
            lamp(-2.0, -0.7, Kind::Tail, 16),
        ];
        let flags = |left: bool, end| {
            let at = [if end == End::Rear { -2.1 } else { 2.1 }, if left { 0.8 } else { -0.8 }, 0.5];
            let (colour, paint, shape) = (Colour::Amber, Paint::Any, Shape::Box);
            let place = Place { left, end, at, size: [0.1; 3], colour, paint, shape };
            host(&lamps, &place).unwrap().flags
        };
        assert_eq!([flags(true, End::Front), flags(false, End::Side)], [1, 2]);
        assert_eq!([flags(true, End::Rear), flags(false, End::Rear)], [8, 16]);
    }

    #[test]
    #[ignore = "requires installed car models"]
    fn installed_cars_have_a_lens_at_every_place_they_state() {
        let dir = game_install::GameDir::open(std::env::var_os("NFSMW_GAME_DIR").expect("install")).unwrap();
        let (mut stating, mut dark) = (0, Vec::new());
        for name in nfsmw_data::car::list(&dir) {
            let options = nfsmw_data::car::LoadOptions { lod: 'A', all_parts: false, preset: None };
            let Ok(model) = nfsmw_data::car::load_driving(&dir, &name, &options) else { continue };
            let Some(places) = &model.indicators else { continue };
            stating += 1;
            let mut art = lens::Art::default();
            for place in places {
                if lens::cut(&model, &mut art, place).is_none() {
                    dark.push(format!("{name} {:?} {:?}", place.end, place.at));
                }
            }
        }
        eprintln!("{stating} cars state their indicators");
        assert!(stating > 0 && dark.is_empty(), "{dark:#?}");
    }
}
