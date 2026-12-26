//! A scene's data, read off the frame thread. [`super::player::NisPlayer::play`] starts the read ([`Loading::start`])
//! and the player polls it each frame ([`Loading::poll`]); the scene starts when it is ready.

use std::sync::Arc;
use std::sync::mpsc::{Receiver, TryRecvError, channel};

use blackbox_chunk::ice::Track;
use blackbox_sequence::Package;
use game_install::GameDir;
use nfsmw_data::car::{CarTables, LightMaterial};
use nfsmw_data::nis::{CameraLibrary, NisBundle};

use super::cars::{self, CarTrack};
use super::characters::Characters;
use super::kind::NisKind;
use super::player::Plan;
use crate::scenes::world::residency::RoutePlace;
use crate::scenes::world::scene_space::Anchor;

/// What the loading thread reads: the scene's bundle, the camera library and the light materials.
pub struct Loaded {
    bundle: NisBundle,
    library: Arc<CameraLibrary>,
    light_materials: Vec<LightMaterial>,
    revs: Option<nfsmw_data::sound::NisRevs>,
    cars: Vec<CarTrack>,
}

/// What a scene starts from.
pub struct Prepared {
    pub plan: Plan,
    pub cars: Vec<CarTrack>,
    pub sequence: Option<Arc<Package>>,
    pub characters: Characters,
    pub revs: Option<nfsmw_data::sound::NisRevs>,
}

/// A scene being read on a named thread, with what the player asked for it.
pub struct Loading {
    /// The scene's name as it was asked for.
    pub name: String,
    marker: Anchor,
    kind: NisKind,
    track: u32,
    receiver: Receiver<Result<Loaded, String>>,
    /// What was read, once [`Loading::look`] saw it, and the map positions the scene's camera starts at.
    arrived: Option<Result<Loaded, String>>,
    places: Vec<RoutePlace>,
}

impl Loading {
    /// Starts reading the scene `scene`. An error when the install has no such scene or no thread can start; a scene
    /// that fails to read is answered by [`Loading::poll`].
    pub fn start(dir: &GameDir, scene: &str, marker: Anchor, kind: NisKind, track: u32) -> Result<Self, String> {
        if !NisBundle::list(dir).iter().any(|name| name.eq_ignore_ascii_case(scene)) {
            return Err(format!("there is no NIS scene named {scene:?} in the install"));
        }
        let (sender, receiver) = channel();
        let (dir, name) = (dir.clone(), scene.to_owned());
        std::thread::Builder::new()
            .name("nis-load".into())
            .spawn(move || {
                // The player may have given up on the scene, so nobody listens any more.
                let _ = sender.send(read(&dir, &name));
            })
            .map_err(|e| format!("no thread to load {scene}: {e}"))?;
        Ok(Self::waiting_for(scene, marker, kind, track, receiver))
    }

    fn waiting_for(
        scene: &str,
        marker: Anchor,
        kind: NisKind,
        track: u32,
        receiver: Receiver<Result<Loaded, String>>,
    ) -> Self {
        Self { name: scene.to_owned(), marker, kind, track, receiver, arrived: None, places: Vec::new() }
    }

    /// The result, once the thread has one: `None` while it reads.
    pub fn poll(&mut self) -> Option<Result<Loaded, String>> {
        self.look();
        self.arrived.take()
    }

    /// Takes over what the thread has read, and works out where the scene's camera starts.
    pub fn look(&mut self) {
        if self.arrived.is_some() {
            return;
        }
        self.arrived = match self.receiver.try_recv() {
            Ok(result) => Some(result),
            Err(TryRecvError::Empty) => None,
            Err(TryRecvError::Disconnected) => Some(Err("the loading thread stopped".into())),
        };
        let Some(Ok(loaded)) = self.arrived.as_ref() else { return };
        self.places = self.plan(loaded).map_or_else(Vec::new, |plan| super::player::first_places(&plan, &loaded.cars));
    }

    /// The map positions of the camera over the scene's first seconds; empty until the scene is read.
    pub fn places(&self) -> &[RoutePlace] {
        &self.places
    }

    /// Whether this reads the scene `scene` with its camera track `track`.
    pub fn is_for(&self, scene: &str, track: u32) -> bool {
        self.name == scene && self.track == track
    }

    /// The scene stands at `marker` and is of `kind` after all: it was read before that was known for certain.
    pub fn place_at(&mut self, marker: Anchor, kind: NisKind) {
        (self.marker, self.kind) = (marker, kind);
    }

    fn plan(&self, loaded: &Loaded) -> Option<Plan> {
        let bundle = &loaded.bundle;
        let camera = camera_track(&loaded.library, &bundle.name, self.track);
        Plan::new(&bundle.name, &bundle.scene, camera, self.marker, self.kind)
    }

    /// Waits for the thread's result (for a headless run: the frame thread never waits).
    pub fn wait(&self) -> Result<Loaded, String> {
        self.receiver.recv().map_err(|_| "the loading thread stopped".to_owned())?
    }

    /// The scene's plan, car tracks, events and characters from what was read. The error names what failed.
    pub fn prepare(&self, loaded: Loaded) -> Result<Prepared, String> {
        let plan =
            self.plan(&loaded).ok_or_else(|| format!("{} has neither a frame window nor a camera track", self.name))?;
        let Loaded { bundle, light_materials, revs, cars, .. } = loaded;
        if plan.camera.is_none() {
            log::info!("NIS {}: no camera set, so a slow orbit plays for the scene", bundle.name);
        }
        Ok(Prepared {
            plan,
            cars,
            sequence: bundle.sequence.clone(),
            characters: Characters::from_bundle(&bundle, &light_materials),
            revs,
        })
    }
}

/// Reads the scene `scene`, the camera library and the light materials from the install.
fn read(dir: &GameDir, scene: &str) -> Result<Loaded, String> {
    let bundle = NisBundle::load(dir, scene).map_err(|e| format!("{e:#}"))?;
    let library = CameraLibrary::load(dir).map_err(|e| format!("{e:#}"))?;
    let canonical = nfsmw_data::sound::nis_row(&bundle.name).map(|row| nfsmw_data::sound::NIS_SCENES[row]);
    let revs = canonical.and_then(|name| {
        let path = format!("SOUND/NISREVDATA/{name}.bin");
        let bytes = dir.resolve(&path).and_then(|_| dir.read(&path).ok())?;
        match nfsmw_data::sound::NisRevs::parse(&bytes) {
            Ok(revs) => Some(revs),
            Err(error) => {
                log::warn!("NIS {name}: {error}; no engine curve");
                None
            }
        }
    });
    let cars = cars::read_tracks(&bundle.anim.banks);
    Ok(Loaded { bundle, library, light_materials: light_materials(dir), revs, cars })
}

/// The light materials the characters' shading groups name (`nis-player-2.md` section 9.6): the car tables' own, which
/// are read once per session. Without them the characters are lit with the neutral ramp.
fn light_materials(dir: &GameDir) -> Vec<LightMaterial> {
    match CarTables::load(dir) {
        Ok(tables) => tables.light_materials.clone(),
        Err(error) => {
            log::warn!("NIS characters: no light materials ({error:#}); they are lit without them");
            Vec::new()
        }
    }
}

/// The camera of a scene: its track `track`, or track 0 when its set has no such track. `None` when the scene has no
/// camera set at all.
fn camera_track(library: &CameraLibrary, scene: &str, track: u32) -> Option<Track> {
    match library.track(scene, track as usize) {
        Some(found) => Some(found.clone()),
        None if track == 0 => None,
        None => {
            log::warn!("NIS {scene}: no camera track {track}; using track 0");
            library.track(scene, 0).cloned()
        }
    }
}

#[cfg(test)]
impl Loading {
    /// A load that the test answers through the returned sender.
    pub fn for_test(scene: &str) -> (Self, std::sync::mpsc::Sender<Result<Loaded, String>>) {
        let (sender, receiver) = channel();
        let marker = Anchor::facing(glam::Vec3::ZERO, 0);
        (Self::waiting_for(scene, marker, NisKind::Intro, 0, receiver), sender)
    }
}
