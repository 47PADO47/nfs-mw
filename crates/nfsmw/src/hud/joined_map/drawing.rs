//! What the pictures of the joined world show at each place: the land and the sea, Rockport's own picture in its place, and
//! the roads of the rest as light lines with a dark edge, the way Rockport's are drawn.

use std::ops::Range;

use blackbox_minimap::Calibration;
use nfsmw_data::world::carbon::RoadPicture;

use super::home::Home;
use super::land::Land;
use super::layout;
use super::look::{Colour, Look, mix};
use super::raster::{Cover, MAIN_M};
use crate::hud::map_roads::MapRoad;
use crate::hud::{MapRoads, RoadClass};

/// The dark edge of a road: how far the road is spread for it, metres, and the parts of that from which the edge begins to
/// show and is all black.
const EDGE_M: f32 = 12.0;
const EDGE: [f32; 2] = [0.02, 0.14];
/// How much sharper than its pixels Carbon's drawing is shown.
const SHARPER: f32 = 1.1;
/// Carbon's drawing has the roads west of this line; those of the way there are drawn from the network.
const CITY_EAST: f32 = -3690.0;

pub struct Drawing<'a> {
    land: Land,
    roads: &'a MapRoads,
    /// Carbon's own drawing of its roads, when its file can be read.
    city: Option<&'a RoadPicture>,
    /// The roads drawn from the network, by id.
    own: Vec<u32>,
}

impl<'a> Drawing<'a> {
    /// The drawing of the box `bounds` with everything `rockport`'s picture does not show, in that picture's look and grain.
    pub fn new(
        roads: &'a MapRoads,
        city: Option<&'a RoadPicture>,
        rockport: &Calibration,
        bounds: [[f32; 2]; 2],
        (look, grain): (Look, f32),
    ) -> Self {
        let is_own = |road: &MapRoad| {
            let missing = |p: &[f32; 2]| !layout::rockport_shows(rockport, *p);
            let new = road.points.iter().any(missing);
            match city {
                Some(_) => new && road.class != RoadClass::Path && road.points.iter().any(|p| p[0] > CITY_EAST),
                None => new,
            }
        };
        let numbered = (0u32..).zip(roads.roads());
        let own = numbered.filter(|(_, road)| is_own(road)).map(|(id, _)| id).collect();
        Self { land: Land::new(bounds, roads.places(), look, grain), roads, city, own }
    }

    pub fn look(&self) -> &Look {
        &self.land.look
    }

    /// The picture of the world square `area`, `pixels` a side, in opaque RGBA rows, with Rockport's own as `home`.
    pub fn paint(&self, area: Calibration, pixels: u32, home: Option<&Home>) -> Vec<u8> {
        self.paint_rows(area, pixels, 0..pixels, home)
    }

    /// Some rows of it, from the top.
    pub fn paint_rows(&self, area: Calibration, pixels: u32, rows: Range<u32>, home: Option<&Home>) -> Vec<u8> {
        let metres = area.width / pixels as f32;
        let margin = (EDGE_M * 2.0 / metres).ceil() as u32 + 1;
        let cover = self.cover(Cover::new(area, pixels, rows.clone(), margin));
        let has_roads = cover.shown.iter().any(|shown| *shown > 0.0);
        let edges = if has_roads { cover.spread(EDGE_M) } else { Vec::new() };
        let mut rgba = Vec::with_capacity((pixels * rows.len() as u32 * 4) as usize);
        for y in margin..margin + rows.len() as u32 {
            for x in margin..margin + pixels {
                let mut colour = self.ground(cover.to_world(x, y), metres, home);
                let at = (y * cover.across + x) as usize;
                if has_roads && edges[at] > 0.0 {
                    colour = with_road(self.look(), colour, cover.shown[at], edges[at]);
                }
                rgba.extend(colour.map(|v| v.clamp(0.0, 255.0).round() as u8));
                rgba.push(255);
            }
        }
        rgba
    }

    /// Whether a picture shows nothing but the open sea.
    pub fn is_open_sea(&self, rgba: &[u8]) -> bool {
        let deep = self.look().deep.map(|v| v.round() as u8);
        rgba.as_chunks::<4>().0.iter().all(|p| p[..3] == deep)
    }

    fn cover(&self, mut cover: Cover) -> Cover {
        let [low, high] = [cover.to_world(0, cover.down - 1), cover.to_world(cover.across - 1, 0)];
        let centre = [(low[0] + high[0]) / 2.0, (low[1] + high[1]) / 2.0];
        let near = self.roads.near(centre, (high[0] - low[0]).hypot(high[1] - low[1]) / 2.0 + MAIN_M);
        let ids: Vec<u32> = near.into_iter().filter(|id| self.own.binary_search(id).is_ok()).collect();
        cover.draw(self.roads, &ids);
        let Some(city) = self.city else { return cover };
        let [from, to] = RoadPicture::bounds();
        if (0..2).any(|axis| low[axis] > to[axis] || high[axis] < from[axis]) {
            return cover;
        }
        let sharper = (RoadPicture::PIXEL_M / cover.metres * SHARPER).max(1.0);
        for y in 0..cover.down {
            for x in 0..cover.across {
                let p = cover.to_world(x, y);
                if p[0] > to[0] {
                    break;
                }
                let drawn = ((city.road_at(p) - 0.5) * sharper + 0.5).clamp(0.0, 1.0);
                let shown = &mut cover.shown[(y * cover.across + x) as usize];
                *shown = shown.max(drawn);
            }
        }
        cover
    }

    /// The colour of a place without the roads drawn here.
    fn ground(&self, p: [f32; 2], pixel: f32, home: Option<&Home>) -> Colour {
        let Some(home) = home else { return self.land.colour(p, pixel, None) };
        home.at(p).unwrap_or_else(|| home.past(p, || self.land.colour(p, pixel, home.west_of(p))))
    }
}

/// A road over `ground`, which may have a road of Rockport's own picture already: that one keeps its light.
fn with_road(look: &Look, ground: Colour, shown: f32, spread: f32) -> Colour {
    let part = ((spread - EDGE[0]) / (EDGE[1] - EDGE[0])).clamp(0.0, 1.0);
    let dark = part * part * (3.0 - 2.0 * part) * (1.0 - look.road_in(ground));
    mix(ground.map(|v| v * (1.0 - dark)), look.road(), shown)
}

#[cfg(test)]
mod tests {
    use super::*;

    const ROCKPORT: Calibration = Calibration { origin: [-1224.8894, -1591.1449], width: 6659.332 };

    fn bridge() -> MapRoads {
        MapRoads::from_roads(vec![
            MapRoad { class: RoadClass::Main, points: vec![[-3000.0, 1300.0], [-2000.0, 1300.0]] },
            MapRoad { class: RoadClass::Main, points: vec![[1000.0, 1300.0], [2000.0, 1300.0]] },
            MapRoad { class: RoadClass::Path, points: vec![[-6000.0, 900.0], [-5900.0, 900.0]] },
        ])
    }

    #[test]
    fn a_road_off_rockports_picture_is_light_with_a_dark_edge() {
        let roads = bridge();
        let drawing =
            Drawing::new(&roads, None, &ROCKPORT, [[-10_000.0, -3000.0], [-900.0, 5000.0]], (Look::default(), 6.5));
        assert_eq!(drawing.own, [0, 2], "Rockport's own road is on its picture");
        let area = Calibration { origin: [-2650.0, 1150.0], width: 300.0 };
        let rgba = drawing.paint(area, 100, None);
        let pixel = |x: usize, y: usize| rgba[(y * 100 + x) * 4..][..4].to_vec();
        assert_eq!(pixel(50, 50), [139, 139, 139, 255]);
        let (edge, sea) = (pixel(50, 43), pixel(50, 5));
        assert!(edge[2] < sea[2] / 2, "{edge:?} {sea:?}");
    }

    #[test]
    fn the_open_sea_is_known() {
        let roads = bridge();
        let drawing =
            Drawing::new(&roads, None, &ROCKPORT, [[-10_000.0, -3000.0], [-900.0, 5000.0]], (Look::default(), 6.5));
        let at = |origin: [f32; 2]| drawing.paint(Calibration { origin, width: 100.0 }, 8, None);
        assert!(drawing.is_open_sea(&at([-9900.0, -2900.0])));
        assert!(!drawing.is_open_sea(&at([-2500.0, 1250.0])));
    }

    #[test]
    fn a_road_joins_one_of_rockports_picture_without_an_edge() {
        let look = Look::default();
        assert_eq!(with_road(&look, look.road(), 0.0, 1.0), look.road());
        assert_eq!(with_road(&look, [50.0; 3], 0.0, 1.0), [0.0; 3]);
    }
}
