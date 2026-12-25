//! The installed world with the player's car in it, ready to drive, without a renderer.

use crate::app::test_backend::NullBackend;
use crate::input::ActionState;
use crate::scenes::world::drive::STEP;
use crate::scenes::world::{DriveOptions, Options, WorldScene};
use crate::viewer::Scene;

/// How long a frame waits while a test only waits for the world or the race to load.
pub const FRAME_FOR_LOADERS: std::time::Duration = std::time::Duration::from_millis(1);

pub fn loaded_world() -> (WorldScene, NullBackend) {
    loaded_world_for("CARRERAGT")
}

pub fn loaded_world_for(player: &str) -> (WorldScene, NullBackend) {
    let dir = game_install::GameDir::open(std::env::var_os("NFSMW_GAME_DIR").expect("NFSMW_GAME_DIR")).unwrap();
    let mut scene = WorldScene::open(
        &dir,
        Options {
            at: Some([2151.0, 1399.0]),
            height: 40.0,
            heading: 45.0,
            pitch: -20.0,
            fog_distance: 1500.0,
            wait_for_load: true,
            drive: Some(DriveOptions { car: player.into(), script: None }),
        },
    )
    .unwrap();
    let mut renderer = NullBackend::new(crate::settings::test_caps::native());
    scene.init(&mut renderer).unwrap();
    let input = ActionState::default();
    let mut ready = false;
    for _ in 0..20_000 {
        scene.update(&mut renderer, &input, STEP);
        if scene.ready() {
            ready = true;
            break;
        }
        // The loader threads work in real time, and these frames take none.
        std::thread::sleep(FRAME_FOR_LOADERS);
    }
    assert!(ready, "installed world did not finish loading");
    scene.set_session_rules(crate::scenes::world::session_rules::SessionRules {
        seed: Some(crate::scenes::world::ai::streams::WORLD_SEED),
        ..Default::default()
    });
    (scene, renderer)
}
