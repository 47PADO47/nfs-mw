//! What the driven car wears while a garage shows another one. An auto shop draws its own car in front of a world that stands
//! still, so a step of its lists changes only that car. The driven car is dressed once, when the shop is left or a purchase is
//! made.

use anyhow::{Context, Result, ensure};
use blackbox_gfx::RenderBackend;
use blackbox_vehicle::Tunings;
use blackbox_vehicle::induction::InductionKind;
use nfsmw_data::car::mods as car_mods;
use nfsmw_data::car::physics::CarPhysics;

use super::super::WorldScene;
use crate::garage::Selection;

/// A selection that passed the garage's checks.
pub(super) struct Checked {
    pub tunings: Tunings,
    /// The car's numbers with the selection, when it changes them.
    pub physics: Option<CarPhysics>,
    pub changed_parts: bool,
}

impl WorldScene {
    /// Checks every choice of `selection` and works out the numbers it changes from `from`, the selection it replaces.
    pub(super) fn check_garage_selection(&mut self, selection: &Selection, from: &Selection) -> Result<Checked> {
        self.discover_garage_parts(&selection.car)?;
        selection.exhaust.validate()?;
        self.garage.castrol_unlocked = crate::career::CareerHandle::shared()
            .with_loaded(|career| career.settings.flags.contains(nfsmw_career::settings::Flags::BONUS_CAR_0X34498EB2))
            .unwrap_or(false);
        let entry =
            self.garage.cars.iter().find(|car| car.folder == selection.car).context("car is not in the garage")?;
        ensure!(entry.unavailable.is_none(), "{}", entry.unavailable.as_deref().unwrap_or_default());
        entry.parts.as_ref().context("customization catalog unavailable")?.validate(&selection.parts)?;
        selection.gauges.validate(entry.parts.as_ref().context("customization catalog unavailable")?)?;
        let tunings = selection.tuning.normalized()?;
        let changed_performance = selection.performance != from.performance;
        let changed_parts = selection.parts != from.parts;
        // A part of a car with components can change a number of its physics (a bike's exhaust or brake discs), so its parts count.
        let with_components = car_mods::components::of(&entry.folder).is_some();
        let physics = match changed_performance || selection.car != self.last_car || (with_components && changed_parts)
        {
            true => Some(self.physics.car_with_customization(
                &entry.physics_name,
                selection.performance,
                &selection.parts,
            )?),
            false => None,
        };
        if let Some(physics) = &physics {
            self.garage.gauge_max_rpm = physics.spec.engine.max_rpm;
            self.garage.gauge_has_turbo = physics.spec.induction.kind() != InductionKind::None;
        }
        // The numbers of a selection that changes none of the driven car's are that car's. One that changes none of a selection
        // only the showroom shows keeps the numbers that selection has set.
        if physics.is_none()
            && from == self.garage.worn()
            && let Some(hud) = self.players.lead().and_then(|drive| drive.hud_state())
        {
            self.garage.gauge_max_rpm = hud.max_rpm;
            self.garage.gauge_has_turbo = hud.has_turbo;
        }
        Ok(Checked { tunings, physics, changed_parts })
    }

    /// Whether a preview of `selection` needs only the showroom's car: the world behind it, with the car the player drives,
    /// is neither drawn nor updated.
    pub(super) fn shows_only_the_showroom(&self, selection: &Selection) -> bool {
        self.garage_backdrop.is_some() && !self.players.is_empty() && selection.car == self.last_car
    }

    /// Selects `selection` and shows it on the showroom's car; the driven car keeps what it wears until
    /// [`dress_driven_car`](Self::dress_driven_car). A selection that cannot be shown changes nothing.
    pub(super) fn preview_in_showroom(
        &mut self,
        renderer: &mut dyn RenderBackend,
        selection: &Selection,
    ) -> Result<()> {
        let previous = self.garage.applied.clone();
        let gauges = (self.garage.gauge_max_rpm, self.garage.gauge_has_turbo);
        let shown = self
            .check_garage_selection(selection, &previous)
            .and_then(|_| self.update_garage_backdrop(renderer, selection));
        if let Err(error) = shown {
            (self.garage.gauge_max_rpm, self.garage.gauge_has_turbo) = gauges;
            return Err(error);
        }
        let worn = self.garage.worn.take().unwrap_or(previous);
        self.garage.worn = (worn != *selection).then_some(worn);
        self.garage.applied = selection.clone();
        self.garage.draft = selection.clone();
        Ok(())
    }

    /// Dresses the driven car in the selection shown, if it still wears another.
    pub(super) fn dress_driven_car(&mut self, renderer: &mut dyn RenderBackend) -> Result<()> {
        if self.garage.worn.is_none() {
            return Ok(());
        }
        let _trace = blackbox_trace::scope("Garage: driven car");
        self.apply_garage_selection(renderer, self.garage.applied.clone())
    }
}
