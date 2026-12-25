//! The cars of a menu backdrop: the one on show, the ones kept uploaded beside it, and the ones being read. Browsing the
//! cars of a list goes back and forth between neighbours, so the cars next to the one on show are read and uploaded
//! while nothing else happens, and a switch to one of them needs no loading at all
//! (docs/specs/garage-preview-lifetime.md, "Cars kept for browsing").

use std::collections::VecDeque;
use std::thread::JoinHandle;

use blackbox_gfx::RenderBackend;
use nfsmw_data::car::{CarModel, LoadOptions};

use super::build::{self, Build, Staged};
use super::{INTRO_SECONDS, MenuScene};
use crate::frontend::blackboard::Blackboard;
use crate::frontend::look::Look;
use crate::frontend::room::Room;
use crate::frontend::room_fx::RoomFx;
use crate::scenes::car::CarScene;
use crate::viewer::Scene;

/// Cars kept uploaded beside the one on show: its two neighbours and the one before.
const PARKED_LIMIT: usize = 3;
/// Cars read at the same time. A fast scroll leaves reads behind that cannot be stopped; the next one waits for them
/// instead of adding to them.
const READERS: usize = 2;

/// The cars beside the one on show.
#[derive(Default)]
pub(super) struct Cars {
    /// The look the car on show was built for.
    shown: Option<Look>,
    /// Oldest first.
    parked: VecDeque<Parked>,
    /// The reads under way, and the finished ones nobody took yet.
    reading: Vec<Reading>,
    /// The looks a switch is likely to ask for next.
    nearby: Vec<Look>,
}

struct Parked {
    look: Look,
    car: CarScene,
    /// The rest pose of its orbit camera (`MenuScene::rest`).
    rest: (f32, f32),
}

struct Reading {
    look: Look,
    worker: JoinHandle<Staged>,
}

/// What became of the read of a look.
enum Read {
    /// No worker has it.
    Missing,
    Running,
    Done(Box<Staged>),
    /// It panicked, or could not start.
    Failed,
}

impl Cars {
    fn read(&mut self, look: &Look) -> Read {
        let Some(at) = self.reading.iter().position(|read| read.look == *look) else { return Read::Missing };
        if !self.reading[at].worker.is_finished() {
            return Read::Running;
        }
        match self.reading.swap_remove(at).worker.join() {
            Ok(staged) => Read::Done(Box::new(staged)),
            Err(_) => {
                log::warn!("the menu backdrop worker panicked");
                Read::Failed
            }
        }
    }

    /// Whether another read may start.
    fn reader_free(&self) -> bool {
        self.reading.iter().filter(|read| !read.worker.is_finished()).count() < READERS
    }

    /// Drops the finished reads that neither `wanted` nor the neighbours need.
    fn drop_stale(&mut self, wanted: &Look) {
        let Self { reading, nearby, .. } = self;
        reading.retain(|read| read.look == *wanted || nearby.contains(&read.look) || !read.worker.is_finished());
    }

    fn park(&mut self, renderer: &mut dyn RenderBackend, parked: Parked) {
        self.parked.push_back(parked);
        while self.parked.len() > PARKED_LIMIT {
            let far = self.parked.iter().position(|car| !self.nearby.contains(&car.look));
            if let Some(mut expired) = self.parked.remove(far.unwrap_or(0)) {
                expired.car.close(renderer);
            }
        }
    }

    /// The first neighbour that is neither on show nor parked.
    fn next_nearby(&self) -> Option<Look> {
        let there = |look: &Look| self.shown.as_ref() == Some(look) || self.parked.iter().any(|car| car.look == *look);
        self.nearby.iter().find(|look| !there(look)).cloned()
    }

    /// Releases every car but the one on show. A read under way is left to finish; its result is dropped.
    pub fn release(&mut self, renderer: &mut dyn RenderBackend) {
        for mut parked in self.parked.drain(..) {
            parked.car.close(renderer);
        }
        self.reading.clear();
        self.nearby.clear();
    }
}

impl MenuScene {
    /// Asks for the car (and the room) of the current look; `advance` brings it up.
    pub(super) fn begin_build(&mut self) {
        self.build = Build::Reading;
        self.begin_read(self.look.clone());
    }

    /// Starts reading `look` on a worker, unless one has it or too many are busy. Whether it is being read now.
    fn begin_read(&mut self, look: Look) -> bool {
        if self.cars.reading.iter().any(|read| read.look == look) {
            return true;
        }
        let Some(dir) = self.dir.clone().filter(|_| self.cars.reader_free()) else { return false };
        match build::spawn(dir, look.clone()) {
            Ok(worker) => self.cars.reading.push(Reading { look, worker }),
            Err(e) => {
                log::warn!("the menu backdrop is not built: {e}");
                return false;
            }
        }
        true
    }

    /// The cars the menu may ask for next, nearest first. They are read and uploaded once the current one is up.
    pub(super) fn set_nearby(&mut self, looks: Vec<Look>) {
        let stage = self.look.stage();
        self.cars.nearby = looks.into_iter().filter(|look| look.stage() == stage).take(PARKED_LIMIT - 1).collect();
    }

    /// Takes what the worker read: the room is uploaded now, the car on the next update. A worker that found no car
    /// leaves the flat backdrop.
    fn staged(&mut self, renderer: &mut dyn RenderBackend, staged: Staged) {
        let Some((model, options)) = staged.car else { return };
        if self.room.is_none() {
            let fx = staged.room.as_ref().zip(self.dir.clone());
            self.fx = fx.and_then(|(data, dir)| RoomFx::new(dir, data.placements().to_vec()));
            self.room = staged.room.as_ref().map(|data| Room::upload(renderer, data));
            let board = self.room.as_ref().and_then(Room::board).zip(self.dir.clone());
            self.board = board.map(|(stock, dir)| Blackboard::new(dir, stock));
        }
        self.build = Build::Car(Box::new(model), options);
    }

    /// Uploads `model` as a car of this stage, with its orbit camera's rest pose.
    fn make_car(
        &self,
        renderer: &mut dyn RenderBackend,
        model: CarModel,
        options: LoadOptions,
    ) -> Option<(CarScene, (f32, f32))> {
        let _trace = blackbox_trace::scope("Frontend: upload a menu car");
        let mut car = CarScene::new(model, 0.0).with_source(self.dir.clone()?, options);
        car.set_car_shading(self.shading);
        // The room has its own floor at the same height; the car's placeholder floor would z-fight with it.
        car.placeholder_floor = self.room.is_none();
        let stand = self.look.stage().car_stand();
        car.stand_on(stand.yaw, stand.sink);
        if let Err(e) = car.init(renderer) {
            log::warn!("the menu backdrop has no car: {e:#}");
            car.close(renderer);
            return None;
        }
        let camera = car.camera_mut();
        let rest = (camera.yaw, camera.distance);
        Some((car, rest))
    }

    /// Uploads the car and starts its camera.
    pub(super) fn upload_car(&mut self, renderer: &mut dyn RenderBackend, model: CarModel, options: LoadOptions) {
        if let Some((car, rest)) = self.make_car(renderer, model, options) {
            self.show_car(renderer, car, rest);
        }
    }

    /// Puts `car` on show. The car it replaces is parked for the way back when the front end's camera shows this
    /// backdrop; a car the player's own camera turned is released.
    fn show_car(&mut self, renderer: &mut dyn RenderBackend, car: CarScene, rest: (f32, f32)) {
        let previous = self.car.replace(car).zip(self.cars.shown.replace(self.look.clone()));
        let previous_rest = std::mem::replace(&mut self.rest, rest);
        // With the front end's camera there is no intro of the orbit camera: the camera's own intro is the one.
        self.intro = if self.uses_rig() { INTRO_SECONDS } else { 0.0 };
        self.awaiting_car = false;
        self.still = None;
        let Some((mut car, look)) = previous else { return };
        if !self.uses_rig() || self.cars.shown.as_ref() == Some(&look) {
            car.close(renderer);
            return;
        }
        self.cars.park(renderer, Parked { look, car, rest: previous_rest });
    }

    /// Shows the car of the current look if it is here already: on show still, or parked.
    fn restore_car(&mut self, renderer: &mut dyn RenderBackend) -> bool {
        if self.car.is_some() && self.cars.shown.as_ref() == Some(&self.look) {
            self.awaiting_car = false;
            self.still = None;
            return true;
        }
        let Some(at) = self.cars.parked.iter().position(|parked| parked.look == self.look) else { return false };
        let Some(Parked { mut car, rest, .. }) = self.cars.parked.remove(at) else { return false };
        // The shading can have changed while the car was parked.
        car.set_car_shading(self.shading);
        car.reshow(renderer);
        car.refresh_effects(renderer);
        self.show_car(renderer, car, rest);
        true
    }

    /// One step of the build, never blocking: takes the worker's result once it is done, then uploads the room, then the
    /// car, a step a frame. With the wanted car up, a step for one of its neighbours.
    pub(super) fn advance(&mut self, renderer: &mut dyn RenderBackend) {
        match std::mem::take(&mut self.build) {
            Build::Idle => self.advance_nearby(renderer),
            Build::Reading => self.advance_wanted(renderer),
            // The room shows with its car: it waits for a board that is still being chalked.
            Build::Car(model, options) if self.board.as_ref().is_some_and(Blackboard::unfinished) => {
                self.build = Build::Car(model, options);
            }
            Build::Car(model, options) => self.upload_car(renderer, *model, options),
        }
    }

    fn advance_wanted(&mut self, renderer: &mut dyn RenderBackend) {
        if self.restore_car(renderer) {
            return;
        }
        self.cars.drop_stale(&self.look);
        match self.cars.read(&self.look) {
            Read::Done(staged) => self.staged(renderer, *staged),
            Read::Failed => {}
            Read::Running => self.build = Build::Reading,
            Read::Missing => {
                // Reads left behind by a fast scroll go first; a thread that cannot start leaves the flat backdrop.
                if self.begin_read(self.look.clone()) || !self.cars.reader_free() {
                    self.build = Build::Reading;
                }
            }
        }
    }

    fn advance_nearby(&mut self, renderer: &mut dyn RenderBackend) {
        if self.car.is_none() || self.cars.shown.is_none() || !self.uses_rig() {
            return;
        }
        let Some(look) = self.cars.next_nearby() else { return };
        self.cars.drop_stale(&look);
        let made = match self.cars.read(&look) {
            Read::Running => return,
            Read::Missing if self.begin_read(look.clone()) || !self.cars.reader_free() => return,
            Read::Done(staged) => staged.car.and_then(|(model, options)| self.make_car(renderer, model, options)),
            Read::Missing | Read::Failed => None,
        };
        match made {
            Some((car, rest)) => self.cars.park(renderer, Parked { look, car, rest }),
            // It is asked for again when the player gets there, which reports what is wrong with it.
            None => self.cars.nearby.retain(|other| *other != look),
        }
    }

    /// Builds the whole backdrop now, waiting for the worker (tests that need the car in place).
    #[cfg(test)]
    pub fn settle(&mut self, renderer: &mut dyn RenderBackend) {
        while self.build.pending() {
            self.advance(renderer);
            std::thread::sleep(std::time::Duration::from_millis(1));
        }
    }

    /// Reads and uploads every neighbour now.
    #[cfg(test)]
    pub fn settle_nearby(&mut self, renderer: &mut dyn RenderBackend) {
        self.settle(renderer);
        while self.cars.next_nearby().is_some() {
            self.advance(renderer);
            std::thread::sleep(std::time::Duration::from_millis(1));
        }
    }
}
