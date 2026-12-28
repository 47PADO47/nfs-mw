//! The maps of a world with NFS: Carbon's city joined to Rockport (`docs/specs/carbon-map.md`). They are drawn when the
//! world opens, on a worker thread: Rockport's picture in its place, Palmont's roads from Carbon's own drawing of them, and
//! the road between the cities from the joined network, all in the look of Rockport's picture. The minimap shows them from
//! before the exit on, the world map always.
//!
//! Nothing is made when the city is not joined: the maps are then the game's alone.
//!
//! - [`layout`]: where the pictures lie and which one the minimap shows.
//! - `drawing`: the colour of each place; `land` and `shores` the ground and the coast, `home` Rockport's picture, `look` its
//!   colours, `raster` the roads of the network, `field` numbers over the ground.
//! - `build`: the textures.

mod build;
mod drawing;
mod field;
mod home;
mod land;
pub mod layout;
mod look;
mod raster;
mod shores;

use std::sync::mpsc::{Receiver, TryRecvError, channel};
use std::sync::{Arc, Mutex, OnceLock, RwLock};

use blackbox_feng::fe_hash_upper;
use blackbox_minimap::Calibration;
use nfsmw_career::regions::MapVariant;

pub use build::{STEM, world_name};
use layout::Square;

use super::minimap::MinimapBinding;
use super::{HudState, MapRoadsHandle};
use crate::ui::UiAssets;

/// The pictures of the joined world in the UI assets now.
#[derive(Debug, Clone, PartialEq)]
pub struct JoinedMap {
    pub rockport: Calibration,
    /// The extra minimap picture: [`STEM`] tiles.
    pub extra: Square,
    /// The world map's square, and the career stages' maps that have a picture of it ([`world_name`]).
    pub world: Calibration,
    pub variants: Vec<MapVariant>,
}

impl JoinedMap {
    /// The extra picture for a car at `p`, when the minimap shows it there.
    pub fn minimap_at(&self, p: [f32; 2]) -> Option<Square> {
        layout::extra_shows(&self.rockport, &self.extra.calibration, p).then_some(self.extra)
    }

    /// The world map's picture for a career stage's map, if one was made.
    pub fn world_picture(&self, variant: MapVariant) -> Option<u32> {
        self.variants.contains(&variant).then(|| fe_hash_upper(&world_name(variant)))
    }

    /// The world map's first view for a player at `at` (or none): the zoom that shows a square as wide as Rockport's
    /// picture, centred on Rockport, or on the other city's picture when the player is on it.
    pub fn home(&self, at: Option<[f32; 2]>) -> (f32, [f32; 2]) {
        let elsewhere =
            at.is_some_and(|p| !layout::covers(&self.rockport, p) && layout::covers(&self.extra.calibration, p));
        let centre = match elsewhere {
            true => layout::centre(&self.extra.calibration),
            false => layout::centre(&self.rockport),
        };
        layout::home_view(&self.world, &self.rockport, centre)
    }
}

/// The joined map in the assets now, for the world map, which opens apart from the HUD.
static CURRENT: RwLock<Option<Arc<JoinedMap>>> = RwLock::new(None);

/// The joined world's pictures, once they are made; `None` in a world of Rockport alone.
pub fn current() -> Option<Arc<JoinedMap>> {
    CURRENT.read().unwrap_or_else(|e| e.into_inner()).clone()
}

fn set_current(map: Option<Arc<JoinedMap>>) {
    *CURRENT.write().unwrap_or_else(|e| e.into_inner()) = map;
}

enum State {
    Idle,
    /// Behind a lock only so the HUD resource is `Sync`; the HUD system is its one user.
    Building(Mutex<Receiver<Option<build::Built>>>),
    Ready {
        map: Arc<JoinedMap>,
        hashes: Vec<u32>,
    },
}

/// Makes the joined world's pictures once per road network and drops them when the world is Rockport's alone again.
pub struct JoinedMaps {
    state: State,
    /// The roads the pictures are (being) made of.
    roads: Option<MapRoadsHandle>,
}

impl Default for JoinedMaps {
    fn default() -> Self {
        Self { state: State::Idle, roads: None }
    }
}

impl JoinedMaps {
    /// Follows the world: `joined` when Carbon's city is in it, `roads` its network, `rockport` the minimap's own picture
    /// and its tiles along a side. Call every frame.
    pub fn update(
        &mut self,
        joined: bool,
        roads: Option<&MapRoadsHandle>,
        rockport: Option<(Calibration, i32)>,
        assets: &Arc<UiAssets>,
    ) {
        if !joined {
            self.release(assets);
            return;
        }
        // A frame without the roads (the HUD hidden: free camera, a cutscene) keeps the pictures for the world map.
        let Some((roads, (rockport, side))) = roads.zip(rockport) else {
            self.finish(assets);
            return;
        };
        if self.roads.as_ref() != Some(roads) {
            self.release(assets);
            self.start(roads.clone(), rockport, side, assets.clone());
        }
        self.finish(assets);
    }

    /// Follows the world (see [`JoinedMaps::update`]) and switches `minimap` to the picture for the car: the joined
    /// world's own tiles from before the exit on, else the map file `stem` the HUD chose.
    pub fn show(&mut self, minimap: &mut MinimapBinding, stem: &str, state: &HudState, assets: &Arc<UiAssets>) {
        self.update(crate::carbon_city::joined(), state.map_roads.as_ref(), Some(minimap.home()), assets);
        let car = state.minimap.map(|at| at.position);
        match self.ready().zip(car).and_then(|(map, car)| map.minimap_at(car)) {
            Some(square) => minimap.show_joined(STEM, square),
            None => minimap.set_stem(stem),
        };
    }

    /// The same picture the free-roam map would open now. Avoid rebuilding the names every frame.
    pub(super) fn world_texture(&self, stage: Option<u8>) -> u32 {
        static KEYS: OnceLock<[[u32; 2]; 3]> = OnceLock::new();
        let keys = KEYS.get_or_init(|| {
            [MapVariant::Unlock1, MapVariant::Unlock2, MapVariant::Full]
                .map(|v| [fe_hash_upper(v.world_map_texture()), fe_hash_upper(&world_name(v))])
        });
        let variant = super::minimap::variant_for_stage(stage);
        let joined = self.ready().is_some_and(|map| map.variants.contains(&variant));
        keys[variant.index() as usize][usize::from(joined)]
    }

    /// The pictures, once they are in the assets.
    pub fn ready(&self) -> Option<&JoinedMap> {
        match &self.state {
            State::Ready { map, .. } => Some(map),
            _ => None,
        }
    }

    fn start(&mut self, roads: MapRoadsHandle, rockport: Calibration, side: i32, assets: Arc<UiAssets>) {
        self.roads = Some(roads.clone());
        let (send, receive) = channel();
        let spawned = std::thread::Builder::new().name("joined-map".into()).spawn(move || {
            let started = std::time::Instant::now();
            let city = crate::carbon_city::road_picture();
            let built = build::build(roads.roads(), city.as_ref(), rockport, side, &assets);
            log::info!("joined map: pictures made in {:.1} s", started.elapsed().as_secs_f32());
            let _ = send.send(built);
        });
        match spawned {
            Ok(_) => self.state = State::Building(Mutex::new(receive)),
            Err(e) => log::warn!("joined map: no thread to make the pictures: {e}"),
        }
    }

    fn finish(&mut self, assets: &UiAssets) {
        let State::Building(receive) = &self.state else { return };
        let built = match receive.lock().unwrap_or_else(|e| e.into_inner()).try_recv() {
            Ok(built) => built,
            Err(TryRecvError::Empty) => return,
            Err(TryRecvError::Disconnected) => None,
        };
        let Some(built) = built else {
            log::info!("joined map: no pictures (Rockport's picture shows every road)");
            self.state = State::Idle;
            return;
        };
        let hashes: Vec<u32> = built.textures.iter().map(|t| t.name_hash).collect();
        assets.add_textures(built.textures);
        let map = Arc::new(JoinedMap {
            rockport: built.rockport,
            extra: built.extra,
            world: built.world,
            variants: built.variants,
        });
        log::info!(
            "joined map: {} x {} extra tiles over {:?}, world map {:?} for {:?}",
            map.extra.side,
            map.extra.side,
            map.extra.calibration,
            map.world,
            map.variants
        );
        set_current(Some(map.clone()));
        self.state = State::Ready { map, hashes };
    }

    fn release(&mut self, assets: &UiAssets) {
        self.roads = None;
        let state = std::mem::replace(&mut self.state, State::Idle);
        let State::Ready { hashes, .. } = state else { return };
        assets.remove_textures(&hashes);
        set_current(None);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ROCKPORT: Calibration = Calibration { origin: [-1224.8894, -1591.1449], width: 6659.332 };

    fn map() -> JoinedMap {
        let extra = layout::extra_square(&ROCKPORT, 8, [[-9100.0, -2700.0], [-1440.0, 4300.0]]).unwrap();
        let world = layout::world_square(&ROCKPORT, &extra.calibration);
        JoinedMap { rockport: ROCKPORT, extra, world, variants: vec![MapVariant::Full] }
    }

    #[test]
    fn prefetch_follows_the_stage_and_only_switches_to_available_joined_pictures() {
        let mut maps = JoinedMaps::default();
        for (stage, variant) in
            [(None, MapVariant::Full), (Some(13), MapVariant::Unlock1), (Some(9), MapVariant::Unlock2)]
        {
            assert_eq!(maps.world_texture(stage), fe_hash_upper(variant.world_map_texture()));
        }
        let joined = Arc::new(map());
        maps.state = State::Ready { map: joined.clone(), hashes: Vec::new() };
        assert_eq!(Some(maps.world_texture(None)), joined.world_picture(MapVariant::Full));
        assert_eq!(maps.world_texture(Some(13)), fe_hash_upper(MapVariant::Unlock1.world_map_texture()));
    }

    #[test]
    fn the_world_map_opens_on_the_players_city() {
        let map = map();
        let (zoom, rockport) = map.home(Some([2000.0, 2000.0]));
        assert!((zoom - map.world.width / ROCKPORT.width).abs() < 1e-5);
        assert_eq!(map.home(None).1, rockport);
        assert_eq!(map.home(Some([-854.0, 1886.0])).1, rockport, "the exit road is beside Rockport");
        let (_, palmont) = map.home(Some([-6000.0, 900.0]));
        assert!(palmont[0] < rockport[0], "the other city lies west");
    }

    #[test]
    fn a_hidden_hud_keeps_the_pictures_and_rockport_alone_drops_them() {
        let assets = Arc::new(UiAssets::empty());
        let hashes = vec![fe_hash_upper("TRACK_MAP_JOINED")];
        let mut maps = JoinedMaps {
            state: State::Ready { map: Arc::new(map()), hashes },
            roads: Some(crate::hud::MapRoadsHandle::new(Default::default())),
        };
        maps.update(true, None, None, &assets);
        assert!(maps.ready().is_some(), "no roads this frame: the HUD is hidden, the world is the same");
        maps.update(false, None, None, &assets);
        assert!(maps.ready().is_none());
    }

    #[test]
    fn only_the_stages_with_a_made_picture_have_one() {
        let map = map();
        assert_eq!(map.world_picture(MapVariant::Full), Some(fe_hash_upper("TRACK_MAP_JOINED")));
        assert_eq!(map.world_picture(MapVariant::Unlock1), None);
        assert!(map.minimap_at([0.0, 0.0]).is_none());
        assert_eq!(map.minimap_at([-6000.0, 900.0]), Some(map.extra));
    }
}
