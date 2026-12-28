//! Loading the car models the traffic manager asks for. The cars are read on the loader's worker thread
//! (`model_loader.rs`). Here the physics is made from them, and the rigs are uploaded, a few a frame.

use std::rc::Rc;

use blackbox_gfx::RenderBackend;
use nfsmw_data::car::CarModel;
use nfsmw_data::car::cop_lights::CopLightFx;
use nfsmw_data::car::physics::CarPhysics;
use nfsmw_data::pursuit::ai_vehicle;

use super::cop_lights::CopLightSet;
use super::model_loader::{
    CarParts, CopExtrasLoad, CopLoad, Done, Job, Loaded, Lookup, ModelLoader, Request, RoadblockModels, StagedCop,
    TrafficLoad,
};
use super::{CopCar, CopModel, ModelRequest, TrafficModel};
use crate::scenes::world::drive::CarRig;
use crate::scenes::world::{WorldScene, sun};

/// The models a frame installs while they arrive in the background.
const INSTALLS_PER_FRAME: usize = 2;
/// Once a frame's installs took this long, the next waits for the next frame. A model's upload grows with its size,
/// and a mod's detailed car can take tens of milliseconds on its own; two of them in one frame were a visible hitch.
/// Only when a model is installed changes (a frame later), as it already varies with the loader thread's reading.
const INSTALL_BUDGET: std::time::Duration = std::time::Duration::from_millis(4);
const NO_ROADS: &str = "this track has no road network";

#[cfg(test)]
mod installed_tests;
#[cfg(test)]
mod shading_tests;

/// The car folders to try for the `pvehicle` `vehicle`, best first: its own name, that name without the `traf`
/// prefix (`traftaxi` is the folder `TAXI`), then the records it inherits from that are folders themselves
/// (`semib` has no model of its own and uses the tractor's, `SEMI`). `cars` are the folders of the install and
/// `lineage` the vehicle and its ancestors.
pub(super) fn folders(cars: &[String], vehicle: &str, lineage: &[String]) -> Vec<String> {
    let upper = vehicle.to_ascii_uppercase();
    let mut found = vec![upper.clone()];
    if let Some(rest) = upper.strip_prefix("TRAF") {
        found.push(rest.to_owned());
    }
    for ancestor in lineage.iter().skip(1) {
        let name = ancestor.to_ascii_uppercase();
        if cars.contains(&name) && !found.contains(&name) {
            found.push(name);
        }
    }
    found
}

/// Installed class IDs; missing fields remain explicitly unavailable.
fn audio_profile(db: &blackbox_attrib::Database, vehicle: &str) -> crate::audio::traffic::TrafficProfile {
    // A mod traffic car has no record of its own: its class names the game's traffic car whose horn, engine and drive-by
    // sounds it uses (`car::mods::TrafficClass::sound_record`). Nothing else is taken from that record.
    let collection = db.collection("pvehicle", &vehicle.to_ascii_lowercase()).or_else(|| {
        let unit = nfsmw_data::car::mods::traffic_unit(vehicle)?;
        db.collection("pvehicle", unit.class.sound_record())
    });
    crate::audio::traffic::TrafficProfile {
        horn: collection.as_ref().and_then(|c| c.get_u32("HornType")),
        engine: collection.as_ref().and_then(|c| c.get_u32("TrafficEngType")),
        whoosh: collection.as_ref().and_then(|c| c.get_u32("WooshType")),
    }
}

/// Whether a load a command asks for must finish before the command returns: the scene is in the warm-up of a
/// screenshot run (`traffic warmup`), which has to see the same cars on the same frame every time.
fn warming_up(scene: &WorldScene) -> bool {
    scene.traffic.as_ref().is_some_and(|t| !t.settled())
}

/// The lookup of `vehicle`'s car folders: its name and its lineage on the scene's physics data.
fn lookup(scene: &WorldScene, vehicle: &str) -> Lookup {
    let car_type = vehicle.split(':').next().unwrap_or(vehicle);
    Lookup { vehicle: vehicle.to_owned(), lineage: scene.physics.lineage(car_type) }
}

/// Asks the loader for `request`. The first request makes the loader.
fn ask(scene: &mut WorldScene, request: Request, job: Job) {
    let Some(traffic) = scene.traffic.as_mut() else { return };
    if traffic.model_loader.is_none() {
        traffic.model_loader = Some(ModelLoader::new(scene.dir.clone()));
    }
    if let Some(loader) = traffic.model_loader.as_mut() {
        loader.submit(request, job);
    }
}

/// The job for a traffic car: its model, and the model of the trailer it pulls when it is a semi tractor.
fn traffic_job(scene: &WorldScene, vehicle: &str) -> Job {
    let vehicle_name = super::asked::unpainted(vehicle);
    let trailer = match super::super::racer_appearance::variant(vehicle) {
        Some(_) => None,
        None => scene.physics.trailer_of(vehicle_name).map(|name| lookup(scene, &name)),
    };
    Job::Traffic { vehicle: lookup(scene, vehicle), trailer }
}

/// Asks for the models the manager is waiting for (when `submit`: the scene's residency is complete), and installs the
/// ones that arrived. A frame installs at most `INSTALLS_PER_FRAME`. A `blocking` frame waits for every model that is
/// pending, so a warm-up run sees the same cars on the same frame each time.
pub(in crate::scenes::world) fn load_requested(
    scene: &mut WorldScene,
    renderer: &mut dyn RenderBackend,
    submit: bool,
    blocking: bool,
) {
    let requests = match scene.traffic.as_mut() {
        Some(traffic) if submit => traffic.take_model_requests(),
        _ => Vec::new(),
    };
    for request in requests {
        match request {
            ModelRequest::Traffic(vehicle) => {
                let job = traffic_job(scene, &vehicle);
                ask(scene, Request::Traffic(vehicle), job);
            }
            ModelRequest::Patrol(name) => {
                let job = Job::Cop(lookup(scene, &name));
                ask(scene, Request::Cop(name), job);
            }
            ModelRequest::Support(name) => {
                // Loaded since it was asked for: a second copy would be installed beside the first.
                if scene.traffic.as_ref().is_some_and(|t| t.has_cop_model(&name)) {
                    continue;
                }
                let job = Job::Cop(lookup(scene, &name));
                ask(scene, Request::Cop(name), job);
            }
        }
    }
    // The props of the roadblocks load once, when the first chase wants them.
    if scene.traffic.as_ref().is_some_and(|t| t.wants_roadblock_models()) {
        ask(scene, Request::RoadblockProps, Job::RoadblockProps);
        if let Some(traffic) = scene.traffic.as_mut() {
            traffic.roadblock_models_asked();
        }
    }
    pump(scene, renderer, blocking);
}

/// Loads the cop cars `names` that are not loaded yet. A cop car that is not loaded yet is not spawned (`spawn_cop_at`),
/// so a wave started now fills in as its cars arrive. In a warm-up this waits for them and reports the ones that did not
/// load.
pub(super) fn load_cop_models(
    scene: &mut WorldScene,
    renderer: &mut dyn RenderBackend,
    names: &[String],
) -> Result<(), String> {
    if scene.traffic.is_none() {
        return Err(NO_ROADS.to_owned());
    }
    for name in names {
        if scene.traffic.as_ref().is_some_and(|t| t.has_cop_model(name)) {
            continue;
        }
        let job = Job::Cop(lookup(scene, name));
        ask(scene, Request::Cop(name.clone()), job);
    }
    if !warming_up(scene) {
        return Ok(());
    }
    pump(scene, renderer, true);
    let missing = names.iter().find(|name| !scene.traffic.as_ref().is_some_and(|t| t.has_cop_model(name)));
    match missing {
        Some(name) => Err(format!("{name} did not load")),
        None => Ok(()),
    }
}

/// Loads the police helicopter's rig, once per track. The helicopter is not a car: its `pvehicle` record has no chassis,
/// tires or brakes (`docs/specs/ai-helicopter.md` section 1), so only the model is loaded, with no `CarPhysics`.
pub(super) fn load_helicopter_model(scene: &mut WorldScene, renderer: &mut dyn RenderBackend) -> Result<(), String> {
    let Some(traffic) = scene.traffic.as_ref() else { return Err(NO_ROADS.to_owned()) };
    if traffic.has_helicopter_rig() {
        return Ok(());
    }
    ask(scene, Request::Helicopter, Job::Helicopter);
    if !warming_up(scene) {
        return Ok(());
    }
    pump(scene, renderer, true);
    if !scene.traffic.as_ref().is_some_and(|t| t.has_helicopter_rig()) {
        return Err("the police helicopter did not load".to_owned());
    }
    Ok(())
}

/// Installs the finished requests: at most `INSTALLS_PER_FRAME`, or all of them when `blocking`.
fn pump(scene: &mut WorldScene, renderer: &mut dyn RenderBackend, blocking: bool) {
    let limit = match blocking {
        true => usize::MAX,
        false => INSTALLS_PER_FRAME,
    };
    let started = std::time::Instant::now();
    for _ in 0..limit {
        if !blocking && started.elapsed() >= INSTALL_BUDGET {
            return;
        }
        let Some(done) = next_done(scene, blocking) else { return };
        handle(scene, renderer, done);
    }
}

fn next_done(scene: &mut WorldScene, blocking: bool) -> Option<Done> {
    scene.traffic.as_mut()?.model_loader.as_mut()?.next(blocking)
}

fn handle(scene: &mut WorldScene, renderer: &mut dyn RenderBackend, done: Done) {
    let Done { request, result } = done;
    match (request, result) {
        (Request::Traffic(vehicle), Ok(Loaded::Traffic(load))) => install_traffic(scene, renderer, &vehicle, *load),
        (Request::Traffic(vehicle), Err(error)) => fail(scene, &vehicle, &error),
        (Request::Cop(name), Ok(Loaded::Cop(load))) => cop_arrived(scene, &name, *load),
        (Request::Cop(name), Ok(Loaded::CopExtras(load))) => install_cop(scene, renderer, &name, *load),
        (Request::Cop(name), Err(error)) => fail_cop(scene, &name, &error),
        (Request::Helicopter, Ok(Loaded::Helicopter(model))) => install_helicopter(scene, renderer, *model),
        (Request::Helicopter, Err(error)) => log::warn!("the police helicopter has no model: {error}"),
        (Request::RoadblockProps, Ok(Loaded::RoadblockProps(models))) => {
            install_roadblock_props(scene, renderer, *models)
        }
        (Request::RoadblockProps, Err(error)) => {
            log::warn!("the roadblock props have no models: {error}");
            if let Some(traffic) = scene.traffic.as_mut() {
                traffic.roadblock_models_failed();
            }
        }
        _ => log::warn!("model loader: a result that does not match its request"),
    }
}

/// A model that did not load: its cars are not spawned (`TrafficWorld::model_failed`).
fn fail(scene: &mut WorldScene, vehicle: &str, error: &str) {
    log::warn!("traffic: {vehicle}: {error}");
    if let Some(traffic) = scene.traffic.as_mut() {
        traffic.model_failed(vehicle);
    }
}

/// A cop model that did not load: as `fail`, and a chase that is running drops the wave's entries of it, so the wave does
/// not wait on a model that cannot load (what `begin_pursuit` does for the models that fail at the start).
fn fail_cop(scene: &mut WorldScene, name: &str, error: &str) {
    fail(scene, name, error);
    if let Some(traffic) = scene.traffic.as_mut() {
        traffic.cop_model_failed(name);
    }
}

fn install_traffic(scene: &mut WorldScene, renderer: &mut dyn RenderBackend, vehicle: &str, load: TrafficLoad) {
    let started = std::time::Instant::now();
    let model = {
        let _trace = blackbox_trace::scope("World: install traffic model");
        traffic_model(scene, renderer, vehicle, load)
    };
    let ms = started.elapsed().as_secs_f64() * 1000.0;
    blackbox_trace::global().note("Traffic model installed", &format!("{vehicle}: {ms:.1} ms"));
    match model {
        Ok(model) => {
            log::info!("traffic: loaded {vehicle}");
            if let Some(traffic) = scene.traffic.as_mut() {
                traffic.add_model(model);
            }
        }
        Err(error) => fail(scene, vehicle, &error),
    }
}

/// The traffic model of `vehicle` with the trailer it pulls. Both cars' physics are made before either rig is uploaded.
fn traffic_model(
    scene: &mut WorldScene,
    renderer: &mut dyn RenderBackend,
    vehicle: &str,
    load: TrafficLoad,
) -> Result<TrafficModel, String> {
    let TrafficLoad { body, trailer } = load;
    let physics = blackbox_trace::scope("Car install: physics");
    let body = car_parts(scene, vehicle, body)?;
    let trailer = trailer
        .map(|(name, model)| car_parts(scene, &name, model).map_err(|e| format!("its trailer {name}: {e}")))
        .transpose()?;
    drop(physics);
    let mut model = upload(scene, renderer, body);
    model.trailer = trailer.map(|parts| Box::new(upload(scene, renderer, parts)));
    Ok(model)
}

/// The first trip of a cop car is in: its physics and light effect are made here, and its second trip goes out.
fn cop_arrived(scene: &mut WorldScene, name: &str, load: CopLoad) {
    if scene.traffic.as_ref().is_none_or(|traffic| traffic.has_cop_model(name)) {
        return;
    }
    match cop_job(scene, name, load) {
        Ok(job) => ask(scene, Request::Cop(name.to_owned()), job),
        Err(error) => fail_cop(scene, name, &error),
    }
}

/// The second trip of a cop car: its performance is measured for its type, and its light textures are read, by
/// the hashes its light effect names.
fn cop_job(scene: &mut WorldScene, name: &str, load: CopLoad) -> Result<Job, String> {
    let CopLoad { folder, model } = load;
    log::debug!("cop car {name}: using geometry from {folder}");
    let car_type = requested_type(scene, name, &model);
    let physics =
        scene.physics.car(&car_type).or_else(|_| scene.physics_of(&model)).map_err(|e| format!("{name}: {e:#}"))?;
    let ai = ai_vehicle(scene.physics.database(), &car_type);
    let light_fx = CopLightFx::read(scene.physics.database(), &model);
    let hashes: Vec<u32> = light_fx
        .as_ref()
        .map_or_else(Vec::new, |fx| fx.lanes.iter().flat_map(|lane| lane.emitters.iter().map(|e| e.texture)).collect());
    let car = parts(scene, name.to_ascii_uppercase(), &car_type, model, physics);
    Ok(Job::CopExtras { car_type, hashes, staged: Box::new(StagedCop { car, ai, light_fx }) })
}

/// The `pvehicle` a cop request names. A borrowed folder (COPSUVPATROL drawn from COPSUV's) lends only its geometry:
/// physics, `aivehicle` and audio stay the requested vehicle's. A request with no record (a mod car) keeps the folder's.
fn requested_type(scene: &WorldScene, name: &str, model: &CarModel) -> String {
    if scene.physics.database().collection("pvehicle", &name.to_ascii_lowercase()).is_some() {
        return name.to_owned();
    }
    model.car_type.clone().unwrap_or_else(|| name.to_owned())
}

fn install_cop(scene: &mut WorldScene, renderer: &mut dyn RenderBackend, name: &str, load: CopExtrasLoad) {
    // A borrowed geometry folder is not the requested vehicle's identity. Reject stale
    // results before uploading: dropping a second rig does not release its GPU handles.
    if scene.traffic.as_ref().is_none_or(|traffic| traffic.has_cop_model(name)) {
        return;
    }
    let CopExtrasLoad { staged, performance, textures } = load;
    let StagedCop { car, ai, light_fx } = staged;
    log::info!(
        "cop car {}: top speed {:.0} m/s, grip {:.2} to {:.2}, AI limit {:.0} km/h x{} x{}",
        car.name,
        performance.top_speed,
        performance.start_grip,
        performance.end_grip,
        ai.max_speed_kmh,
        ai.top_speed_multiplier,
        ai.acceleration_multiplier
    );
    let cop_lights = light_fx.and_then(|fx| CopLightSet::build(renderer, &fx, &textures));
    let model = upload(scene, renderer, car);
    let Some(traffic) = scene.traffic.as_mut() else { return };
    traffic.add_cop_model(CopModel { model: TrafficModel { cop_lights, ..model }, car: CopCar { performance, ai } });
}

fn install_helicopter(scene: &mut WorldScene, renderer: &mut dyn RenderBackend, model: CarModel) {
    let rig = Rc::new(CarRig::upload_traffic(renderer, scene.car_keys.next(), model, scene.car_shading, sun::to_sun()));
    if let Some(traffic) = scene.traffic.as_mut() {
        traffic.set_helicopter_rig(rig);
    }
}

/// The roadblock's spike strip and sawhorse are uploaded as rigs, drawn at the poses of the roadblocks.
fn install_roadblock_props(scene: &mut WorldScene, renderer: &mut dyn RenderBackend, models: RoadblockModels) {
    let rig = |scene: &WorldScene, renderer: &mut dyn RenderBackend, model: CarModel| {
        Rc::new(CarRig::upload_traffic(renderer, scene.car_keys.next(), model, scene.car_shading, sun::to_sun()))
    };
    let spike = rig(scene, renderer, models.spike);
    let sawhorse = rig(scene, renderer, models.sawhorse);
    if let Some(traffic) = scene.traffic.as_mut() {
        traffic.set_roadblock_models(spike, sawhorse);
    }
    take_shared_props(scene);
}

/// Takes the parts of the sawhorse and the mesh of the spike strip from the shared scenery: when their rigs are in, and again when a
/// mod's models change it (`residency/shared_models.rs`).
pub(in crate::scenes::world) fn take_shared_props(scene: &mut WorldScene) {
    let parts = scene.residency.fragment_parts(crate::scenes::world::ai::roadblock::props::SAWHORSE_MODEL);
    let spike_mesh = scene.residency.shared_mesh(crate::scenes::world::ai::roadblock::props::SPIKE_MODEL);
    if spike_mesh.is_none() || parts.is_none() {
        log::warn!(
            "roadblock props: the shared scenery lacks the spike strip ({}) or the sawhorse ({}); drawn from their rigs",
            spike_mesh.is_some(),
            parts.is_some()
        );
    }
    if let Some(traffic) = scene.traffic.as_mut() {
        traffic.set_sawhorse_parts(parts);
        traffic.set_spike_mesh(spike_mesh);
    }
}

/// The physics of a traffic car, which the scene's physics data makes (its `pvehicle` first, then its model's type).
fn car_parts(scene: &mut WorldScene, vehicle: &str, model: CarModel) -> Result<CarParts, String> {
    let base = super::asked::unpainted(vehicle);
    let base = super::super::racer_appearance::variant(base).map_or(base, |(name, _)| name);
    let car_type = base.split(':').next().unwrap_or(base);
    let package = base
        .split_once(':')
        .map(|(_, preset)| {
            nfsmw_data::car::physics::performance::preset::read(scene.physics.database(), car_type, preset)
        })
        .transpose()
        .map_err(|error| format!("{error:#}"))?
        .flatten();
    let physics = match package {
        Some(package) => scene.physics.car_with_performance(car_type, package),
        None => scene.physics.car(car_type).or_else(|_| scene.physics_of(&model)),
    }
    .map_err(|e| format!("{vehicle} has no physics: {e:#}"))?;
    Ok(parts(scene, vehicle.to_ascii_uppercase(), car_type, model, physics))
}

/// A loaded car with its flags as the installed data gives them for `type_name`.
fn parts(scene: &WorldScene, name: String, type_name: &str, model: CarModel, physics: CarPhysics) -> CarParts {
    CarParts {
        name,
        model,
        physics,
        tractor: scene.physics.is_tractor(type_name),
        audio_profile: audio_profile(scene.physics.database(), type_name),
    }
}

/// The GPU part of loading a car: its rig.
fn upload(scene: &WorldScene, renderer: &mut dyn RenderBackend, car: CarParts) -> TrafficModel {
    let CarParts { name, model, physics, tractor, audio_profile } = car;
    let rig = Rc::new(CarRig::upload_traffic(renderer, scene.car_keys.next(), model, scene.car_shading, sun::to_sun()));
    TrafficModel {
        name,
        rig,
        physics,
        tunings: Default::default(),
        tractor,
        trailer: None,
        cop_lights: None,
        audio_profile,
        keys: scene.car_keys.clone(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn names(list: &[&str]) -> Vec<String> {
        list.iter().map(|s| (*s).to_owned()).collect()
    }

    #[test]
    fn a_traffic_car_tries_its_own_folder_then_the_one_without_the_prefix() {
        let cars = names(&["TAXI", "TRAFTAXI"]);
        assert_eq!(folders(&cars, "traftaxi", &names(&["traftaxi", "street"])), ["TRAFTAXI", "TAXI"]);
    }

    #[test]
    fn a_tractor_variant_uses_the_folder_of_the_tractor_it_inherits_from() {
        let cars = names(&["SEMI", "TRAILERB"]);
        let lineage = names(&["semib", "semi", "tractors", "cars", "default"]);
        assert_eq!(folders(&cars, "semib", &lineage), ["SEMIB", "SEMI"]);
        assert_eq!(folders(&cars, "trailerb", &names(&["trailerb", "trailers", "default"])), ["TRAILERB"]);
    }
}
