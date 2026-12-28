//! Initial metadata is loaded separately so the native My Cars list can open before its preview finishes.

use super::*;

pub(super) fn load(dir: &GameDir) -> Result<Loaded> {
    let physics = Arc::new(PhysicsData::load(dir)?);
    let mut model = crate::scenes::world::garage_catalog(dir, &physics)?;
    model.cars.retain(|car| car.category == crate::garage::Category::Racing);
    ensure!(!model.cars.is_empty(), "No installed racing cars are available");
    let inventory = customization::Inventory::shared(dir)?;
    // Warm the shared reader off-thread; preview validation retains its existing error reporting.
    let _ = nfsmw_data::car::shop_unlocks::load(dir);
    unlocks::gate_cars(dir, &mut model);
    model.custom_slots_enabled = true;
    slots::read_slots(&mut model)?;
    model.reset_draft();
    model.applied = model.draft.clone();
    Ok(Loaded { model, physics, inventory })
}

impl GarageScene {
    pub(super) fn settle(&mut self, renderer: &mut dyn RenderBackend) -> Result<()> {
        if self.worker.as_ref().is_none_or(|worker| !worker.is_finished()) {
            return Ok(());
        }
        let loaded = self.worker.take().unwrap().join().map_err(|_| anyhow::anyhow!("Garage loader panicked"))??;
        self.model = loaded.model;
        self.physics = Some(loaded.physics);
        self.inventory = Some(loaded.inventory);
        self.baseline = self.model.draft.clone();
        let Some((id, _)) = self.model.custom_slots.first().cloned() else {
            self.clear_preview();
            return Ok(());
        };
        self.select_slot(renderer, &id)
    }
}
