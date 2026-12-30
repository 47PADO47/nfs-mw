//! How the menu backdrop gets built without stalling the frame: its CPU work (reading and assembling the car, reading and
//! parsing the room's stage file) runs on a worker thread, and the frame thread uploads what comes back, a step a frame
//! (`MenuScene::update`): the room first, then the car. Until the car is up the backdrop draws nothing.

use std::sync::Arc;
use std::thread::JoinHandle;

use game_install::GameDir;
use nfsmw_data::car::{CarModel, LoadOptions};

use crate::frontend::look::{CarLook, Look};
use crate::frontend::room::RoomData;

#[path = "backdrop_career.rs"]
mod career;

/// An empty list needs the room alone. A failed car load leaves both fields empty.
pub(super) struct Staged {
    pub car: Option<(CarModel, LoadOptions)>,
    pub room: Option<Arc<RoomData>>,
}

/// Where the backdrop's build is.
#[derive(Default)]
pub(super) enum Build {
    /// Nothing left to do: built, failed, or never started.
    #[default]
    Idle,
    /// The car of the look is not up yet: it is parked, read, or waits for its turn to be (`backdrop_cars.rs`).
    Reading,
    /// The room is up; the car is read and waits for its upload.
    Car(Box<CarModel>, LoadOptions),
}

impl Build {
    /// Whether anything is still to be read or uploaded.
    pub fn pending(&self) -> bool {
        !matches!(self, Self::Idle)
    }
}

/// Starts reading the backdrop of `look` on a worker thread.
pub(super) fn spawn(dir: GameDir, look: Look) -> std::io::Result<JoinHandle<Staged>> {
    std::thread::Builder::new().name("menu-backdrop".to_owned()).spawn(move || read(&dir, &look))
}

/// Reads the car of `look` and the room of its stage.
fn read(dir: &GameDir, look: &Look) -> Staged {
    let _trace = blackbox_trace::scope("Frontend: read the menu backdrop");
    let car = load_car(dir, look);
    if car.is_none() && *look != Look::EmptyCars {
        return Staged { car, room: None };
    }
    let room = match RoomData::read(dir, look.stage()) {
        Ok(room) => Some(room),
        Err(e) => {
            log::warn!("the menu room is not drawn: {e:#}");
            None
        }
    };
    Staged { car, room }
}

/// The car the look shows, assembled from the install: the main look's career-start GTR, or the look's own car. A car
/// that cannot be loaded gives way to the default car; with that missing too, `None` leaves the flat backdrop.
fn load_car(dir: &GameDir, look: &Look) -> Option<(CarModel, LoadOptions)> {
    let default = CarLook::default_car();
    let selected = match look {
        Look::EmptyCars => return None,
        Look::Main => &default,
        Look::Car(look)
        | Look::SafeHouse(look)
        | Look::SafeHouseShowcase(look)
        | Look::Customization(look)
        | Look::Backroom(look)
        | Look::CarLot(look)
        | Look::LotShowcase(look)
        | Look::Showcase(look) => look,
    };
    let fallback = default.resolve(dir);
    let ride = selected.resolve(dir);
    let selected = match ride == fallback {
        true => None,
        false => match career::load(dir, look) {
            Some(Ok(car)) => return Some(car),
            Some(Err(error)) => {
                log::warn!("the selected saved car is unavailable: {error:#}");
                None
            }
            None => Some(ride),
        },
    };
    for (car, preset) in selected.into_iter().chain([fallback]) {
        let options = LoadOptions { lod: 'A', all_parts: false, preset };
        match nfsmw_data::car::load(dir, &car, &options) {
            Ok(model) => return Some((model, options)),
            Err(e) => log::warn!("the menu backdrop has no car ({car}): {e:#}"),
        }
    }
    None
}
