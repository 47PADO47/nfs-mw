//! The world keeps its driving state while the original shop platform is in the window.

use anyhow::Result;
use blackbox_gfx::RenderBackend;
use nfsmw_data::car::{LoadOptions, PreviewCache};

use super::WorldScene;
use crate::frontend::{GarageBackdrop, GarageStage};
use crate::garage::{Selection, View};
use crate::viewer::Scene;

impl WorldScene {
    pub(in crate::scenes::world) fn garage_entry_allowed(&self) -> bool {
        nfsmw_career::safehouse::EntryPermissions::compute(self.race.is_some(), self.safe_house_phase())
            .allows(nfsmw_career::safehouse::ZoneKind::CustomShop)
    }

    pub(in crate::scenes::world) fn remember_garage_exit(&mut self, zone: &str) {
        self.garage_exit = self.gameplay.as_ref().and_then(|gameplay| gameplay.zone_respawn(zone));
    }

    pub(in crate::scenes::world) fn leave_garage_at_exit(&mut self) {
        let Some(marker) = self.garage_exit.take() else { return };
        if let Some(drive) = self.players.lead_mut() {
            drive.respawn_at(super::super::entry_zones::exit_spawn(marker));
        }
        self.career.respawn.guests_behind = true;
    }

    pub(in crate::scenes::world) fn show_garage_view(
        &mut self,
        renderer: &mut dyn RenderBackend,
        stage: View,
        camera: &'static str,
    ) -> Result<()> {
        let stage = match stage {
            View::Cars | View::EmptyCars => GarageStage::Cars,
            View::Customization => GarageStage::Customization,
            View::Backroom => GarageStage::Backroom,
        };
        let new = self.garage_backdrop.is_none();
        let previews = self.career.garage.as_ref().map(|session| &session.previews);
        let model = match new {
            true => Some(load_model(&self.dir, &self.garage.draft, previews)?),
            false => None,
        };
        if new {
            // The world stands still behind the shop: its night, weather and lamps stay out there.
            crate::viewer::indoors::enter(renderer);
        }
        let mut backdrop = self.garage_backdrop.take().unwrap_or_else(|| GarageBackdrop::shop(self.dir.clone()));
        backdrop.set_car_shading(self.car_shading);
        let draft = &self.garage.draft;
        let result = backdrop.set_stage(renderer, stage).and_then(|()| {
            if let Some(model) = model {
                backdrop.show_assembly(renderer, draft, model, options())?;
            }
            Ok(())
        });
        if let Err(error) = result {
            if !new {
                self.garage_backdrop = Some(backdrop);
                return Err(error);
            }
            backdrop.close(renderer);
            renderer.set_colour_treatment(self.colour_treatment.as_ref(), self.gain_map.as_ref());
            self.update_sky(renderer);
            self.refresh_effects(renderer);
            return Err(error);
        }
        backdrop.show_camera(camera);
        self.garage_backdrop = Some(backdrop);
        Ok(())
    }

    /// Refreshes what is in the window: the shop, or the world.
    pub(in crate::scenes::world) fn refresh_shown(&mut self, renderer: &mut dyn RenderBackend) {
        if let Some(backdrop) = &mut self.garage_backdrop {
            return backdrop.refresh_effects(renderer);
        }
        self.select_lighting(renderer);
        self.update_car_shading(renderer);
        self.update_shadow_casters(renderer);
        self.update_reflections(renderer);
        self.shadow_feed.cars.invalidate();
        self.expose_photo(renderer);
        self.upload_effects(renderer);
    }

    pub(in crate::scenes::world) fn update_garage_backdrop(
        &mut self,
        renderer: &mut dyn RenderBackend,
        selection: &Selection,
    ) -> Result<()> {
        let Some(backdrop) = &mut self.garage_backdrop else { return Ok(()) };
        // A step that changes no part and no colour (a HUD colour, a performance part) shows the car it shows already.
        if backdrop.shows_assembly(selection) {
            return Ok(());
        }
        let previews = self.career.garage.as_ref().map(|session| &session.previews);
        let model = load_model(&self.dir, selection, previews)?;
        let _trace = blackbox_trace::scope("Garage showroom: car upload");
        backdrop.show_assembly(renderer, selection, model, options())
    }

    pub(in crate::scenes::world) fn close_garage_backdrop(&mut self, renderer: &mut dyn RenderBackend) {
        let Some(mut backdrop) = self.garage_backdrop.take() else { return };
        backdrop.close(renderer);
        self.reflection_last = None;
        renderer.set_colour_treatment(self.colour_treatment.as_ref(), self.gain_map.as_ref());
        self.update_sky(renderer);
        self.refresh_effects(renderer);
    }
}

fn options() -> LoadOptions {
    LoadOptions { lod: 'A', all_parts: false, preset: None }
}

fn load_model(
    dir: &game_install::GameDir,
    selection: &Selection,
    previews: Option<&PreviewCache>,
) -> Result<nfsmw_data::car::CarModel> {
    let _trace = blackbox_trace::scope("Garage showroom: car rebuild");
    let mut model = match previews {
        Some(previews) => previews.load(dir, &selection.car, &options(), &selection.parts)?,
        None => nfsmw_data::car::load_customized(dir, &selection.car, &options(), &selection.parts)?,
    };
    if let Some(color) = selection.color {
        model.set_body_color(color)?;
    }
    Ok(model)
}
