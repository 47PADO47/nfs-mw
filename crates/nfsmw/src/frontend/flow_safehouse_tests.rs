use std::sync::{
    Arc,
    atomic::{AtomicUsize, Ordering},
};

use super::*;
use crate::career::{Career, CareerData, CareerHandle};
use crate::frontend::flow_movie_tests::{Rig, install_rig};
use crate::frontend::ids::screen;
use crate::frontend::logic::{Command, QuitTo};
use crate::scenes::world::DayClock;
use crate::viewer::Scene;

struct WorldProbe {
    race: bool,
    finale: bool,
    pursuit: bool,
    prepared: Arc<AtomicUsize>,
}
impl Scene for WorldProbe {
    fn title(&self) -> String {
        "synthetic world".into()
    }
    fn init(&mut self, _: &mut dyn blackbox_gfx::RenderBackend) -> anyhow::Result<()> {
        Ok(())
    }
    fn update(&mut self, _: &mut dyn blackbox_gfx::RenderBackend, _: &crate::input::ActionState, _: f32) {}
    fn frame(&mut self, _: f32) -> (blackbox_gfx::FrameParams, &[blackbox_gfx::Instance]) {
        unreachable!()
    }
    fn final_pursuit_active(&self) -> bool {
        self.finale
    }
    fn race_active(&self) -> bool {
        self.race
    }
    fn answer_race(&mut self, answer: crate::viewer::RaceAnswer) -> bool {
        self.race && answer == crate::viewer::RaceAnswer::Abandon
    }
    fn pursuit_feed(&self) -> Option<crate::audio::PursuitFeed> {
        self.pursuit.then_some(crate::audio::PursuitFeed { heat: 3, ..Default::default() })
    }
    fn prepare_safe_house(&mut self) -> bool {
        self.prepared.fetch_add(1, Ordering::Relaxed);
        true
    }
    fn career_clock(&self) -> Option<DayClock> {
        let mut clock = DayClock::new(Default::default());
        clock.set_story_phase(0.37);
        Some(clock)
    }
}

/// Moves the career to the race stage `bin` (16 is the prologue).
fn stage(fe: &Frontend, bin: u8) {
    fe.career.with(|career| {
        career.settings.stage = bin;
        career.blacklist = nfsmw_career::blacklist::Blacklist::new(career.data.bins.clone(), bin).unwrap();
    });
}

fn rig() -> Rig {
    let mut rig = install_rig().expect("installed menus");
    let data = CareerData::load(&rig.fe.dir).unwrap();
    let mut career = Career::new("synthetic", Arc::new(data), &Default::default()).unwrap();
    career.settings.stage = 15;
    career.blacklist = nfsmw_career::blacklist::Blacklist::new(career.data.bins.clone(), 15).unwrap();
    assert_eq!(career.stage(), 15, "the shortcut fixture must be past the prologue");
    rig.fe.career = CareerHandle::shared();
    rig.fe.career.set(career);
    rig.fe.career.begin_play();
    rig.fe.origin = QuitTo::Career;
    rig.fe.save = false;
    rig.fe.profiles = None;
    rig
}

#[test]
#[ignore = "requires installed menu/career tables; set NFSMW_GAME_DIR"]
fn batch12_pause_safe_house_rechecks_context_then_enters_the_room() {
    let _guard = crate::career::SHARED_CAREER_TEST.lock().unwrap_or_else(|e| e.into_inner());
    for pursuit in [false, true] {
        let mut rig = rig();
        let prepared = Arc::new(AtomicUsize::new(0));
        rig.with(|fe, host, env| {
            assert!(fe.replace_scene(
                host,
                Box::new(WorldProbe { finale: false, race: true, pursuit, prepared: prepared.clone() }),
                false
            ));
            fe.stage = Stage::Paused;
            assert_eq!(fe.pause_safe_house(host), Some(true), "a career race can be given up for the safe house");
            assert!(fe.replace_scene(
                host,
                Box::new(WorldProbe { finale: false, race: false, pursuit, prepared: prepared.clone() }),
                false
            ));
            if pursuit {
                assert_eq!(fe.pause_safe_house(host), None, "the original leaves the shortcut out in a pursuit");
                fe.apply(vec![Command::JumpToSafeHouse], host, env);
                assert_eq!(prepared.load(Ordering::Relaxed), 0, "and a command for it does nothing");
                return;
            }
            assert_eq!(fe.pause_safe_house(host), Some(true));
            fe.apply(vec![Command::JumpToSafeHouse], host, env);
            assert_eq!(fe.stage, Stage::Menus);
            assert!(fe.in_safe_house && fe.career.is_prelude() && fe.career.is_active());
            assert_eq!(fe.screens.top(), Some(screen::MAIN_MENU_SUB));
            assert_eq!(prepared.load(Ordering::Relaxed), 1, "the old world's pending chase was handled once");
            let parked_phase = fe.parked_career_clock.as_ref().unwrap().sun_phase();
            assert_eq!(parked_phase, 0.37, "entering an ordinary safe house preserves the sun phase");
            fe.advance_parked_career_clock(5.0, false);
            let resumed_phase = fe.parked_career_clock.as_ref().unwrap().sun_phase();
            assert_ne!(resumed_phase, parked_phase, "the sun moves while the safe house menu is open");
            fe.apply(vec![Command::JumpToSafeHouse], host, env);
            assert_eq!(prepared.load(Ordering::Relaxed), 1, "repeated commands cannot repeat the jump");

            // Leave with the camera at rest. The second jump restores the actual parked scene.
            let entry = fe.camera.pose().expect("safe house entry").eye();
            fe.camera.advance(4.0);
            let rest = fe.camera.pose().unwrap().eye();
            assert!(rest.distance(entry) > 1.0);
            fe.career.set_prelude(false);
            fe.in_safe_house = false;
            let world = WorldProbe { finale: false, race: false, pursuit: false, prepared: prepared.clone() };
            assert!(fe.replace_scene(host, Box::new(world), true));
            fe.stage = Stage::Paused;
            fe.apply(vec![Command::JumpToSafeHouse], host, env);
            assert_eq!(prepared.load(Ordering::Relaxed), 2);
            assert_eq!(fe.screens.top(), Some(screen::MAIN_MENU_SUB));
            assert!(fe.camera.pose().unwrap().eye().distance(entry) < 1e-3);
        });
    }
    CareerHandle::shared().clear();
}

#[test]
#[ignore = "requires installed menu packages; set NFSMW_GAME_DIR"]
fn batch12_garage_loading_stays_visible_and_back_requires_release() {
    let mut rig = install_rig().expect("installed menus");
    let mut overlay = crate::garage::Overlay::default();
    rig.with(|fe, host, env| {
        fe.menu_garage = true;
        fe.menu_garage_requested = true;
        fe.latch = true;
        fe.garage_loading_frame(0.2, blackbox_feng::runtime::pad::BACK, host, env, &mut overlay);
        assert_eq!(fe.screens.top(), Some(crate::frontend::garage_ui::Page::Manager.package()));
        assert!(fe.menu_garage_requested && host.hold_capture);
        fe.garage_loading_frame(0.2, 0, host, env, &mut overlay);
        let text = crate::i18n::text("garage-preview-loading-catalog", &crate::i18n::Args::new());
        for device in [crate::input::InputDevice::Keyboard, crate::input::InputDevice::Xbox] {
            let pages = fe.screens.presented(&crate::input::Bindings::default(), device);
            let tree = &pages.last().unwrap().tree;
            assert!(
                tree.nodes.iter().any(|node| node.text.as_deref() == Some(text.as_str())),
                "metadata loading stays within the native My Cars caption"
            );
            assert!(tree.nodes.iter().any(|node| node.visible && node.text.as_deref() == Some("Back")));
        }
        fe.garage_loading_frame(0.2, blackbox_feng::runtime::pad::BACK, host, env, &mut overlay);
        assert!(!fe.menu_garage_requested && !overlay.menu_requested);
        assert_eq!(fe.screens.top(), Some(screen::MAIN_MENU));
    });
}

#[test]
#[ignore = "requires installed menu/career tables; set NFSMW_GAME_DIR"]
fn installed_pause_follows_the_career_and_a_bust_opens_the_restart_menu() {
    use blackbox_feng::runtime::pad;
    let _guard = crate::career::SHARED_CAREER_TEST.lock().unwrap_or_else(|e| e.into_inner());
    let mut rig = rig();
    let prepared = Arc::new(AtomicUsize::new(0));
    rig.with(|fe, host, env| {
        assert!(fe.replace_scene(
            host,
            Box::new(WorldProbe { finale: false, race: true, pursuit: false, prepared }),
            false
        ));
        let race = fe.pause_context(host);
        assert!(race.free_roam && race.safe_house == Some(true) && !race.busted);
        stage(fe, 16);
        let prologue = fe.pause_context(host);
        assert!(!prologue.free_roam && prologue.safe_house.is_none() && prologue.tuning.is_none());
        stage(fe, 15);

        fe.open_restart_menu(host, env);
        assert_eq!(fe.stage, Stage::Paused);
        assert_eq!(fe.screens.top(), Some(screen::PAUSE_MENU));
        let mut hold = |fe: &mut Frontend, mask: u32, frames: usize| {
            for _ in 0..frames {
                let commands = fe.screens.update(1.0 / 60.0, mask, env);
                fe.apply(commands, host, env);
            }
        };
        hold(fe, 0, 90);
        for button in [pad::BACK, pad::START] {
            hold(fe, button, 2);
            hold(fe, 0, 60);
            assert_eq!(fe.stage, Stage::Paused, "the restart menu cannot be left");
        }
        // Restart, Jump to Safe House, Quit to Free Roam: OK gives the race up and the game goes on.
        for button in [pad::RIGHT, pad::RIGHT, pad::ACCEPT] {
            hold(fe, button, 2);
            hold(fe, 0, 60);
        }
        assert_eq!(fe.screens.top(), Some(screen::DIALOG), "leaving a race asks first");
        for button in [pad::LEFT, pad::ACCEPT] {
            hold(fe, button, 2);
            hold(fe, 0, 60);
        }
        assert_eq!(fe.stage, Stage::Playing, "free roam goes on");
    });
    CareerHandle::shared().clear();
}

#[test]
fn world_map_from_pause_keeps_the_world_frozen_and_returns_to_pause() {
    use crate::frontend::world_map::{Chrome, MapInput, PlacedBlip, WorldMapOverlay, control};
    use crate::input::{Bindings, InputDevice};
    let Some(mut rig) = install_rig() else { return };
    rig.with(|fe, host, env| {
        fe.stage = Stage::Playing;
        fe.pause(host, env);
        for _ in 0..90 {
            let commands = fe.screens.update(1.0 / 60.0, 0, env);
            fe.apply(commands, host, env);
        }
        assert!(fe.screens.offers_pause_map());
        let mut overlay = WorldMapOverlay::default();
        control::open(fe, &mut overlay, host, env);
        assert!(fe.paused.get() && overlay.from_pause);
        overlay.blips = vec![PlacedBlip { style: crate::hud::SAFE_HOUSE, world: [20.0; 2], map: [0.5; 2] }];
        let pad = MapInput { pad_delta: Some([0.0; 2]), ..Default::default() };
        for _ in 0..90 {
            control::step(fe, &mut overlay, pad, 1.0 / 60.0, Chrome::Original, host, env);
        }
        let pages = fe.screens.presented(&Bindings::default(), InputDevice::Xbox);
        let tree = &pages.last().unwrap().tree;
        assert!(
            tree.nodes
                .iter()
                .any(|node| node.visible && node.text.as_deref().is_some_and(|s| s.eq_ignore_ascii_case("Set GPS")))
        );
        let back = MapInput { back: true, ..pad };
        control::step(fe, &mut overlay, back, 1.0 / 60.0, Chrome::Original, host, env);
        assert!(fe.paused.get() && !overlay.open);
        assert_eq!(fe.screens.top(), Some(screen::PAUSE_MENU));
        assert_eq!(fe.stage, Stage::Paused);
    });
}

#[test]
#[ignore = "requires installed menu/career tables; set NFSMW_GAME_DIR"]
fn installed_replayed_final_pursuit_has_no_roam_or_safe_house_exit() {
    let _guard = crate::career::SHARED_CAREER_TEST.lock().unwrap_or_else(|e| e.into_inner());
    let mut rig = rig();
    rig.with(|fe, host, _| {
        let prepared = Arc::new(AtomicUsize::new(0));
        fe.career.with(|career| career.settings.flags.insert(nfsmw_career::settings::Flags::CAREER_COMPLETE));
        assert!(fe.replace_scene(
            host,
            Box::new(WorldProbe { race: true, finale: true, pursuit: false, prepared }),
            false
        ));
        let ctx = fe.pause_context(host);
        assert!(ctx.race && !ctx.free_roam && ctx.safe_house.is_none());
        assert_eq!(ctx.quit, QuitTo::Career);
    });
}
