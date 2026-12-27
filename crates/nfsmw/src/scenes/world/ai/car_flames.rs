//! Nitrous flames for race opponents, police and animated scene vehicles. Every car's tail-pipe effects play its nitrous
//! group while its nitrous burns (`docs/specs/exhaust-flames.md` section 2); a cop has no shift timing, so it shows no
//! gear-change flame and only the nitrous one. The flames are the player's [`ExhaustFlames`]: one per opponent near the
//! camera, loaded before its first burn, and one per cop car that has burned nitrous there, loaded on the frame after its
//! first burn. They are freed when the car is gone, far away or the setting is off.
//!
//! Opponents burn in the player's enhanced style, each in colours of its own (`racer_look`). Police keep the original's.

use blackbox_attrib::Database;
use blackbox_gfx::RenderBackend;
use blackbox_render::EffectLayer;
use game_install::GameDir;
use glam::Vec3;
use nfsmw_data::car::physics::{PerformanceCatalog, PerformancePackage};

use super::TrafficWorld;
use crate::garage::ExhaustSelection;
use crate::scenes::world::exhaust::ExhaustFlames;
use crate::settings::StreetFlame;

/// Cars farther than this from the camera (render space, metres) have no flames: the original skips the pipe effects
/// of cars beyond a distance factor whose value is not mapped **[ours]**.
const DISTANCE: f32 = 200.0;
/// Beyond this from the camera an enhanced flame is a few pixels: no smoke, sparks or contact with the road **[ours]**.
const DETAIL_DISTANCE: f32 = 60.0;
/// Flames loaded on one frame: each load reads the particle textures from the install.
const LOADS_PER_FRAME: usize = 1;

/// The colours opponents take by turns, as indices of [`StreetFlame::COLOURS`]: mostly fire, now and then something loud.
const COLOURS: [usize; 8] = [0, 3, 4, 1, 0, 4, 2, 5];

/// The flames of the opponents and police cars, by the car's render key.
#[derive(Default)]
pub(in crate::scenes::world) struct CarFlames {
    cars: Vec<(u32, ExhaustFlames)>,
}

impl TrafficWorld {
    /// Once per frame, with the renderer: frees the flames of cars that are gone, neither cops nor racers, far from
    /// `camera` or of a setting turned off, and loads the flames of near racers and of near cops whose nitrous burns.
    /// Racers burn as `enhanced` says, or as the original without it.
    pub(in crate::scenes::world) fn maintain_car_flames(
        &mut self,
        renderer: &mut dyn RenderBackend,
        dir: &GameDir,
        db: &Database,
        enabled: bool,
        enhanced: Option<&ExhaustSelection>,
        camera: Vec3,
    ) {
        let near = |key: u32| {
            self.cars.iter().find(|car| car.render_key() == key).filter(|car| {
                enabled
                    && car.scene_flames().map_or_else(
                        || (car.is_cop() || car.is_racer()) && car.position().distance(camera) < DISTANCE,
                        |(at, _)| at.distance(camera) < DISTANCE,
                    )
            })
        };
        let (kept, gone): (Vec<_>, Vec<_>) =
            std::mem::take(&mut self.car_flames.cars).into_iter().partition(|(key, _)| near(*key).is_some());
        for (_, mut flames) in gone {
            flames.unload();
            flames.release(renderer);
        }
        self.car_flames.cars = kept;
        self.dress_racers(renderer, dir, db, enhanced, camera);
        if !enabled {
            return;
        }
        let mut loads = 0;
        for car in &self.cars {
            if loads == LOADS_PER_FRAME {
                return;
            }
            let key = car.render_key();
            let wanted = match car.scene_flames() {
                Some((at, burning)) => burning && at.distance(camera) < DISTANCE,
                None => {
                    (car.is_racer() || car.is_cop() && car.nitrous_burning())
                        && car.position().distance(camera) < DISTANCE
                }
            };
            if !wanted || self.car_flames.cars.iter().any(|(k, _)| *k == key) {
                continue;
            }
            let mut flames = ExhaustFlames::default();
            flames.set_enabled(true);
            if car.is_racer() && car.human_pedals().is_none() {
                let car_type = car.model().car_type.as_deref().unwrap_or(&car.model().name);
                flames.set_performance(matched_equipment(db, car_type));
            }
            flames.load(renderer, dir, db, car.model());
            self.car_flames.cars.push((key, flames));
            loads += 1;
        }
    }

    /// Gives the loaded flames of the racers the player's style, in colours of their own.
    fn dress_racers(
        &mut self,
        renderer: &mut dyn RenderBackend,
        dir: &GameDir,
        db: &Database,
        enhanced: Option<&ExhaustSelection>,
        camera: Vec3,
    ) {
        for (key, flames) in &mut self.car_flames.cars {
            let Some(car) = self.cars.iter().find(|car| car.render_key() == *key) else { continue };
            let Some(racer) = car.racer_id() else { continue };
            flames.set_enhanced(enhanced.is_some());
            let Some(own) = enhanced else { continue };
            flames.load(renderer, dir, db, car.model());
            flames.set_appearance(&racer_look(own, racer));
            flames.set_distant(car.render_pose(self.alpha).position.distance(camera) > DETAIL_DISTANCE);
        }
    }

    /// Once per drawn frame: the enhanced flames follow the cars as they are drawn, on the world's scaled time.
    pub(in crate::scenes::world) fn advance_flames(&mut self, dt: f32) {
        for (key, flames) in &mut self.car_flames.cars {
            let car = self.cars.iter().find(|car| car.render_key() == *key && car.is_racer());
            if let Some(car) = car {
                flames.advance_visual(dt, car.render_pose(self.alpha).transform());
                flames.set_render_pose(car.render_pose(self.alpha).transform());
            }
        }
    }

    /// During a shot the ordinary simulation is paused. Age unrelated particles without respawning them.
    pub(in crate::scenes::world) fn step_scene_flames(&mut self, dt: f32) {
        for (key, flames) in &mut self.car_flames.cars {
            match self.cars.iter().find(|car| car.render_key() == *key && car.scene_flames().is_some()) {
                Some(car) => flames.step(dt, &car.flame_state()),
                None => flames.age(dt),
            }
        }
    }

    /// One physics step of every car's flames, from the car's pose, speed, gear, throttle and nitrous.
    pub(super) fn step_car_flames(&mut self, dt: f32) {
        for (key, flames) in &mut self.car_flames.cars {
            match self.cars.iter().find(|car| car.render_key() == *key) {
                Some(car) if car.is_racer() && car.human_pedals().is_none() => {
                    flames.step_opponent(dt, &car.flame_state());
                }
                Some(car) => flames.step(dt, &car.flame_state()),
                None => flames.age(dt),
            }
        }
    }

    /// Appends the cars' flame batches to `layer`; [`Self::reclaim_car_flames`] takes the buffers back after the upload.
    /// Returns the enhanced flames of the nearest car that burns, whose light is worth a free slot.
    pub(in crate::scenes::world) fn car_flame_geometry(
        &mut self,
        camera: Vec3,
        forward: Vec3,
        world: &blackbox_collision::CollisionWorld,
        layer: &mut EffectLayer,
    ) -> std::ops::Range<usize> {
        let mut nearest = (DETAIL_DISTANCE, 0..0);
        for (_, flames) in &mut self.car_flames.cars {
            let start = layer.flames.len();
            flames.geometry_in_world(camera, forward, world, layer);
            let Some(first) = layer.flames.get(start) else { continue };
            let distance = first.to_world.w_axis.truncate().distance(camera);
            if distance < nearest.0 {
                nearest = (distance, start..layer.flames.len());
            }
        }
        nearest.1
    }

    pub(in crate::scenes::world) fn reclaim_car_flames(&mut self, layer: &mut EffectLayer) {
        for (_, flames) in &mut self.car_flames.cars {
            flames.reclaim(layer);
        }
    }

    /// Frees every car's flames (the scene closes).
    pub(super) fn release_car_flames(&mut self, renderer: &mut dyn RenderBackend) {
        for (_, mut flames) in self.car_flames.cars.drain(..) {
            flames.unload();
            flames.release(renderer);
        }
    }
}

/// An opponent's matched engine can support blow-off. The shift event itself is separate (exhaust-flames §2).
fn matched_equipment(db: &Database, car_type: &str) -> PerformancePackage {
    PerformanceCatalog::read(db, car_type).map_or_else(|_| PerformancePackage::default(), |catalog| catalog.maximum())
}

/// The player's flame settings for opponent `racer`: a little shorter or longer, wider or narrower than the player's,
/// with less smoke, and in the next set of colours, so that the cars of one race can be told apart.
fn racer_look(own: &ExhaustSelection, racer: usize) -> ExhaustSelection {
    let mut look = own.clone();
    let colours = StreetFlame::COLOURS[COLOURS[racer % COLOURS.len()]].1;
    look.street.set_colours(colours);
    [look.root, look.tail] = match racer % COLOURS.len() {
        0 => [ExhaustSelection::default().root, ExhaustSelection::default().tail],
        _ => [colours[0], colours[1]],
    };
    let size = |value: u16, step: usize| {
        let factor = 0.88 + 0.06 * ((racer * 3 + step) % 5) as f32;
        (f32::from(value) * factor).round() as u16
    };
    look.street.length = size(look.street.length, 0);
    look.street.width = size(look.street.width, 2);
    // The player drives through what the cars ahead leave behind.
    look.street.smoke /= 2;
    look
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn opponents_differ_in_colour_and_size_but_keep_the_players_style() {
        let mut own = ExhaustSelection::street();
        own.street.sputter = 40;
        own.street.dynamic = 0;
        let looks: Vec<_> = (0..4).map(|racer| racer_look(&own, racer)).collect();
        for (i, look) in looks.iter().enumerate() {
            assert_eq!((look.kind, look.street.sputter, look.street.dynamic), (own.kind, 40, 0));
            assert!((88..=112).contains(&look.street.length) && (88..=112).contains(&look.street.width));
            assert!(looks[..i].iter().all(|other| other.street.colours() != look.street.colours()));
            assert_eq!(*look, racer_look(&own, i), "the same car keeps its look");
        }
    }

    #[test]
    #[ignore = "needs the installed game (NFSMW_GAME_DIR)"]
    fn installed_opponents_have_an_upgraded_engine_for_enhanced_flames() {
        let dir = GameDir::open(std::env::var_os("NFSMW_GAME_DIR").unwrap()).unwrap();
        let data = nfsmw_data::car::physics::PhysicsData::load(&dir).unwrap();
        for name in ["gti", "punto", "mustanggt"] {
            let equipment = matched_equipment(data.database(), name);
            assert!(equipment.get(nfsmw_data::car::physics::PerformanceCategory::Engine) > 0, "{name}");
        }
    }
}
