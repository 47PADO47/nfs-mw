//! A story race can temporarily require its own player car and equipment.
use anyhow::{Context, Result};
use blackbox_gfx::RenderBackend;
use nfsmw_data::{
    car::{CarTables, customization::Selection, physics::performance::preset},
    gameplay::{GameplayData, Race},
};

use crate::scenes::world::{WorldScene, car_loader};

impl WorldScene {
    pub(in crate::scenes::world) fn queue_career_event(&mut self, event: &str) -> bool {
        if self.race.is_some() || self.gameplay.as_ref().is_none_or(|data| super::start::resolve(data, event).is_err())
        {
            return false;
        }
        self.queue_race(event.to_owned(), super::RaceOptions { career: true, ..Default::default() });
        true
    }

    pub(in crate::scenes::world) fn prepare_career_car(
        &mut self,
        renderer: &mut dyn RenderBackend,
        query: &str,
    ) -> Result<()> {
        let data = self.gameplay.as_ref().context("race data unavailable")?;
        let race = super::start::resolve(data, query).map_err(anyhow::Error::msg)?;
        let Some(preset_name) = story_preset(race) else { return Ok(()) };
        self.drive_story_preset(renderer, &preset_name).map(|_| ())
    }

    /// A story car is a ride on its installed model, with the package of its vehicle record.
    pub(super) fn drive_story_preset(
        &mut self,
        renderer: &mut dyn RenderBackend,
        preset_name: &str,
    ) -> Result<[u8; 7]> {
        let tables = CarTables::load(&self.dir)?;
        let ride = tables.preset(preset_name).context("forced player preset missing")?;
        let vehicle = preset::vehicle_name(self.physics.database(), ride).to_owned();
        let wanted = format!("{}:{}", ride.car_type_name, ride.preset_name);
        let stock = Selection::default();
        let prepared = self.prepared_cars.take(&ride.car_type_name, Some(&ride.preset_name), &stock);
        let (folder, model) = match prepared {
            Some(model) => (model.name.clone(), model),
            None => car_loader::load_named_car(&self.dir, &wanted)?,
        };
        let package = preset::read(self.physics.database(), &vehicle, preset_name)?.unwrap_or_default();
        let physics = self.physics.car_with_performance(&vehicle, package)?;
        self.start_driving_setup(renderer, folder, model, None, false)?;
        if let Some(drive) = self.players.lead_mut() {
            drive.set_performance(physics, package);
            drive.sound_car = Some(vehicle);
        }
        Ok(package.levels)
    }
}

/// The preset of the car the race `query` puts the player in, as `CAR:PRESET`.
pub(in crate::scenes::world) fn story_car(
    dir: &game_install::GameDir,
    data: &GameplayData,
    query: &str,
) -> Option<String> {
    let preset = story_preset(super::start::resolve(data, query).ok()?)?;
    let tables = CarTables::load(dir).ok()?;
    let ride = tables.preset(&preset)?;
    Some(format!("{}:{}", ride.car_type_name, ride.preset_name))
}

/// The car a story race puts the player in. In the final race the pursuit owns the award decision, including replays after
/// the car was given.
fn story_preset(race: &Race) -> Option<String> {
    match super::final_race::is_final_race(race) {
        true => None,
        false => race.story.player_car_type.clone(),
    }
}
