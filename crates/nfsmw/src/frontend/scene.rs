//! The scenes the front end puts in the window: an empty backdrop for the menus, and a wrapper that freezes the
//! driving scene while the pause menu is up.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use anyhow::Result;
use blackbox_gfx::{FrameParams, Instance, Projection, RenderBackend};
use glam::{Mat4, Vec3};

use game_install::GameDir;

use super::blackboard::Blackboard;
use super::camera_rig::CameraRig;
use super::look::Look;
use super::room::Room;
use super::room_fx::RoomFx;
use crate::input::ActionState;
use crate::scenes::car::CarScene;
use crate::scenes::car::FLOOR_PART;
use crate::scenes::car::shadows::{Part, shadowed};
use crate::settings::CarShading;
use crate::settings::fe_shadows;
use crate::viewer::Scene;

use self::build::Build;
use self::cars::Cars;
use self::garage::inspection::Inspection;

/// Seconds the camera takes to settle on the menu pose after the menus come up. The original's camera mover runs
/// its moves for 0.5 s (a constant read from the executable); its shots are not read yet, so this one shot is ours.
const INTRO_SECONDS: f32 = 0.5;
/// Where the intro starts: the camera swung this far round the car (degrees) and pulled back by this factor. [ours]
const INTRO_YAW_DEGREES: f32 = -30.0;
const INTRO_DISTANCE_SCALE: f32 = 1.5;

/// What the menus sit on: the stock car on the car viewer's floor when the install has it, and a dark flat colour
/// otherwise. The camera settles onto the car once when the menus come up and then holds still.
#[derive(Default)]
pub struct MenuScene {
    dir: Option<GameDir>,
    /// What the backdrop shows (`look.rs`).
    look: Look,
    car: Option<CarScene>,
    /// A garage keeps the old upload parked while a different preview is prepared.
    hide_car: bool,
    /// A menu car change leaves an empty room until the new car is uploaded, as the original's car select does.
    awaiting_car: bool,
    /// The room shows from the front end's camera, which keeps moving, before the first car is up: My Cars opens over
    /// the same crib while its car list is still being read (`garage_backdrop.rs`).
    pub(super) room_first: bool,
    shading: CarShading,
    /// The stage's room, when the install has it (`room.rs`).
    room: Option<Room>,
    /// The safe house's board with the career's own list (`blackboard/`).
    board: Option<Blackboard>,
    /// The room's authored particles (`room_fx.rs`), and the last frame's camera position and direction they face.
    fx: Option<RoomFx>,
    eye: Option<(Vec3, Vec3)>,
    /// The car's and the room's parts together, for the frame.
    parts: Vec<Instance>,
    /// The camera's rest pose (yaw, distance), which the intro settles onto.
    rest: (f32, f32),
    /// The front end's camera, shared with the backdrops that come before and after this one (`camera_rig.rs`). It holds
    /// no pose when the install has none: the car viewer's orbit camera shows then.
    rig: CameraRig,
    /// The Showcase's camera while the player turns it, or while it turns by itself.
    inspection: Inspection,
    /// Seconds since the menus came up, until the intro is over.
    intro: f32,
    /// The car and the room being read and uploaded (`backdrop_build.rs`); the backdrop is ready when it is done.
    build: Build,
    /// The cars kept or read beside the one on show (`backdrop_cars.rs`).
    cars: Cars,
    /// Resolution and quality of the stationary room capture currently submitted to the renderer.
    reflection: Option<(blackbox_gfx::ReflectionQuality, u32)>,
    /// What the shadow casters and the floor capture were last made from (`backdrop_still.rs`).
    still: Option<still::StillKey>,
}

impl MenuScene {
    pub fn new(dir: Option<GameDir>) -> Self {
        Self::with_look(dir, Look::Main)
    }

    /// The backdrop of a menu (`look.rs`).
    pub fn with_look(dir: Option<GameDir>, look: Look) -> Self {
        let empty = look == Look::EmptyCars;
        Self { dir, look, hide_car: empty, room_first: empty, intro: INTRO_SECONDS, ..Default::default() }
    }

    /// The same backdrop with the front end's camera: a camera that already plays keeps playing across a change of look.
    pub fn with_rig(mut self, rig: CameraRig) -> Self {
        self.rig = rig;
        self
    }

    /// The car is out of the picture: a garage preview of another car, or a menu car change, is still loading.
    fn car_hidden(&self) -> bool {
        self.hide_car || self.awaiting_car
    }

    /// Whether the front end's camera, not the orbit camera, shows this backdrop.
    fn uses_rig(&self) -> bool {
        self.look.camera_intro().is_some() && self.rig.pose().is_some()
    }
}

pub(super) fn flat_frame() -> FrameParams {
    FrameParams {
        view: Mat4::IDENTITY,
        projection: Projection::Identity,
        camera_position: Vec3::ZERO,
        light_dir: Vec3::NEG_Z,
        clear_color: [0.02, 0.02, 0.03],
        fog: None,
        scattering: None,
        surface_light: None,
        // Nothing 3D is drawn, so there is no camera to follow from frame to frame.
        camera_cut: true,
        shadow_tuning: None,
    }
}

impl MenuScene {
    /// Lets the player turn the Showcase's camera, as the garage's does. Any other look takes the camera back from where
    /// the player left it.
    fn inspect(&mut self, input: &ActionState, dt: f32) {
        let showcase = matches!(self.look, Look::Showcase(_) | Look::LotShowcase(_) | Look::SafeHouseShowcase(_));
        self.inspection.set_showcase(showcase);
        self.inspection.set_enabled(showcase && self.rig.user_rotate());
        self.inspection.set_shape(self.rig.screen_angle());
        if let Some(pose) = self.inspection.update(input, self.rig.pose(), dt, self.rig.moving()) {
            self.rig.resume_from(pose);
        }
    }

    /// Advances the room's particles from the last frame's eye; nothing runs before the car is up.
    fn update_fx(&mut self, renderer: &mut dyn RenderBackend, dt: f32) {
        let Some((fx, (camera, forward))) = self.fx.as_mut().zip(self.eye) else { return };
        fx.update(renderer, camera, forward, dt);
    }

    /// Keeps the safe house's board on the career's own list, under the look that draws it.
    fn update_board(&mut self, renderer: &mut dyn RenderBackend) {
        let Some(board) = &mut self.board else { return };
        let list = self.rig.own_board().then(super::career_screens::blacklist::board_lines).flatten();
        board.update(renderer, list);
        self.rig.hold_board(board.unfinished());
        renderer.set_local_lights(self.rig.board_lamp().as_slice());
    }

    fn update_car(&mut self, renderer: &mut dyn RenderBackend, dt: f32) {
        let Some(car) = &mut self.car else {
            if self.room_first && self.look.camera_intro().is_some() {
                self.rig.advance(dt);
            }
            return;
        };
        if self.look.camera_intro().is_some() && self.rig.advance(dt) {
            return car.update(renderer, &ActionState::default(), dt);
        }
        // The backdrop takes no input and the car stands still: only the camera moves, once, into its rest pose.
        self.intro = (self.intro + dt).min(INTRO_SECONDS);
        let (rest_yaw, rest_distance) = self.rest;
        let t = self.intro / INTRO_SECONDS;
        let ease = 1.0 - (1.0 - t) * (1.0 - t);
        let camera = car.camera_mut();
        camera.yaw = rest_yaw + INTRO_YAW_DEGREES.to_radians() * (1.0 - ease);
        camera.distance = rest_distance * (1.0 + (INTRO_DISTANCE_SCALE - 1.0) * (1.0 - ease));
        car.update(renderer, &ActionState::default(), dt);
    }
}

impl Scene for MenuScene {
    fn retarget_menu(&mut self, look: Look) -> bool {
        if self.look.stage() != look.stage() {
            return false;
        }
        if self.dir.is_none() {
            return false;
        }
        self.hide_car = look == Look::EmptyCars;
        self.room_first = self.hide_car;
        self.look = look;
        self.begin_build();
        self.awaiting_car = !self.hide_car;
        self.still = None;
        true
    }

    fn prepare_menu(&mut self, looks: Vec<Look>) {
        self.set_nearby(looks);
    }

    /// The menus are gone for a while: only the car they come back with stays uploaded.
    fn parked(&mut self, renderer: &mut dyn RenderBackend) {
        self.cars.release(renderer);
    }

    fn set_car_shading(&mut self, shading: CarShading) {
        self.shading = shading;
        if let Some(car) = &mut self.car {
            car.set_car_shading(shading);
        }
    }

    fn refresh_effects(&mut self, renderer: &mut dyn RenderBackend) {
        if self.select_lighting(renderer) {
            self.update_reflections(renderer);
        }
        if let Some(car) = &mut self.car {
            car.refresh_effects(renderer);
        }
    }

    fn title(&self) -> String {
        "nfsmw".to_owned()
    }

    /// Starts reading the car and the room on a worker; `update` uploads them as they arrive. Until then the backdrop is flat.
    fn init(&mut self, _renderer: &mut dyn RenderBackend) -> Result<()> {
        let Some(dir) = self.dir.clone() else { return Ok(()) };
        // Screen selection runs before the worker uploads the car. Start the stage now so those selections
        // reach this stage's mover, rather than the previous stage (or an empty camera on first startup).
        if let Some(intro) = self.look.camera_intro() {
            self.rig.begin(&dir, self.look.stage(), intro);
        }
        self.begin_build();
        Ok(())
    }

    fn close(&mut self, renderer: &mut dyn RenderBackend) {
        renderer.set_shadow_casters(None);
        renderer.set_planar_reflection_scene(None);
        renderer.set_reflection_scene(None);
        self.reflection = None;
        self.still = None;
        // A worker still reading is left to finish; its result is dropped with the handle.
        self.build = Build::Idle;
        self.cars.release(renderer);
        if let Some(mut car) = self.car.take() {
            car.close(renderer);
        }
        if let Some(board) = self.board.take() {
            board.release(renderer);
            self.rig.hold_board(false);
            renderer.set_local_lights(&[]);
        }
        if let Some(room) = self.room.take() {
            room.destroy(renderer);
        }
        if let Some(fx) = self.fx.take() {
            fx.release(renderer);
        }
        self.eye = None;
        self.parts.clear();
    }

    fn reattached(&mut self, renderer: &mut dyn RenderBackend) {
        self.reflection = None;
        self.still = None;
        // A parked room skips init. Returning from the road still plays its entry camera.
        if matches!(self.look, Look::SafeHouse(_))
            && let Some(dir) = self.dir.as_ref()
            && let Some(intro) = self.look.camera_intro()
        {
            self.rig.reset();
            self.rig.begin(dir, self.look.stage(), intro);
        }
        let Some(car) = self.car.as_mut() else { return };
        car.reshow(renderer);
    }

    fn update(&mut self, renderer: &mut dyn RenderBackend, input: &ActionState, dt: f32) {
        self.advance(renderer);
        self.update_board(renderer);
        self.update_reflections(renderer);
        self.update_car(renderer, dt);
        self.inspect(input, dt);
        self.update_fx(renderer, dt);
        if self.car_hidden() {
            self.update_menu_casters(renderer);
            renderer.set_planar_reflection_scene(None);
            return;
        }
        // The shadow casters and the floor capture only follow the camera, the instances and the settings, so a
        // still backdrop leaves what the renderer holds from the last frame as it is.
        if self.still_unchanged_from(renderer, self.inspection.pose()) {
            return;
        }
        self.update_menu_casters(renderer);
        self.update_floor_reflection_from(renderer, self.inspection.pose());
    }

    /// Not ready until the car and the room are uploaded, so a screenshot waits for the backdrop.
    fn ready(&self) -> bool {
        !self.build.pending()
    }

    fn radio_on_menus(&self) -> bool {
        true
    }

    fn menu_room(&self) -> crate::audio::MenuRoom {
        self.look.stage().menu_room()
    }

    /// The backdrop holds still: only its camera moves, and `frame` shows when it does. A room with live particles
    /// (`room_fx.rs`) changes every frame, so its picture is not kept.
    fn menu_frame(&self) -> bool {
        self.fx.is_none()
    }

    fn hud_state(&self) -> Option<crate::hud::HudState> {
        Some(crate::hud::HudState { visible: false, ..Default::default() })
    }

    fn frame(&mut self, aspect: f32) -> (FrameParams, &[Instance]) {
        let options = fe_shadows::active();
        let Self { car, room, parts, rig, inspection, look, hide_car, awaiting_car, eye, room_first, .. } = self;
        let hide_car = *hide_car || *awaiting_car;
        let has_car = car.is_some();
        let (mut params, car_parts) = match car {
            Some(car) => car.frame(aspect),
            None => (flat_frame(), &[] as &[Instance]),
        };
        let posed = inspection.pose().or_else(|| rig.pose_in(aspect).filter(|_| look.camera_intro().is_some()));
        let room_shown = has_car || (*room_first && posed.is_some());
        if let Some(pose) = posed {
            let lens = pose.lens(aspect);
            (params.view, params.projection, params.camera_position) = (lens.view, lens.projection, lens.position);
        }
        // The particles of the next update face this camera; the room, and so they, show once the car is there.
        let forward = -params.view.inverse().z_axis.truncate();
        *eye = room_shown.then_some((params.camera_position, forward));
        params.shadow_tuning = fe_shadows::tuning(options);
        // The platform's world shaders read the front end's scenery light (`backdrop_light.rs`).
        if let Some(light) = room.as_ref().and_then(Room::light) {
            params.light_dir = light.light_dir;
            params.surface_light = Some(light.surface);
        }
        parts.clear();
        // The renderer wants instances of one mesh next to each other, and draws blended parts in the order it is given
        // them. The room has one instance per mesh and keeps its own order (`Room::instances`); the car's parts are
        // already grouped by mesh. The room goes first, so the car's glass blends over its floor. The room is drawn from
        // the car's camera, so it waits for the car.
        if let Some(room) = room.as_ref().filter(|_| room_shown) {
            parts.extend(room.instances().iter().map(|i| shadowed(*i, Part::Room, options.options)));
        }
        if !hide_car {
            parts.extend(car_parts.iter().map(|i| shadowed(*i, car_part(i), options.options)));
        }
        (params, parts.as_slice())
    }
}

/// The part of the car an instance belongs to: the placeholder floor is keyed with its own part number.
fn car_part(instance: &Instance) -> Part {
    match instance.key.parts().1 == FLOOR_PART {
        true => Part::CarFloor,
        false => Part::Car,
    }
}

/// Whether a [`Pausable`] scene is frozen. The front end keeps one end, the scene the other.
#[derive(Clone, Default)]
pub struct PauseFlag(Arc<AtomicBool>);

impl PauseFlag {
    pub fn set(&self, paused: bool) {
        self.0.store(paused, Ordering::Relaxed);
    }

    pub fn get(&self) -> bool {
        self.0.load(Ordering::Relaxed)
    }
}

/// Whether a [`Pausable`] scene is concealed: it keeps running (streaming while the loading screen is up) but shows
/// nothing and makes no sound. The front end keeps one end, the scene the other.
#[derive(Clone, Default)]
pub struct ConcealFlag(Arc<AtomicBool>);

impl ConcealFlag {
    pub fn set(&self, concealed: bool) {
        self.0.store(concealed, Ordering::Relaxed);
    }

    pub fn get(&self) -> bool {
        self.0.load(Ordering::Relaxed)
    }
}

/// A scene that stops while paused: it is not updated, makes no engine sound, takes no mouse and shows no HUD,
/// but is still drawn, so the pause menu has the frozen road behind it. While concealed (the loading screen, see
/// `loading.rs`) it runs, but is not drawn and makes no sound.
pub struct Pausable {
    inner: Box<dyn Scene>,
    paused: PauseFlag,
    conceal: ConcealFlag,
    effects_dirty: bool,
    presentation_changed: bool,
}

#[path = "backdrop_build.rs"]
mod build;
#[path = "backdrop_cars.rs"]
mod cars;

#[path = "garage_backdrop.rs"]
pub(crate) mod garage;

#[path = "backdrop_floor.rs"]
mod backdrop_floor;
#[path = "backdrop_shadows.rs"]
mod backdrop_shadows;
#[path = "backdrop_reflections.rs"]
mod reflections;
#[path = "backdrop_still.rs"]
mod still;

#[path = "pausable_audio.rs"]
mod audio_forwarding;

#[path = "pausable_update.rs"]
mod scene_update;

#[path = "pausable_frame.rs"]
mod frame_forwarding;

#[path = "pausable_scene.rs"]
mod forwarding;

#[cfg(test)]
#[path = "scene_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "backdrop_tests.rs"]
mod backdrop_tests;

#[cfg(test)]
#[path = "backdrop_retarget_tests.rs"]
mod retarget_tests;
