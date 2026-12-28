use super::*;

#[test]
fn the_play_wrapper_delivers_nis_audio_and_feedback() {
    use crate::audio::nis::NisAudioRequest;
    use std::sync::atomic::{AtomicBool, Ordering};

    struct Observed {
        request: NisAudioRequest,
        playing: Arc<AtomicBool>,
    }
    impl Scene for Observed {
        fn title(&self) -> String {
            String::new()
        }
        fn init(&mut self, _: &mut dyn RenderBackend) -> Result<()> {
            Ok(())
        }
        fn update(&mut self, _: &mut dyn RenderBackend, _: &ActionState, _: f32) {}
        fn frame(&mut self, _: f32) -> (FrameParams, &[Instance]) {
            unreachable!()
        }
        fn nis_audio(&self) -> Option<&NisAudioRequest> {
            Some(&self.request)
        }
        fn owns_soundtrack(&self) -> bool {
            true
        }
        fn holds_radio(&self) -> bool {
            true
        }
        fn note_nis_audio(&mut self, playing: bool) {
            self.playing.store(playing, Ordering::Relaxed);
        }
    }
    let request = NisAudioRequest { scene: Some("IntroNis04".into()), countdown: true, serial: 0 };
    let playing = Arc::new(AtomicBool::new(false));
    let flag = PauseFlag::default();
    let mut scene =
        Pausable::new(Box::new(Observed { request: request.clone(), playing: playing.clone() }), flag.clone());
    assert_eq!(scene.nis_audio(), Some(&request));
    assert!(scene.owns_soundtrack());
    assert!(scene.holds_radio());
    scene.note_nis_audio(true);
    assert!(playing.load(Ordering::Relaxed));
    flag.set(true);
    assert_eq!(scene.nis_audio(), Some(&request), "pausing retains the one-shot for mixer resume");
    scene.conceal.set(true);
    assert!(scene.nis_audio().is_none(), "a hidden world does not play its soundtrack");
    assert!(!scene.owns_soundtrack());
    assert!(!scene.holds_radio());
    scene.note_nis_audio(false);
    assert!(!playing.load(Ordering::Relaxed));
}

#[test]
fn a_paused_game_is_still_a_game_for_the_radio() {
    let flag = PauseFlag::default();
    let mut scene = Pausable::new(Box::new(MenuScene::default()), flag.clone());
    assert!(!scene.paused());
    flag.set(true);
    assert!(scene.paused());
    assert!(scene.car_sound().is_none(), "the car is silent while paused");
    assert!(!MenuScene::default().paused(), "the menus are not a game");
}

#[test]
fn replacement_driving_scene_inherits_live_effect_settings_through_pause_wrapper() {
    use crate::app::Host;
    use crate::settings::{CarShading, Partial, Settings, SmokeQuality, SparkStyle};
    use std::sync::Mutex;

    #[derive(Default)]
    struct Seen {
        tires: [bool; 2],
        quality: Option<SmokeQuality>,
        vehicle: [bool; 2],
        style: Option<SparkStyle>,
        shading: Option<CarShading>,
    }
    struct Observed(Arc<Mutex<Seen>>);
    impl Scene for Observed {
        fn title(&self) -> String {
            String::new()
        }
        fn init(&mut self, _: &mut dyn RenderBackend) -> Result<()> {
            Ok(())
        }
        fn update(&mut self, _: &mut dyn RenderBackend, _: &ActionState, _: f32) {}
        fn frame(&mut self, _: f32) -> (FrameParams, &[Instance]) {
            unreachable!()
        }
        fn set_tire_effects(&mut self, smoke: bool, marks: bool) {
            self.0.lock().unwrap().tires = [smoke, marks];
        }
        fn set_smoke_quality(&mut self, quality: SmokeQuality) {
            self.0.lock().unwrap().quality = Some(quality);
        }
        fn set_vehicle_effects(&mut self, sparks: bool, trails: bool) {
            self.0.lock().unwrap().vehicle = [sparks, trails];
        }
        fn set_spark_style(&mut self, style: SparkStyle) {
            self.0.lock().unwrap().style = Some(style);
        }
        fn set_car_shading(&mut self, shading: CarShading) {
            self.0.lock().unwrap().shading = Some(shading);
        }
    }
    let settings = Settings::from(Partial::default());
    let mut host = Host::new(Box::new(MenuScene::default()), &settings, None);
    host.set_tire_effects(false, true);
    host.set_smoke_quality(SmokeQuality::High);
    host.set_vehicle_effects(true, false);
    host.set_spark_style(SparkStyle::RestoredExperimental);
    host.set_car_shading(CarShading::Simple);
    let seen = Arc::new(Mutex::new(Seen::default()));
    let scene = Pausable::new(Box::new(Observed(seen.clone())), PauseFlag::default());
    // Preferences must reach the incoming scene before renderer init and screenshot settling.
    assert!(host.replace_scene(Box::new(scene)).is_err(), "this test has no renderer");
    let seen = seen.lock().unwrap();
    assert_eq!(seen.tires, [false, true]);
    assert_eq!(seen.quality, Some(SmokeQuality::High));
    assert_eq!(seen.vehicle, [true, false]);
    assert_eq!(seen.style, Some(SparkStyle::RestoredExperimental));
    assert_eq!(seen.shading, Some(CarShading::Simple));
}

#[test]
fn paused_vehicle_effect_changes_forward_and_mark_buffers_for_refresh() {
    use std::sync::Mutex;

    struct Observed(Arc<Mutex<Vec<[bool; 2]>>>);
    impl Scene for Observed {
        fn title(&self) -> String {
            String::new()
        }
        fn init(&mut self, _: &mut dyn RenderBackend) -> Result<()> {
            Ok(())
        }
        fn update(&mut self, _: &mut dyn RenderBackend, _: &ActionState, _: f32) {
            panic!("a paused scene must not advance");
        }
        fn frame(&mut self, _: f32) -> (FrameParams, &[Instance]) {
            unreachable!()
        }
        fn set_vehicle_effects(&mut self, sparks: bool, trails: bool) {
            self.0.lock().unwrap().push([sparks, trails]);
        }
    }
    let flag = PauseFlag::default();
    flag.set(true);
    let seen = Arc::new(Mutex::new(Vec::new()));
    let mut scene = Pausable::new(Box::new(Observed(seen.clone())), flag);
    assert!(!scene.effects_dirty);
    scene.set_vehicle_effects(true, false);
    assert!(scene.effects_dirty, "the next paused frame must refresh the effect buffers");
    assert!(scene.paused());
    assert!(!scene.hud_state().unwrap().visible);
    scene.set_vehicle_effects(false, false);
    assert_eq!(*seen.lock().unwrap(), vec![[true, false], [false, false]]);
    assert!(scene.effects_dirty, "disabling also needs a refresh of frozen buffers");
    scene.effects_dirty = false;
    scene.set_spark_style(crate::settings::SparkStyle::RestoredExperimental);
    assert!(scene.effects_dirty, "a style change must refresh frozen sprite and streak buffers");
}

#[test]
fn the_rear_view_mirror_reaches_the_driving_scene_through_the_wrapper() {
    struct Mirror;
    impl Scene for Mirror {
        fn title(&self) -> String {
            String::new()
        }
        fn init(&mut self, _: &mut dyn RenderBackend) -> Result<()> {
            Ok(())
        }
        fn update(&mut self, _: &mut dyn RenderBackend, _: &ActionState, _: f32) {}
        fn frame(&mut self, _: f32) -> (FrameParams, &[Instance]) {
            unreachable!()
        }
        fn rear_view(&mut self, _: f32) -> Option<(FrameParams, &[Instance])> {
            Some((flat_frame(), &[]))
        }
    }
    let mut scene = Pausable::new(Box::new(Mirror), PauseFlag::default());
    assert!(scene.rear_view(2.0).is_some(), "a driving scene's mirror must not be dropped by the wrapper");
}

#[test]
fn global_sound_events_pass_through_play_wrapper_once_and_never_replay_after_loading_or_pause() {
    use crate::audio::CommonEvent::{SpeedbreakerBegin, SpeedbreakerEnd};
    use std::sync::Mutex;
    struct Events(Arc<Mutex<Vec<crate::audio::CommonEvent>>>);
    impl Scene for Events {
        fn title(&self) -> String {
            String::new()
        }
        fn init(&mut self, _: &mut dyn RenderBackend) -> Result<()> {
            Ok(())
        }
        fn update(&mut self, _: &mut dyn RenderBackend, _: &ActionState, _: f32) {}
        fn frame(&mut self, _: f32) -> (FrameParams, &[Instance]) {
            unreachable!()
        }
        fn take_common_sounds(&mut self) -> Vec<crate::audio::CommonEvent> {
            std::mem::take(&mut *self.0.lock().unwrap())
        }
    }
    let queue = Arc::new(Mutex::new(vec![SpeedbreakerBegin, SpeedbreakerEnd]));
    let pause = PauseFlag::default();
    let conceal = ConcealFlag::default();
    let mut scene = Pausable::new(Box::new(Events(queue.clone())), pause.clone()).with_conceal(conceal.clone());
    assert_eq!(scene.take_common_sounds(), vec![SpeedbreakerBegin, SpeedbreakerEnd]);
    assert!(scene.take_common_sounds().is_empty());
    for hidden in [false, true] {
        pause.set(!hidden);
        conceal.set(hidden);
        queue.lock().unwrap().push(SpeedbreakerBegin);
        assert!(scene.take_common_sounds().is_empty());
        pause.set(false);
        conceal.set(false);
        assert!(scene.take_common_sounds().is_empty());
        queue.lock().unwrap().push(SpeedbreakerEnd);
        assert_eq!(scene.take_common_sounds(), vec![SpeedbreakerEnd]);
    }
}

#[test]
fn paused_car_shading_change_refreshes_without_advancing_simulation() {
    use crate::app::test_backend::NullBackend;
    use crate::settings::CarShading;
    use std::sync::Mutex;
    #[derive(Default)]
    struct Seen {
        wanted: Option<CarShading>,
        applied: Option<CarShading>,
        refreshes: usize,
    }
    struct Observed(Arc<Mutex<Seen>>);
    impl Scene for Observed {
        fn title(&self) -> String {
            String::new()
        }
        fn init(&mut self, _: &mut dyn RenderBackend) -> Result<()> {
            Ok(())
        }
        fn update(&mut self, _: &mut dyn RenderBackend, _: &ActionState, _: f32) {
            panic!("paused material refresh must not advance simulation");
        }
        fn frame(&mut self, _: f32) -> (FrameParams, &[Instance]) {
            (flat_frame(), &[])
        }
        fn set_car_shading(&mut self, mode: CarShading) {
            self.0.lock().unwrap().wanted = Some(mode);
        }
        fn refresh_effects(&mut self, _: &mut dyn RenderBackend) {
            let mut state = self.0.lock().unwrap();
            state.applied = state.wanted;
            state.refreshes += 1;
        }
    }
    let flag = PauseFlag::default();
    flag.set(true);
    let seen = Arc::new(Mutex::new(Seen::default()));
    let mut paused = Pausable::new(Box::new(Observed(seen.clone())), flag);
    let mut renderer = NullBackend::new(crate::settings::test_caps::native());
    paused.set_car_shading(CarShading::Original);
    paused.update(&mut renderer, &ActionState::default(), 1.0 / 240.0);
    assert_eq!(seen.lock().unwrap().applied, Some(CarShading::Original));
    paused.update(&mut renderer, &ActionState::default(), 1.0 / 240.0);
    assert_eq!(seen.lock().unwrap().refreshes, 1, "the paused refresh is consumed once");
}

#[test]
fn the_paused_finish_camera_advances_and_invalidates_the_frozen_frame() {
    use crate::app::test_backend::NullBackend;
    use std::sync::atomic::{AtomicUsize, Ordering};
    struct Camera(Arc<AtomicUsize>);
    impl Scene for Camera {
        fn title(&self) -> String {
            String::new()
        }
        fn init(&mut self, _: &mut dyn RenderBackend) -> Result<()> {
            Ok(())
        }
        fn update(&mut self, _: &mut dyn RenderBackend, _: &ActionState, _: f32) {
            panic!("finish presentation must not advance physics");
        }
        fn frame(&mut self, _: f32) -> (FrameParams, &[Instance]) {
            (flat_frame(), &[])
        }
        fn advance_presentation(&mut self, _: f32) -> bool {
            self.0.fetch_add(1, Ordering::Relaxed) == 0
        }
        fn menu_frame(&self) -> bool {
            true
        }
    }
    let ticks = Arc::new(AtomicUsize::new(0));
    let paused = PauseFlag::default();
    paused.set(true);
    let conceal = ConcealFlag::default();
    let mut scene = Pausable::new(Box::new(Camera(ticks.clone())), paused).with_conceal(conceal.clone());
    let mut renderer = NullBackend::new(crate::settings::test_caps::native());
    scene.update(&mut renderer, &ActionState::default(), 1.0 / 60.0);
    assert!(!scene.menu_frame(), "a moving finish camera must redraw the world");
    scene.update(&mut renderer, &ActionState::default(), 1.0 / 60.0);
    assert!(scene.menu_frame(), "the settled camera may reuse its frame");
    conceal.set(true);
    scene.update(&mut renderer, &ActionState::default(), 1.0 / 60.0);
    assert_eq!(ticks.load(Ordering::Relaxed), 2, "loading must not consume finish presentation");
}

/// A wet night in a chase, as the world leaves it in the renderer: the last frame's values, for good.
struct Downpour;
impl Scene for Downpour {
    fn title(&self) -> String {
        String::new()
    }
    fn init(&mut self, _: &mut dyn RenderBackend) -> Result<()> {
        Ok(())
    }
    fn update(&mut self, _: &mut dyn RenderBackend, _: &ActionState, _: f32) {}
    fn frame(&mut self, _: f32) -> (FrameParams, &[Instance]) {
        unreachable!()
    }
    fn prepare_frame(&mut self, renderer: &mut dyn RenderBackend, _: f32) {
        renderer.set_surface_water(SOAKED);
        renderer.set_night_blend(Some(1.0));
        renderer.set_sky_state(blackbox_gfx::SkyState { night_amount: 1.0, fog: 0.5, ..Default::default() });
        renderer.set_colour_look(blackbox_gfx::ColourLook { weight: 1.0, brightness: 1.4, ..Default::default() });
    }
}

const SOAKED: blackbox_gfx::SurfaceWater = blackbox_gfx::SurfaceWater {
    dampness: 1.0,
    pooling: 1.0,
    time: 40.0,
    rain: 1.0,
    car_rain: 1.0,
    car_wet: 1.0,
    car_flow: 3.0,
    drying: 0.0,
};

#[test]
fn every_menu_has_its_own_surroundings_and_the_world_has_its_back_in_its_first_frame() {
    let flag = PauseFlag::default();
    let mut world = Pausable::new(Box::new(Downpour), flag.clone());
    let mut renderer = crate::app::test_backend::NullBackend::new(crate::settings::test_caps::native());
    let mut surroundings = |scene: &mut dyn Scene| {
        scene.prepare_frame(&mut renderer, 1.5);
        renderer.surroundings.clone()
    };
    let outside = surroundings(&mut world);
    assert_eq!((outside.water, outside.night), (SOAKED, Some(1.0)));
    let menus: [Box<dyn Scene>; 2] =
        [Box::new(MenuScene::default()), Box::new(Pausable::new(Box::new(MenuScene::default()), flag.clone()))];
    for mut menu in menus {
        assert_eq!(surroundings(menu.as_mut()), indoors(), "the night, the rain and the fog stay outside");
        assert_eq!(menu.frame(1.5).0.scattering, None, "the air of a room is clear");
        assert_eq!(surroundings(&mut world), outside, "back at once outside");
    }
    flag.set(true);
    assert_eq!(surroundings(&mut world), outside, "a paused world keeps its night and its rain");
}

fn indoors() -> crate::app::test_backend::Surroundings {
    crate::app::test_backend::Surroundings { night: Some(0.0), ..Default::default() }
}
