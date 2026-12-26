//! The cars a start puts on the road, read on the thread that builds the world. Reading one takes a quarter of a second,
//! which would stop the loading screen when the world goes in the window.

use nfsmw_data::car::customization::Selection;

use super::*;
use crate::career::{CareerHandle, ProfileDir};

/// A car waiting for the renderer to exist.
pub(super) struct PendingCar {
    pub(super) name: String,
    pub(super) model: CarModel,
    pub(super) script: Option<DriveScript>,
}

/// The player's car for `--drive`: its model and its driving script.
pub(super) fn load_pending_car(dir: &GameDir, d: DriveOptions) -> Result<PendingCar> {
    let (name, model) = super::car_loader::load_named_car(dir, &d.car)?;
    let script = d.script.as_deref().map(DriveScript::parse).transpose().map_err(anyhow::Error::msg)?;
    Ok(PendingCar { name, model, script })
}

struct PreparedCar {
    folder: String,
    preset: Option<String>,
    parts: Selection,
    model: CarModel,
}

/// Models that are read and not used yet.
#[derive(Default)]
pub(super) struct PreparedCars(Vec<PreparedCar>);

impl PreparedCars {
    /// The model of the car in `folder` with these parts, when it was read. It is handed out once.
    pub(super) fn take(&mut self, folder: &str, preset: Option<&str>, parts: &Selection) -> Option<CarModel> {
        let same = |car: &PreparedCar| {
            car.folder.eq_ignore_ascii_case(folder) && car.preset.as_deref() == preset && car.parts == *parts
        };
        let found = self.0.iter().position(same)?;
        Some(self.0.swap_remove(found).model)
    }

    /// Frees what no car of the start took.
    pub(super) fn clear(&mut self) {
        self.0 = Vec::new();
    }
}

/// What a start does after the world is there.
pub struct StartCars {
    pub career: CareerHandle,
    pub profiles: Option<ProfileDir>,
    /// The career race that begins at once: it can bring its own car.
    pub race: Option<String>,
}

impl WorldLoad {
    /// Reads the parts of `car` (`CAR[:PRESET]`), and the models the start asks for once the world is in the window. What
    /// cannot be read here is read then.
    pub fn with_cars(mut self, dir: &GameDir, car: &str, start: &StartCars) -> Self {
        let _trace = blackbox_trace::scope("World: read the cars of the start");
        // Decoded once and kept; the shared upload asks for it on the frame thread.
        let _ = super::materials::road_surface::detail_field();
        let folder = car.split_once(':').map_or(car, |(folder, _)| folder);
        if let Err(error) = garage::discover_parts(dir, &mut self.garage, folder) {
            log::debug!("{folder}: its parts are read later: {error:#}");
        }
        let current = garage::current_career_car(dir, &mut self.garage, &start.career, start.profiles.as_ref());
        let fitted = current.ok().flatten().map(|(_, selection)| selection).filter(|fitted| fitted.car == folder);
        let story = start.race.as_deref().and_then(|race| {
            let data = nfsmw_data::gameplay::cached(dir).ok()?;
            race::story_car(dir, &data, race)
        });
        let cars = std::thread::scope(|threads| {
            let fitted = threads.spawn(|| fitted.and_then(|fitted| load_fitted(dir, fitted)));
            let story = story.and_then(|story| load_story(dir, &story));
            [fitted.join().ok().flatten(), story]
        });
        self.cars.0.extend(cars.into_iter().flatten());
        self
    }
}

fn load_fitted(dir: &GameDir, fitted: crate::garage::Selection) -> Option<PreparedCar> {
    let options = nfsmw_data::car::LoadOptions { lod: 'A', all_parts: false, preset: None };
    let model = nfsmw_data::car::load_customized_driving(dir, &fitted.car, &options, &fitted.parts).ok()?;
    Some(PreparedCar { folder: fitted.car, preset: None, parts: fitted.parts, model })
}

fn load_story(dir: &GameDir, story: &str) -> Option<PreparedCar> {
    let (folder, preset) = story.split_once(':')?;
    let (_, model) = super::car_loader::load_named_car(dir, story).ok()?;
    Some(PreparedCar { folder: folder.to_owned(), preset: Some(preset.to_owned()), parts: Selection::default(), model })
}
