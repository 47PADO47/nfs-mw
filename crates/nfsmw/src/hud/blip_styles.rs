//! The blips the original game draws, as [`BlipStyle`]s: the cop, the racer, the checkpoint and the helicopter, and
//! the race events and interiors. Their icons are the package's objects (`docs/formats/minimap.md`,
//! `docs/specs/hud-minimap.md` section 7).

use super::blip_style::{BlipLook, BlipStyle, MapBlip, Visibility};
use super::cop_blip;

pub const COP: &str = "cop";
pub const RACER: &str = "racer";
/// A nearby free-roam driver with an offer. Shares the car icon pool.
pub const CHALLENGER: &str = "challenger";
pub const CHALLENGER_TINT: [u8; 4] = [62, 255, 207, 255];

/// Keep an offer readable when the two cars are side by side. Only the
/// screen-space icon moves, along the bearing to the approaching car.
pub(crate) fn offer_position(at: glam::Vec2, player: glam::Vec2, scale: f32) -> glam::Vec2 {
    let delta = at - player;
    player + delta.try_normalize().unwrap_or(glam::Vec2::Y) * delta.length().max(15. * scale)
}

#[test]
fn road_run_offer_stays_clear_of_the_player_arrow() {
    use glam::Vec2;
    let origin = Vec2::new(0., 8.);
    assert_eq!(offer_position(origin + Vec2::X, origin, 1.), origin + 15. * Vec2::X);
    assert_eq!(offer_position(origin - 30. * Vec2::Y, origin, 1.), origin - 30. * Vec2::Y);
}
pub const CHECKPOINT: &str = "checkpoint";
pub const GPS: &str = "gps";
pub const HELICOPTER: &str = "helicopter";
/// The helicopter's line-of-sight cone, drawn with the helicopter.
pub const HELICOPTER_CONE: &str = "helicopter_cone";
pub const SPEED_CAMERA: &str = "speed_camera";
/// A scoring camera on the current course, distinct from its race entrance.
pub const RACE_CAMERA: &str = "race_camera";
pub const RACE_RIVAL: &str = "race_rival";
pub const RACE_SPRINT: &str = "race_sprint";
pub const RACE_DRAG: &str = "race_drag";
pub const RACE_CIRCUIT: &str = "race_circuit";
pub const RACE_KNOCKOUT: &str = "race_knockout";
pub const RACE_TOLLBOOTH: &str = "race_tollbooth";
pub const RACE_SPEEDTRAP: &str = "race_speedtrap";
pub const AUTO_SHOP: &str = "auto_shop";
pub const CAR_LOT: &str = "car_lot";
pub const SAFE_HOUSE: &str = "safe_house";
pub const PURSUIT_BREAKER: &str = "pursuit_breaker";
/// A hiding spot (`HIDING_SPOT_%d`, texture `Minimap_Icon_Hiding_Spot.tga`), shown in a chase's cool-down.
pub const HIDING_SPOT: &str = "hiding_spot";
/// A police roadblock site (`MMICON_ROADBLOCK_%d`). Only the world map has its icon objects (`WorldMapMain.fng`); the
/// in-game HUD package has none, so the minimap draws no style of this name (`docs/provenance/race-mode.md` section 5).
pub const ROADBLOCK: &str = "roadblock";

/// The objects of one race type's pool: `MMICON_<TYPE>_0..7`.
pub const RACE_POOL: usize = 8;
/// The auto shops' pool: `SHOP_0..7`, one per shop zone.
const AUTO_SHOP_POOL: usize = 8;
/// The safe houses' pool: `SAFEHOUSEINDICATOR_0..3`, one per safe house.
const SAFE_HOUSE_POOL: usize = 4;
/// The car lots' pool: `CAR_LOT_0..3`, one per car lot.
const CAR_LOT_POOL: usize = 4;

/// The hiding spots' pool: `HIDING_SPOT_0..7` ([package] eight objects; [exe] the `HIDING_SPOT_%d` format of the
/// minimap's icon table, type 11).
pub const HIDING_SPOT_POOL: usize = 8;

/// The pursuit breakers' pool: `PURSUIT_BREAKER_0..N`, one object per breaker icon on the map.
pub const PURSUIT_BREAKER_POOL: usize = 8;

/// The tints of the interiors where the package object is plain white. The shop's yellow and the car lot's blue are
/// the game's own colours (the roadblock's yellow, the cop's blue). The safe house's green is from the first
/// screenshot's legend, not from the executable (see `docs/specs/hud-minimap.md` section 7).
pub const AUTO_SHOP_TINT: [u8; 4] = [0xff, 0xed, 0x00, 0xff];
pub const CAR_LOT_TINT: [u8; 4] = [0x00, 0x00, 0xff, 0xff];
pub const SAFE_HOUSE_TINT: [u8; 4] = [0x00, 0xff, 0x00, 0xff];

/// A police car: the car arrow, with a light bar that cycles blue, grey, red, grey while `active` (a pursuit). Cops show
/// only inside the minimap's view, pursuing or not: never pinned to the rim.
pub struct Cop;

impl BlipStyle for Cop {
    fn name(&self) -> &'static str {
        COP
    }

    fn icons(&self) -> Vec<String> {
        (0..cop_blip::ICON_COUNT).map(cop_blip::icon_name).collect()
    }

    fn visibility(&self, _blip: &MapBlip) -> Visibility {
        Visibility::InZone
    }

    fn look(&self, blip: &MapBlip, tick: u32) -> BlipLook {
        BlipLook { colour: Some(cop_blip::colour(blip.active, cop_blip::step_at(tick))), ..BlipLook::PLAIN }
    }
}

/// A racer in a race: `MMICON_AIRACER_0..7`.
pub struct Racer;

impl BlipStyle for Racer {
    fn name(&self) -> &'static str {
        RACER
    }

    fn icons(&self) -> Vec<String> {
        (0..8).map(|i| format!("MMICON_AIRACER_{i}")).collect()
    }
}

/// The race checkpoint. It shows only while `active` (the condition the race sets).
pub struct Checkpoint;

impl BlipStyle for Checkpoint {
    fn name(&self) -> &'static str {
        CHECKPOINT
    }

    fn icons(&self) -> Vec<String> {
        vec!["MMICON_CHECKPOINT".to_string()]
    }

    fn shows(&self, blip: &MapBlip) -> bool {
        blip.active
    }
}

/// The glow under the icon of the place the GPS route leads to, while the route is set (`active`). Its pulse is the
/// package's own (`docs/specs/hud-minimap.md` section 7).
pub struct GpsTarget;

impl BlipStyle for GpsTarget {
    fn name(&self) -> &'static str {
        GPS
    }

    fn icons(&self) -> Vec<String> {
        vec!["GPS_GLOW".to_string()]
    }

    fn keeps_package_alpha(&self) -> bool {
        true
    }

    fn shows(&self, blip: &MapBlip) -> bool {
        blip.active
    }
}

/// The helicopter's icon: a group of the helicopter picture and its spinning blades.
pub const HELICOPTER_GROUP: &str = "HELICOPTER_ICON_GROUP";

/// The police helicopter.
pub struct Helicopter;

impl BlipStyle for Helicopter {
    fn name(&self) -> &'static str {
        HELICOPTER
    }

    fn icons(&self) -> Vec<String> {
        vec![HELICOPTER_GROUP.to_string()]
    }
}

/// The helicopter's translucent line-of-sight cone (`HELICOPTER_LINE_OF_SIGHT`, 64 x 64, alpha 160 in the package).
pub const HELICOPTER_CONE_ICON: &str = "HELICOPTER_LINE_OF_SIGHT";
/// The cone's scripts: tracking while the helicopter has the player in sight, the package's initial one otherwise.
pub const CONE_TRACKING: u32 = 0x55ca_fa92;
pub const CONE_IDLE: u32 = 0x0017_44b3;
/// The cone's own translucency (the package's alpha 160), kept under the placement's fade.
const CONE_ALPHA: f32 = 160.0 / 255.0;

/// The helicopter's sight cone: at the helicopter's place and heading, on the rim with it when it is far. Its blip is
/// `active` while the helicopter sees the player (`docs/specs/hud-cop-blips.md` section 5).
pub struct HelicopterCone;

impl BlipStyle for HelicopterCone {
    fn name(&self) -> &'static str {
        HELICOPTER_CONE
    }

    fn icons(&self) -> Vec<String> {
        vec![HELICOPTER_CONE_ICON.to_string()]
    }

    fn look(&self, blip: &MapBlip, _tick: u32) -> BlipLook {
        let script = if blip.active { CONE_TRACKING } else { CONE_IDLE };
        BlipLook { alpha: CONE_ALPHA, script: Some(script), ..BlipLook::PLAIN }
    }
}

/// The rival has one unnumbered object, independent of the regular race pools.
struct Rival;

impl BlipStyle for Rival {
    fn name(&self) -> &'static str {
        RACE_RIVAL
    }

    fn icons(&self) -> Vec<String> {
        vec!["MINIMAP_ICON_EVENT_RIVAL".to_owned()]
    }

    fn visibility(&self, _: &MapBlip) -> Visibility {
        Visibility::InZone
    }
}

/// A pool of HUD objects named `<prefix><index>` for `index` in `0..size`: one object per blip shown at once.
/// By default its blips are always eligible, keep the package colour and are all drawn.
pub struct IconPool {
    name: &'static str,
    prefix: &'static str,
    size: usize,
    visibility: Visibility,
    nearest: bool,
    fallback: Option<[u8; 4]>,
}

impl IconPool {
    pub const fn new(name: &'static str, prefix: &'static str, size: usize) -> Self {
        Self { name, prefix, size, visibility: Visibility::Always, nearest: false, fallback: None }
    }

    /// Drawn only while the view covers the blip's zone.
    pub fn in_zone(mut self) -> Self {
        self.visibility = Visibility::InZone;
        self
    }

    /// Only the nearest blip of the style is drawn.
    pub fn nearest_only(mut self) -> Self {
        self.nearest = true;
        self
    }

    /// The tint where the package object is plain white.
    pub fn tinted(mut self, colour: [u8; 4]) -> Self {
        self.fallback = Some(colour);
        self
    }
}

impl BlipStyle for IconPool {
    fn name(&self) -> &'static str {
        self.name
    }

    fn icons(&self) -> Vec<String> {
        (0..self.size).map(|i| format!("{}{i}", self.prefix)).collect()
    }

    fn visibility(&self, _blip: &MapBlip) -> Visibility {
        self.visibility
    }

    fn nearest_only(&self) -> bool {
        self.nearest
    }

    fn fallback_colour(&self) -> Option<[u8; 4]> {
        self.fallback
    }
}

/// The styles of the race events (one per race type that has an icon in the package), the auto shops, the car lots
/// and the safe houses. Blips of one style take that style's objects in order; a blip past the pool is not drawn.
/// The race blips are drawn only while the view covers their zone; the shops and car lots show only the nearest one
/// of their kind; the safe houses always show (`docs/specs/hud-minimap.md` section 7).
pub fn map_icon_styles() -> Vec<Box<dyn BlipStyle>> {
    vec![
        Box::new(Rival),
        Box::new(IconPool::new(RACE_CAMERA, "SPEED_TRAP_RACE_CAM_", RACE_POOL)),
        Box::new(IconPool::new(SPEED_CAMERA, "SPEED_TRAP_CAM_", RACE_POOL)),
        Box::new(IconPool::new(RACE_SPRINT, "MMICON_SPRINT_", RACE_POOL).in_zone()),
        Box::new(IconPool::new(RACE_DRAG, "MMICON_DRAG_", RACE_POOL).in_zone()),
        Box::new(IconPool::new(RACE_CIRCUIT, "MMICON_CIRCUIT_", RACE_POOL).in_zone()),
        Box::new(IconPool::new(RACE_KNOCKOUT, "MMICON_KNOCKOUT_", RACE_POOL).in_zone()),
        Box::new(IconPool::new(RACE_TOLLBOOTH, "MMICON_TOLLBOOTH_", RACE_POOL).in_zone()),
        Box::new(IconPool::new(RACE_SPEEDTRAP, "MMICON_SPEEDTRAP_", RACE_POOL).in_zone()),
        Box::new(IconPool::new(AUTO_SHOP, "SHOP_", AUTO_SHOP_POOL).nearest_only().tinted(AUTO_SHOP_TINT)),
        Box::new(IconPool::new(CAR_LOT, "CAR_LOT_", CAR_LOT_POOL).nearest_only().tinted(CAR_LOT_TINT)),
        Box::new(IconPool::new(SAFE_HOUSE, "SAFEHOUSEINDICATOR_", SAFE_HOUSE_POOL).tinted(SAFE_HOUSE_TINT)),
        // [observed] A pursuit breaker or a hiding spot outside the view is pinned to the rim, as in the original.
        Box::new(IconPool::new(PURSUIT_BREAKER, "PURSUIT_BREAKER_", PURSUIT_BREAKER_POOL)),
        Box::new(IconPool::new(HIDING_SPOT, "HIDING_SPOT_", HIDING_SPOT_POOL)),
    ]
}

/// The styles the game uses.
pub fn builtin() -> Vec<Box<dyn BlipStyle>> {
    vec![
        Box::new(Cop),
        Box::new(Racer),
        Box::new(Checkpoint),
        Box::new(GpsTarget),
        Box::new(HelicopterCone),
        Box::new(Helicopter),
    ]
}
