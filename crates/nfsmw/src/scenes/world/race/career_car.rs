//! A story race can temporarily require its own player car and equipment.
use anyhow::{Context, Result};
use blackbox_gfx::RenderBackend;
use nfsmw_data::car::CarTables;

use crate::scenes::world::start::PresetEquipment;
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
        // The pursuit owns the award decision, including replays after the car was given.
        if super::final_race::is_final_race(race) {
            return Ok(());
        }
        let Some(preset_name) = race.story.player_car_type.clone() else { return Ok(()) };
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
        let wanted = format!("{}:{}", ride.car_type_name, ride.preset_name);
        let (folder, model) = car_loader::load_named_car(&self.dir, &wanted)?;
        let equipment = PresetEquipment::read(&mut self.physics, ride)?;
        let levels = equipment.package.levels;
        self.start_driving_setup(renderer, folder, model, None, false)?;
        if let Some(drive) = self.players.lead_mut() {
            equipment.fit(drive);
        }
        Ok(levels)
    }
}
