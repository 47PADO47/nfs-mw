//! The stage a backdrop look stands the car on: the front-end platform file, which of its solids are drawn, how the car
//! stands in it and where the camera is. Spec: `docs/specs/menu-backdrop-looks.md`.

use super::look::Look;
use crate::audio::MenuRoom;

/// A front-end platform (`FRONTEND/PLATFORMS/*.BIN`, `docs/specs/menu-backdrop.md` section 1).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stage {
    /// Platform 1: the crib, behind the main menu and the menus that open from it.
    Crib,
    /// Platform 2: the career safe house.
    SafeHouse,
    /// Platform 3: the customization shop.
    Customization,
    /// Platform 4: the marker-upgrade backroom.
    Backroom,
    /// Platform 5: the car lot, its own room, which the lot zones and the first car's purchase open.
    CarLot,
}

impl Stage {
    /// The room whose background sound belongs to the platform.
    pub fn menu_room(self) -> MenuRoom {
        match self {
            Stage::Crib => MenuRoom::Main,
            Stage::SafeHouse => MenuRoom::SafeHouse,
            Stage::Customization | Stage::Backroom => MenuRoom::Shop,
            Stage::CarLot => MenuRoom::CarLot,
        }
    }
}

/// How the original stands a car on a platform: the yaw of the car and the height its wheels rest at. [exe]
pub struct CarStand {
    /// Degrees the car is turned about the vertical axis, 0 having its front along +x.
    pub yaw: f32,
    /// Metres the car is lowered below the floor level its wheels would rest on, so the tyres sink in a little.
    pub sink: f32,
}

/// How the car stands on the crib and the safe house, which share it. [exe]
// CarModel::floor_height already includes the front-end tyre sink.
pub const CAR_STAND: CarStand = CarStand { yaw: 304.97, sink: 0.0 };

/// How the car stands in the car lot: the stand routine turns it 340 degrees there (`menu-backdrop-looks.md` section 4.1).
/// [exe]
pub const CAR_LOT_STAND: CarStand = CarStand { yaw: 340.0, sink: 0.0 };

impl Look {
    /// The stage the look stands on.
    pub fn stage(&self) -> Stage {
        match self {
            Look::SafeHouse(_) | Look::SafeHouseShowcase(_) => Stage::SafeHouse,
            Look::Customization(_) => Stage::Customization,
            Look::Backroom(_) => Stage::Backroom,
            Look::CarLot(_) | Look::LotShowcase(_) => Stage::CarLot,
            Look::Main | Look::EmptyCars | Look::Car(_) | Look::Showcase(_) => Stage::Crib,
        }
    }

    /// The name of the look's camera intro, which runs from `angle_entry_<name>` onto `angle_final_<name>`.
    /// [exe] The original names the crib's by the front end's context: the career menu's is `career_manager`, the others'
    /// `main_fe`.
    pub fn camera_intro(&self) -> Option<&'static str> {
        match self {
            Look::Main => Some("main_fe"),
            Look::EmptyCars | Look::Car(_) | Look::Showcase(_) => Some("career_manager"),
            Look::SafeHouse(_) | Look::SafeHouseShowcase(_) => Some("career_safehouse"),
            Look::Customization(_) => Some("customization_shop"),
            Look::Backroom(_) => Some("backroom"),
            Look::CarLot(_) | Look::LotShowcase(_) => Some("car_lot"),
        }
    }
}

impl Stage {
    /// The platform file in the install.
    pub fn file(self) -> &'static str {
        match self {
            Stage::Crib => "FRONTEND/PLATFORMS/PlatformCrib.BIN",
            Stage::SafeHouse => "FRONTEND/PLATFORMS/CAREER_SAFEHOUSE.BIN",
            Stage::Customization => "FRONTEND/PLATFORMS/CUSTOMIZATION_SHOP.BIN",
            Stage::Backroom => "FRONTEND/PLATFORMS/CUSTOMIZATION_SHOP_BACKROOM.BIN",
            Stage::CarLot => "FRONTEND/PLATFORMS/CAR_LOT.BIN",
        }
    }

    /// How a car stands on this stage.
    pub fn car_stand(self) -> &'static CarStand {
        match self {
            Stage::CarLot => &CAR_LOT_STAND,
            Stage::Crib | Stage::SafeHouse | Stage::Customization | Stage::Backroom => &CAR_STAND,
        }
    }

    /// Degrees the original turns the platform's solids about the vertical axis when it draws them; the camera and the
    /// car stand stay in the unturned frame (`menu-backdrop-looks.md`, "The room's turn"). [exe]
    pub fn room_yaw(self) -> f32 {
        match self {
            Stage::Crib | Stage::Backroom => 134.4125,
            Stage::SafeHouse => 302.8531,
            Stage::Customization | Stage::CarLot => 0.0,
        }
    }

    /// Metres the original moves the platform's solids along +y after turning them: only the car lot's. [exe]
    pub fn room_shift(self) -> f32 {
        match self {
            Stage::CarLot => 0.075,
            Stage::Crib | Stage::SafeHouse | Stage::Customization | Stage::Backroom => 0.0,
        }
    }

    /// The name of a solid as the tables here spell it. A modified platform file can name its solids twice over
    /// (`BACKDROP_BACKDROP_CRIB`, `menu-backdrop-looks.md` section 2), which is the same solid as `BACKDROP_CRIB`.
    pub fn canonical_name(name: &str) -> &str {
        const PREFIX: &str = "BACKDROP_";
        match name.strip_prefix(PREFIX) {
            Some(rest) if rest.starts_with(PREFIX) => rest,
            _ => name,
        }
    }

    /// Geometry submitted as a separate shadow source. Names are canonical.
    pub fn shadow_source(self, name: &str) -> bool {
        match self {
            Stage::Crib | Stage::Customization | Stage::Backroom | Stage::CarLot => {
                name.starts_with("BACKDROP_CAST_SHADOW_MAP")
            }
            Stage::SafeHouse => name.starts_with("BACKDROP_CAST_SHADOW_MAP_NEXTGEN"),
        }
    }

    /// Whether the solid called `name` (canonical) is drawn. The crib draws its `BACKDROP_*` solids: the room, the sky and
    /// the warehouse props, whatever their count, and omits emitter and light-helper meshes. The safe house file also holds the high
    /// resolution geometry the original renders its shadow map from (`BACKDROP_CAST_SHADOW_MAP_NEXTGEN`, above the room) and
    /// particle emitter markers (`STEAM EMITTER*`), which are not part of the picture. The three other `BACKDROP_CAST_SHADOW_MAP*`
    /// solids are inside the room and hold its props and wall parts (the couch, the tank, the posters, the pipes), which the
    /// mirrored garage repeats, so they are drawn.
    pub fn draws(self, name: &str) -> bool {
        match self {
            Stage::Crib | Stage::Customization | Stage::Backroom => name.starts_with("BACKDROP_"),
            Stage::CarLot => !["FX_HAZEFOG_EMITTER_", "FX_LEAF_EMITTER_"].iter().any(|prefix| name.starts_with(prefix)),
            Stage::SafeHouse => {
                !name.starts_with("BACKDROP_CAST_SHADOW_MAP_NEXTGEN") && !name.starts_with("STEAM EMITTER")
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::frontend::look::CarLook;

    #[test]
    fn each_room_has_its_own_background_sound_and_the_shop_shares_it_with_its_backroom() {
        let car = CarLook::default_car;
        let room = |look: Look| look.stage().menu_room();
        assert_eq!(room(Look::Main), MenuRoom::Main);
        assert_eq!(room(Look::Showcase(car())), MenuRoom::Main);
        assert_eq!(room(Look::SafeHouse(car())), MenuRoom::SafeHouse);
        assert_eq!(room(Look::Customization(car())), MenuRoom::Shop);
        assert_eq!(room(Look::Backroom(car())), MenuRoom::Shop);
        assert_eq!(room(Look::LotShowcase(car())), MenuRoom::CarLot);
    }

    #[test]
    fn the_looks_pick_their_stage() {
        assert_eq!(Look::Main.stage(), Stage::Crib);
        assert_eq!(Look::Car(CarLook::default_car()).stage(), Stage::Crib);
        assert_eq!(Look::SafeHouse(CarLook::default_car()).stage(), Stage::SafeHouse);
        assert_eq!(Look::CarLot(CarLook::default_car()).stage(), Stage::CarLot);
    }

    #[test]
    fn the_car_lot_is_its_own_room_and_turns_the_car_340_degrees() {
        assert_eq!(Stage::CarLot.file(), "FRONTEND/PLATFORMS/CAR_LOT.BIN");
        assert_eq!(Look::CarLot(CarLook::default_car()).camera_intro(), Some("car_lot"));
        assert_eq!(Stage::CarLot.car_stand().yaw, 340.0);
        assert_eq!(Stage::SafeHouse.car_stand().yaw, 304.97);
    }

    #[test]
    fn the_shop_and_backroom_use_their_installed_rooms_and_intros() {
        let car = CarLook::default_car;
        assert_eq!(Look::Customization(car()).stage(), Stage::Customization);
        assert_eq!(Look::Backroom(car()).stage(), Stage::Backroom);
        assert_eq!(Stage::Customization.file(), "FRONTEND/PLATFORMS/CUSTOMIZATION_SHOP.BIN");
        assert_eq!(Stage::Backroom.file(), "FRONTEND/PLATFORMS/CUSTOMIZATION_SHOP_BACKROOM.BIN");
        assert_eq!(Look::Customization(car()).camera_intro(), Some("customization_shop"));
        assert_eq!(Look::Backroom(car()).camera_intro(), Some("backroom"));
        assert_eq!(Stage::Customization.car_stand().yaw, 304.97);
        assert_eq!(Stage::Backroom.car_stand().yaw, 304.97);
    }

    #[test]
    fn the_safe_house_leaves_out_its_high_resolution_shadow_caster_and_emitters() {
        assert!(Stage::SafeHouse.draws("BACKDROP_CRIB"));
        assert!(Stage::SafeHouse.draws("BACKDROP_REFLECTION"));
        assert!(Stage::SafeHouse.draws("BACKDROP_CAST_SHADOW_MAP2"));
        assert!(!Stage::SafeHouse.draws("BACKDROP_CAST_SHADOW_MAP_NEXTGEN"));
        assert!(!Stage::SafeHouse.draws("STEAM EMITTER03"));
        assert!(Stage::Crib.draws("BACKDROP_CRIB"));
        assert!(Stage::Crib.draws("BACKDROP_CURRGEN"));
        assert!(Stage::Crib.draws("BACKDROP_CAST_SHADOW_MAP"), "the textured warehouse is visible scenery");
        assert!(Stage::Crib.draws("BACKDROP_CAST_SHADOW_MAP2"), "so are the props of a file that has more than one");
        for helper in ["LIGHT HELPER 3", "FX_STEAM", "BIRDEMITTER"] {
            assert!(!Stage::Crib.draws(helper), "{helper} must not enter the colour pass");
        }
        assert!(Stage::Crib.shadow_source("BACKDROP_CAST_SHADOW_MAP"));
        assert!(!Stage::Crib.shadow_source("BACKDROP_CRIB"));
        assert!(Stage::SafeHouse.shadow_source("BACKDROP_CAST_SHADOW_MAP_NEXTGEN"));
    }

    #[test]
    fn a_doubled_prefix_names_the_same_solid() {
        assert_eq!(Stage::canonical_name("BACKDROP_BACKDROP_CRIB"), "BACKDROP_CRIB");
        assert_eq!(Stage::canonical_name("BACKDROP_BACKDROP_CAST_SHADOW_MAP5"), "BACKDROP_CAST_SHADOW_MAP5");
        assert_eq!(Stage::canonical_name("BACKDROP_CRIB"), "BACKDROP_CRIB");
        assert_eq!(Stage::canonical_name("STEAM EMITTER01"), "STEAM EMITTER01");
        assert!(Stage::Crib.draws(Stage::canonical_name("BACKDROP_BACKDROP_CRIB")), "the modified room is drawn");
    }

    #[test]
    fn every_look_has_a_camera_intro() {
        let car = CarLook::default_car;
        assert_eq!(Look::Main.camera_intro(), Some("main_fe"));
        assert_eq!(Look::Car(car()).camera_intro(), Some("career_manager"));
        assert_eq!(Look::SafeHouse(car()).camera_intro(), Some("career_safehouse"));
        assert_eq!(Look::Showcase(car()).camera_intro(), Some("career_manager"));
        assert_eq!(Look::LotShowcase(car()).camera_intro(), Some("car_lot"));
    }
}
