//! Normal garage preview lifetime, separate from the developer overlay.
use anyhow::{Context, Result, ensure};
use blackbox_gfx::RenderBackend;
use nfsmw_data::car::PreviewCache;

use super::WorldScene;
use crate::garage::Selection;

#[derive(Clone)]
pub(in crate::scenes::world) struct ShopSession {
    pub baseline: Selection,
    pub handle: Option<u32>,
    pub yaw: f32,
    /// The rebuilds of the session's previews share their vinyl layer; it is freed with the session.
    pub previews: PreviewCache,
}

impl ShopSession {
    pub(in crate::scenes::world) fn new(baseline: Selection, handle: Option<u32>) -> Self {
        Self { baseline, handle, yaw: 2.4, previews: PreviewCache::default() }
    }
}

impl WorldScene {
    pub(in crate::scenes::world) fn begin_garage_session(&mut self, renderer: &mut dyn RenderBackend) -> Result<()> {
        ensure!(self.career.garage.is_none(), "A garage session is already open");
        ensure!(!self.players.is_empty(), "Get into a car before opening the garage");
        self.restore_career_garage(renderer)?;
        if !self.career.handle.is_active()
            && let Some(id) = self.garage.custom_slot.clone()
        {
            let slot = crate::garage::my_cars::slots()?
                .into_iter()
                .find(|slot| slot.id == id)
                .context("The driven custom car slot was deleted")?;
            let folder = crate::garage::my_cars::folder(&slot, &self.garage)
                .context("The saved custom car is not installed")?
                .to_owned();
            self.discover_garage_parts(&folder)?;
            let saved = crate::garage::my_cars::load(&self.dir, &self.garage, &id, &folder)?;
            self.apply_garage_selection(renderer, saved)?;
        }
        let handle = self
            .career
            .handle
            .with(|career| -> Result<u32> {
                // Bin entry grants the awards (`Career::award_bins`). A career saved before that rule was kept may lack
                // some: they are raised here without NEW marks, which only bin entry sets.
                let stage = career.stage();
                for unlock in nfsmw_data::car::shop_unlocks::load(&self.dir)?
                    .iter()
                    .filter(|unlock| (stage..=16).contains(&unlock.bin))
                {
                    let at = unlock.entity as usize * 8;
                    if at + 6 >= career.settings.shop_unlocks.len() {
                        continue;
                    }
                    for offset in [0, 4] {
                        let current = career.settings.shop_unlocks[at + offset] as i8;
                        if unlock.level > current {
                            career.settings.shop_unlocks[at + offset] = unlock.level as u8;
                        }
                    }
                }
                let handle = career.settings.car_handle;
                let car = career.stable.car_by_handle(handle).context("The current career car is unavailable")?;
                ensure!(car.is_owned(), "Only an owned career car can enter this shop");
                let entry = self
                    .garage
                    .cars
                    .iter()
                    .find(|car| car.folder == self.last_car)
                    .context("Driven car is unavailable")?;
                ensure!(
                    car.vehicle_key == blackbox_attrib::vlt_hash(&entry.physics_name.to_ascii_lowercase()),
                    "The driven car is not the current owned career car"
                );
                Ok(handle)
            })
            .transpose()?;
        self.garage.pricing = handle.map(|_| crate::garage::pricing::Pricing::load(&self.dir)).transpose()?;
        // The rider's gear is the profile's, not the car's: what the player wears now is what the cart is measured against.
        crate::garage::rider_gear::reload();
        self.garage.applied.gear = crate::garage::rider_gear::kept();
        self.career.garage = Some(ShopSession::new(self.garage.applied.clone(), handle));
        self.garage.reset_draft();
        self.garage.shop = handle.is_some();
        self.garage.lock_car = true;
        self.garage.backroom = false;
        self.refresh_garage_quote(&self.garage.applied.clone());
        Ok(())
    }

    pub(in crate::scenes::world) fn preview_garage_session(
        &mut self,
        renderer: &mut dyn RenderBackend,
        selection: Selection,
    ) -> Result<()> {
        let session = self.career.garage.as_ref().context("No garage session is open")?;
        ensure!(selection.car == session.baseline.car, "This shop customizes the current car");
        let shop = session.handle.is_some();
        match self.shows_only_the_showroom(&selection) {
            true => {
                let _trace = blackbox_trace::scope("Garage preview: showroom car");
                self.preview_in_showroom(renderer, &selection)?;
            }
            false => {
                let _trace = blackbox_trace::scope("Garage preview: driven car");
                self.apply_garage_selection(renderer, selection.clone())?;
                self.update_garage_backdrop(renderer, &selection)?;
            }
        }
        // The rider on the bike in the shop wears what the cart holds (his gear is not the car's, so the scene does not read it).
        if shop {
            crate::garage::rider_gear::set_preview(Some(selection.gear.clone()));
        }
        let _trace = blackbox_trace::scope("Garage preview: quote");
        self.refresh_garage_quote(&selection);
        Ok(())
    }

    pub(in crate::scenes::world) fn cancel_garage_session(&mut self, renderer: &mut dyn RenderBackend) -> Result<()> {
        let Some(session) = self.career.garage.as_ref().cloned() else { return Ok(()) };
        // The driven car still wears the baseline when only the showroom's car showed the previews; nothing is rebuilt then.
        // Keep the session alive through restoration, so rollback cannot cool or save the car.
        self.apply_garage_selection(renderer, session.baseline)?;
        crate::garage::rider_gear::set_preview(None);
        self.career.garage = None;
        self.garage.shop = false;
        self.garage.lock_car = false;
        Ok(())
    }
}
