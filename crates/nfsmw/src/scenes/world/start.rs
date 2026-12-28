//! Getting into a car: its physics, its effects and the settings the effects follow.

use anyhow::{Context, Result};
use blackbox_gfx::RenderBackend;
use game_install::GameDir;
use nfsmw_data::car::physics::performance::{PerformancePackage, preset};
use nfsmw_data::car::physics::{CarPhysics, PhysicsData};
use nfsmw_data::car::{CarModel, PresetRide};

use super::drive::{CarRig, Drive, DriveScript, SpawnRequest};
use super::{DriveOptions, View, WorldScene, keys, sun};

/// What a preset ride's own vehicle record gives its driver. Its body may be another car's.
pub(super) struct PresetEquipment {
    vehicle: String,
    pub(super) package: PerformancePackage,
    physics: CarPhysics,
}

impl PresetEquipment {
    pub(super) fn read(physics: &mut PhysicsData, ride: &PresetRide) -> Result<Self> {
        let vehicle = preset::vehicle_name(physics.database(), ride).to_owned();
        let package = preset::read(physics.database(), &vehicle, &ride.preset_name)?.unwrap_or_default();
        let physics = physics.car_with_performance(&vehicle, package)?;
        Ok(Self { vehicle, package, physics })
    }

    pub(super) fn fit(self, drive: &mut Drive) {
        drive.set_performance(self.physics, self.package);
        drive.sound_car = Some(self.vehicle);
    }
}

/// A car waiting for the renderer to exist.
pub(super) struct PendingCar {
    pub(super) name: String,
    model: CarModel,
    /// The preset ride the car was built as.
    preset: Option<String>,
    script: Option<DriveScript>,
}

impl PendingCar {
    /// The player's car for `--drive` (`CAR` or `CAR:PRESET`): its model and its driving script.
    pub(super) fn load(dir: &GameDir, options: DriveOptions) -> Result<Self> {
        let (name, model) = super::car_loader::load_named_car(dir, &options.car)?;
        let script = options.script.as_deref().map(DriveScript::parse).transpose().map_err(anyhow::Error::msg)?;
        let preset = options.car.split_once(':').map(|(_, preset)| preset.to_owned());
        Ok(Self { name, model, preset, script })
    }
}

impl WorldScene {
    /// Puts the player in the car the world was opened with.
    pub(super) fn start_pending(&mut self, renderer: &mut dyn RenderBackend, car: PendingCar) -> Result<()> {
        self.start_driving(renderer, car.name, car.model, car.script)?;
        // The career restores the setup of its own car.
        if self.career.handle.is_active() {
            return Ok(());
        }
        let Some(preset) = car.preset else { return Ok(()) };
        self.equip_preset(&preset)?;
        self.drive_preset = Some(preset);
        Ok(())
    }

    #[cfg(test)]
    pub(crate) fn lead_performance(&self) -> Option<PerformancePackage> {
        self.players.lead().map(|drive| drive.performance)
    }

    /// The driven car's engine, upgrades and sound are those of the preset ride it was built as.
    fn equip_preset(&mut self, name: &str) -> Result<()> {
        let tables = nfsmw_data::car::CarTables::load(&self.dir)?;
        let Some(ride) = tables.preset(name) else { return Ok(()) };
        let equipment = PresetEquipment::read(&mut self.physics, ride)?;
        self.garage.applied.performance = equipment.package;
        self.garage.draft.performance = equipment.package;
        if let Some(drive) = self.players.lead_mut() {
            equipment.fit(drive);
        }
        Ok(())
    }

    /// The physics of the car `model` was assembled as.
    pub(super) fn physics_of(&mut self, model: &CarModel) -> Result<CarPhysics> {
        let type_name = model.car_type.as_deref().context("this car is not in the car tables, so it has no physics")?;
        self.physics.car(type_name)
    }

    /// Start (or restart) driving `model` from the camera's place.
    pub(super) fn start_driving(
        &mut self,
        renderer: &mut dyn RenderBackend,
        name: String,
        model: CarModel,
        script: Option<DriveScript>,
    ) -> Result<()> {
        self.start_driving_setup(renderer, name, model, script, true)
    }

    /// Explicit garage requests already contain the complete requested setup.
    pub(super) fn start_driving_setup(
        &mut self,
        renderer: &mut dyn RenderBackend,
        name: String,
        model: CarModel,
        script: Option<DriveScript>,
        restore_saved: bool,
    ) -> Result<()> {
        let physics = self.physics_of(&model)?;
        self.discover_garage_parts(&name)?;
        let visuals = nfsmw_data::vehicle_effects::VisualEffectsData::read(
            self.physics.database(),
            model.car_type.as_deref().unwrap_or(&name),
        );
        self.camera_environment.views = nfsmw_data::camera::load_car(self.physics.database(), &name)
            .or_else(|| nfsmw_data::camera::load(self.physics.database()))
            .map(|views| bike_views(&name, views));
        self.original_camera.reset();
        self.original_player_step = None;
        // The cops name the car by the base paint it was built with (`speech_look.rs`).
        let paint = model.paint.as_ref().map(|paint| blackbox_hash::bstring_hash(&paint.name));
        self.speech_look.borrow_mut().set_built_paint(paint);
        let rig = CarRig::upload(renderer, keys::PLAYER_CAR, model, self.car_shading, sun::to_sun());
        let [x, y] = self.focus();
        match self.players.lead_mut() {
            Some(drive) => {
                drive.set_car(renderer, name.clone(), rig, physics, visuals);
                drive.respawn_near([x, y], None);
            }
            None => {
                let request = SpawnRequest {
                    near: [self.camera.position.x, self.camera.position.y],
                    heading: None,
                    exact: None,
                    strict: false,
                };
                self.players.set_lead(Drive::new(name.clone(), rig, physics, request, script, visuals));
            }
        }
        // A rap sheet jump asked for before the car existed puts it on its marker now (`start_at_point`); the loading
        // screen covers it, so it takes no fade.
        if let Some(point) = self.career.pending_jump.take() {
            self.move_to_point(point);
        }
        self.drive_preset = None;
        self.last_car = name;
        if let Some(traffic) = self.traffic.as_mut() {
            traffic.reset_primary_target_road(super::players::LEAD.0);
        }
        self.garage.worn = None;
        self.garage.applied =
            crate::garage::Selection { car: self.last_car.clone(), color: None, ..Default::default() };
        self.garage.draft = self.garage.applied.clone();
        if let Some(car) = self.garage.selected() {
            self.garage.category = car.category;
        }
        let car_trails = self.car_trails();
        if let Some(drive) = self.players.lead_mut() {
            drive.effects.set_enabled(self.tire_effects[0], self.tire_effects[1]);
            drive.effects.set_quality(self.smoke_quality);
            drive.effects.set_variant(self.tire_smoke_variant.clone());
            drive.effects.set_marks_variant(self.skid_marks_variant.clone());
            drive.vehicle_effects.set_enabled(self.vehicle_effects[0], car_trails);
            drive.vehicle_effects.set_style(self.spark_style);
            drive.flames.set_enabled(self.exhaust_flames);
        }
        self.view = View::Chase;
        if restore_saved
            && self.career.garage.is_none()
            && self.driving_current_career_car()
            && let Err(error) = self.restore_career_garage(renderer)
        {
            self.garage.message = Some(Err(format!("Saved customization could not be restored: {error:#}")));
            log::warn!("saved customization could not be restored: {error:#}");
        }
        Ok(())
    }
}

/// The original camera's views for the car `name`: a bike's are made from its camera set (`viewer/camera/bike.rs`), a car's are
/// the ones the data gives.
fn bike_views(name: &str, views: nfsmw_data::camera::Views) -> nfsmw_data::camera::Views {
    let (Some(rig), Some(spec)) = (nfsmw_data::car::mods::bike_camera::of(name), nfsmw_data::car::mods::bike::of(name))
    else {
        return views;
    };
    // The original camera's anchor is the bike's centre of gravity.
    crate::viewer::camera::bike::views(&rig, spec.chassis.cg_height, &views)
}
