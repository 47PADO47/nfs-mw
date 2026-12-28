//! The cars the player puts on the road by name (`traffic spawn`, the World panel): one that drives joins the traffic, one that is
//! parked stands where it was asked for until it is let go or removed. The manager never takes a parked car away, and its count
//! of cars leaves them out. A car can have a colour of its own, which makes it another model of the loader's: `CAR:#RRGGBB`.

use blackbox_collision::CollisionWorld;
use blackbox_gfx::RenderBackend;
use blackbox_roads::{LaneType, NavKind, RoadNav, SegmentFilter};
use glam::{Vec2, Vec3};
use nfsmw_data::car::physics::SurfaceTable;

use super::car::{AiCar, Role, Start};
use super::traffic::Cruise;
use super::{Focus, TrafficWorld};
use crate::scenes::world::WorldScene;
use crate::scenes::world::drive::WorldGround;
use crate::scenes::world::road::Spawn;
use crate::scenes::world::space;
use crate::traffic_requests::{SpawnRequest, Stay};

/// The room between a parked car and its neighbours, metres.
const ROOM: f32 = 1.0;
/// How far a parked car moves on when its place is taken, and how often.
const NEXT_PLACE: f32 = 2.0;
const PLACES: u8 = 20;
/// Half the length of the player's car, which the traffic does not know.
const PLAYER_HALF: f32 = 2.5;
/// The road says how high the ground is when it is this near a parked car's place, metres.
const ROAD_NEAR: f32 = 25.0;
/// How far ahead of a car that is let go its cursor starts, metres.
const LOOK_AHEAD: f32 = 30.0;

const COLOURS: [(&str, [u8; 3]); 8] = [
    ("black", [12, 12, 14]),
    ("white", [235, 235, 235]),
    ("silver", [160, 164, 168]),
    ("red", [170, 14, 16]),
    ("orange", [220, 92, 10]),
    ("yellow", [236, 190, 16]),
    ("green", [20, 104, 44]),
    ("blue", [16, 52, 150]),
];

/// The colour a word names: `#RRGGBB` or a plain name.
fn colour(word: &str) -> Option<[u8; 3]> {
    if let Some((_, rgb)) = COLOURS.iter().find(|(name, _)| name.eq_ignore_ascii_case(word)) {
        return Some(*rgb);
    }
    let hex = word.strip_prefix('#').filter(|hex| hex.len() == 6)?;
    let value = u32::from_str_radix(hex, 16).ok()?;
    let [_, r, g, b] = value.to_be_bytes();
    Some([r, g, b])
}

/// The car and the colour of a model key; `None` for a car in its own colours.
pub(super) fn paint(key: &str) -> Option<(&str, [u8; 3])> {
    let (car, _) = key.split_once(":#")?;
    colour(&key[car.len() + 1..]).map(|rgb| (car, rgb))
}

/// The car of a model key, without its colour.
pub(super) fn unpainted(key: &str) -> &str {
    paint(key).map_or(key, |(car, _)| car)
}

/// What `traffic spawn` says after the car's name.
#[derive(Debug, PartialEq)]
struct Wish {
    metres: f32,
    towards: bool,
    stay: Stay,
    colour: Option<[u8; 3]>,
}

fn wish(words: &[&str]) -> Result<Wish, String> {
    let mut wish = Wish { metres: f32::NAN, towards: false, stay: Stay::Drives, colour: None };
    for word in words {
        match *word {
            "oncoming" => wish.towards = true,
            "same" => wish.towards = false,
            "parked" => wish.stay = Stay::Parked,
            word => match (colour(word), word.parse::<f32>()) {
                (Some(rgb), _) => wish.colour = Some(rgb),
                (None, Ok(metres)) => wish.metres = metres,
                (None, Err(_)) => {
                    return Err(format!("{word:?} is not a distance, a colour (red, #RRGGBB), `parked` or `oncoming`"));
                }
            },
        }
    }
    if wish.metres.is_nan() {
        wish.metres = match wish.stay {
            Stay::Parked => 10.0,
            _ => 30.0,
        };
    }
    match wish.metres.abs() <= 1000.0 {
        true => Ok(wish),
        false => Err("the distance is from -1000 to 1000 metres".into()),
    }
}

/// `traffic spawn <car> [metres] [parked] [oncoming] [colour]`: asks for `car` (a mod's traffic car, or the `pvehicle` of one of the
/// game's) that many metres ahead of the player, facing the way the player does or, with `oncoming`, the player. One that
/// drives comes on the nearest lane that can take a car, 30 m ahead by default; `parked` stands exactly there, 10 m by default.
/// It is placed as soon as its model is loaded (a few seconds the first time), whatever the traffic density is.
pub(super) fn spawn_car(scene: &mut WorldScene, focus: Focus, car: &str, words: &[&str]) -> Result<String, String> {
    let Wish { metres, towards, stay, colour } = wish(words)?;
    super::commands::not_placing(scene)?;
    let cars = nfsmw_data::car::list(&scene.dir);
    let named = |name: &str| scene.physics.database().collection("pvehicle", &name.to_ascii_lowercase()).is_some();
    let name = nfsmw_data::car::pick_folder(&cars, car).or_else(|| named(car).then_some(car));
    let name = name.ok_or_else(|| format!("no car is called {car} (Tab lists them)"))?;
    let key = match colour {
        Some([r, g, b]) => format!("{name}:#{r:02X}{g:02X}{b:02X}"),
        None => name.to_owned(),
    };
    let at = [focus.position[0] + focus.heading.cos() * metres, focus.position[1] + focus.heading.sin() * metres];
    let turn = match towards {
        true => std::f32::consts::PI,
        false => 0.0,
    };
    let ask = SpawnRequest { stay, ..SpawnRequest::new(&key, at, focus.heading + turn) };
    if !crate::traffic_requests::ask(ask) {
        return Err("too many cars are waiting to be placed".into());
    }
    let does = match stay {
        Stay::Parked => "parks",
        _ => "comes",
    };
    Ok(format!("{name} {does} {metres:.0} m ahead as soon as it is loaded"))
}

/// `traffic hold [off]` and `traffic remove [all]`: the cars that were put on the road by name.
pub(super) fn change_asked(traffic: &mut TrafficWorld, words: &[&str]) -> Result<String, String> {
    match words {
        ["hold"] => Ok(format!("{} cars stand still", traffic.hold_asked())),
        ["hold", "off"] => Ok(match traffic.release_asked() {
            (0, 0) => "no car stands still".to_owned(),
            (freed, 0) => format!("{freed} cars drive on"),
            (freed, stuck) => format!("{freed} cars drive on; {stuck} have no road near them"),
        }),
        ["remove"] => {
            traffic.remove_last_asked().map(|name| format!("{name} is gone")).ok_or("no car was put here".into())
        }
        ["remove", "all"] => {
            crate::traffic_requests::take();
            Ok(format!("{} cars removed", traffic.remove_asked()))
        }
        _ => Err("usage: traffic hold [off] | remove [all]".into()),
    }
}

impl TrafficWorld {
    /// How many cars on the road were put there by name.
    pub(in crate::scenes::world) fn asked_count(&self) -> usize {
        self.cars.iter().filter(|car| car.stay() != Stay::Traffic).count()
    }

    fn take_not_placed(&mut self) -> Option<String> {
        self.not_placed.take()
    }

    fn remove_last_asked(&mut self) -> Option<String> {
        let at = self.cars.iter().rposition(|car| car.stay() != Stay::Traffic)?;
        Some(self.cars.remove(at).name)
    }

    fn remove_asked(&mut self) -> usize {
        let before = self.cars.len();
        self.cars.retain(|car| car.stay() == Stay::Traffic);
        before - self.cars.len()
    }

    fn hold_asked(&mut self) -> usize {
        let asked = self.cars.iter_mut().filter(|car| car.stay() != Stay::Traffic);
        asked.map(|car| car.set_stay(Stay::Parked)).count()
    }

    /// Lets the parked cars drive off, each on the lane nearest to it. Returns how many do, and how many have no lane.
    fn release_asked(&mut self) -> (usize, usize) {
        let (mut freed, mut stuck) = (0, 0);
        for car in self.cars.iter_mut().filter(|car| car.is_parked()) {
            let [x, y] = car.heading();
            let heading = Vec3::from(space::to_physics(Vec3::new(x, y, 0.0)));
            let mut nav = RoadNav::new(NavKind::Direction, LaneType::Racing, SegmentFilter::default());
            if !nav.init_at_point(&self.network, &self.index, car.physics_position(), heading, false) {
                stuck += 1;
                continue;
            }
            nav.enable_trail(&self.network);
            nav.advance_with_lookahead(&self.network, LOOK_AHEAD, Vec3::ZERO, LOOK_AHEAD, &mut self.rng.population);
            car.drive_off(nav);
            freed += 1;
        }
        (freed, stuck)
    }

    /// Parks the model at `index` where `ask` wants it, or a little further on when a car stands there. Returns whether it stands.
    pub(super) fn park_model_at(
        &mut self,
        index: usize,
        ask: &SpawnRequest,
        focus: Focus,
        collision: &CollisionWorld,
        surfaces: &SurfaceTable,
    ) -> bool {
        let model = &self.models[index];
        let (player, wanted) = (Vec2::from(focus.position), Vec2::from(ask.at));
        let half = model.physics.spec.dimension.z;
        let trailer = model.trailer.as_ref().map_or(0.0, |trailer| 2.0 * trailer.physics.spec.dimension.z);
        let others = self.cars.iter().map(|car| (car.position().truncate(), car.half_length() + car.trailer_length()));
        let others: Vec<(Vec2, f32)> = others.chain([(player, PLAYER_HALF)]).collect();
        let away = (wanted - player).try_normalize().unwrap_or(Vec2::from_angle(ask.heading));
        let Some(at) = free_place(wanted, away, half + trailer, &others) else { return false };

        let height = focus.body.map(|body| body.position.y);
        let point = Vec3::from(space::to_physics(at.extend(0.0))).with_y(height.unwrap_or(0.0));
        let facing = Vec2::from_angle(ask.heading);
        let heading = Vec3::from(space::to_physics(facing.extend(0.0)));
        let mut nav = RoadNav::new(NavKind::Direction, LaneType::Racing, SegmentFilter::default());
        let on_road = nav.init_at_point(&self.network, &self.index, point, heading, false)
            && Vec2::new(nav.position.x - point.x, nav.position.z - point.z).length() < ROAD_NEAR;
        nav.half_width = model.physics.spec.dimension.x;
        // The road ahead can be higher than the player; beside a road only the player's own height is known.
        let heights = [on_road.then_some(nav.position.y), height];
        let start = Start {
            stagger: 0,
            speed: 0.0,
            cruise: super::mod_traffic::scaled(Cruise::default(), unpainted(&model.name)),
            patrol: false,
        };
        let ground = WorldGround { collision, surfaces };
        let car = heights.into_iter().flatten().find_map(|height| {
            let spawn = Spawn { position: at.extend(height), heading: ask.heading };
            AiCar::place(model, Role::Traffic, nav.clone(), spawn, start, &ground)
        });
        let Some(mut car) = car else { return false };
        car.set_stay(Stay::Parked);
        log::info!("traffic: {} is parked at ({:.0}, {:.0})", car.name, at.x, at.y);
        self.admit(car);
        true
    }
}

/// The first place from `at` on, along `away`, where a car of this half length touches none of the others.
fn free_place(at: Vec2, away: Vec2, half: f32, others: &[(Vec2, f32)]) -> Option<Vec2> {
    let places = (0..PLACES).map(|step| at + away * NEXT_PLACE * f32::from(step));
    places.into_iter().find(|place| others.iter().all(|(other, length)| place.distance(*other) > half + length + ROOM))
}

impl WorldScene {
    /// The tools hold the world still while a panel is open: the cars asked for meanwhile come at once, not when it goes.
    /// `seconds` is real time: it runs out for a car that finds no place.
    pub(in crate::scenes::world) fn serve_asked_while_paused(
        &mut self,
        renderer: &mut dyn RenderBackend,
        seconds: f32,
    ) {
        let (paused, focus) = (self.tools_paused(), self.traffic_focus());
        let Some(traffic) = self.traffic.as_mut() else { return };
        self.extra.placed_cars = traffic.asked_count();
        if let Some(trouble) = traffic.take_not_placed() {
            self.extra.toast = Some(trouble);
        }
        if !paused || !crate::traffic_requests::waiting() {
            return;
        }
        let (collision, _) = self.residency.world_parts();
        traffic.serve_asked_cars(seconds, focus, collision, &self.physics.surfaces);
        // `prepare_traffic` loads the models while the world runs.
        let submit = self.residency.complete();
        super::load_requested(self, renderer, submit, false);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_words_after_the_car_come_in_any_order() {
        let drives = Wish { metres: 30.0, towards: false, stay: Stay::Drives, colour: None };
        assert_eq!(wish(&[]).unwrap(), drives);
        assert_eq!(wish(&["60", "oncoming"]).unwrap(), Wish { metres: 60.0, towards: true, ..drives });
        let parked = Wish { metres: 10.0, towards: false, stay: Stay::Parked, colour: Some([255, 0, 128]) };
        assert_eq!(wish(&["#ff0080", "parked"]).unwrap(), parked);
        assert_eq!(wish(&["parked", "Red"]).unwrap().colour, Some([170, 14, 16]));
        assert!(wish(&["sideways"]).is_err());
        assert!(wish(&["2000"]).is_err());
        assert!(wish(&["inf"]).is_err());
    }

    #[test]
    fn a_colour_is_a_part_of_the_model_key() {
        assert_eq!(paint("VAN:#FF0080"), Some(("VAN", [255, 0, 128])));
        assert_eq!(unpainted("VAN:#FF0080"), "VAN");
        for key in ["VAN", "VAN:PRESET", "VAN:/2", "VAN:#12"] {
            assert_eq!(paint(key), None);
            assert_eq!(unpainted(key), key);
        }
    }

    #[test]
    fn a_parked_car_moves_on_until_nothing_is_in_its_way() {
        let (start, ahead) = (Vec2::new(10.0, 0.0), Vec2::X);
        let player = (Vec2::ZERO, 2.5);
        assert_eq!(free_place(start, ahead, 2.5, &[player]), Some(start));
        assert_eq!(free_place(start, ahead, 2.5, &[player, (start, 2.5)]), Some(Vec2::new(18.0, 0.0)));
        let wall: Vec<_> = (0..40).map(|at| (Vec2::new(at as f32 * 2.0, 0.0), 2.5)).collect();
        assert_eq!(free_place(start, ahead, 2.5, &wall), None);
    }
}
