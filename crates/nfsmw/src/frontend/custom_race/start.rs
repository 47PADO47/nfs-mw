//! What the custom race hands the front end to start a race.

use anyhow::Context;
use blackbox_gfx::RenderBackend;
use game_install::GameDir;

use crate::garage::my_cars;
use crate::viewer::Scene;

/// What a custom race starts with.
#[derive(Clone, Debug, PartialEq)]
pub struct CustomStart {
    /// The race's collection name.
    pub race: String,
    /// The car type folder under `CARS/`, and the preset it is built with.
    pub car: String,
    pub preset: Option<String>,
    /// The slot of a saved car (`garage::my_cars::load`): a My Cars slot or a car of the loaded career, driven with its own
    /// parts, paint, upgrades and tuning.
    pub custom: Option<String>,
    pub options: crate::scenes::world::RaceOptions,
    pub transmission: crate::settings::Transmission,
}

/// The car `scene` drives takes the setup of the saved car `id` (`garage::my_cars::load`), which is a car of the same folder.
pub(in crate::frontend) fn wear_saved_car(
    dir: &GameDir,
    scene: &mut dyn Scene,
    renderer: &mut dyn RenderBackend,
    id: &str,
) -> anyhow::Result<()> {
    let model = scene.garage().context("The world has no garage")?;
    let folder = model.applied.car.clone();
    let selection = my_cars::load(dir, model, id, &folder)?;
    scene.apply_garage(renderer, selection)?;
    // The garage saves the driven car under its My Cars slot. A career car keeps its setup in the career.
    if !my_cars::is_career(id)
        && let Some(model) = scene.garage()
    {
        model.custom_slot = Some(id.to_owned());
    }
    Ok(())
}
