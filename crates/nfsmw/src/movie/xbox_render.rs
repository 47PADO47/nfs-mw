//! Same-frame native renderer comparison with a player's own imported movies.

use super::{MovieScene, Scene, UiOutput, compose};
use anyhow::{Context, Result, ensure};
use blackbox_render::{Renderer, RendererOptions};
use game_install::GameDir;
use nfsmw_data::xbox_movies::MOD_ID;
use std::{
    env,
    path::PathBuf,
    thread,
    time::{Duration, Instant},
};

#[test]
#[ignore = "Vulkan and imported movies required"]
fn xbox_movie_picture_pair() -> Result<()> {
    let folder = |key| env::var_os(key).map(PathBuf::from).with_context(|| format!("set {key}"));
    let mut dir = GameDir::open(folder("NFSMW_GAME_DIR")?)?;
    let out = folder("NFSMW_MOVIE_SHOTS")?;
    let name = env::var("NFSMW_MOVIE_NAME").unwrap_or_else(|_| "blacklist_01".into());
    let last: u32 = env::var("NFSMW_MOVIE_FRAME").unwrap_or_else(|_| "120".into()).parse()?;
    let size = match env::var("NFSMW_MOVIE_4K").as_deref() {
        Ok("1") => (3840, 2160),
        _ => (1920, 1080),
    };
    let mut renderer = Renderer::headless(
        size,
        RendererOptions {
            backend: blackbox_gfx::GraphicsApi::Vulkan,
            vsync: false,
            force_fallback_adapter: false,
            pipeline_cache_dir: None,
        },
    )?;
    for label in ["pc", "xbox"] {
        if label == "xbox" {
            dir.add_overlay(MOD_ID, folder("NFSMW_XBOX_FILES")?, -100)?;
        }
        let mut scene = MovieScene::open(&dir, &name, 0.)?;
        let start = Instant::now();
        let mut target = None;
        while target.is_none() {
            ensure!(start.elapsed() < Duration::from_secs(30), "picture timed out");
            scene.playback.advance(0.);
            if scene.playback.loaded() {
                target = scene.playback.picture();
            }
            thread::sleep(Duration::from_millis(5));
        }
        // The queue is bounded. Pace the consumer, asserting the movie produced every
        // frame so that an overloaded run cannot silently compare different moments.
        for index in 1..=last {
            thread::sleep(Duration::from_millis(34));
            let middle = (index as f64 + 0.5) * 1001. / 30000.;
            scene.playback.advance((middle - scene.playback.elapsed()) as f32);
            target = scene.playback.picture();
            ensure!(target.as_ref().is_some_and(|p| p.rgba.is_some()), "missed a movie frame");
        }
        let picture = target.context("no picture")?;
        println!("{label} frame {last} from {:?}", picture.size);
        ensure!((picture.size[1] > 512) == (label == "xbox"), "wrong movie source");
        let mut ui = UiOutput::default();
        compose(&mut ui, picture, size.0 as f32, size.1 as f32, 1.);
        for patch in &ui.patches {
            renderer.update_ui_texture(&patch.as_patch());
        }
        renderer.set_ui_layer(ui.layer.take().context("missing movie layer")?);
        let (params, instances) = scene.frame(16. / 9.);
        renderer.render(&params, instances)?;
        let image = renderer.read_output().context("missing Vulkan capture")??;
        let file = out.join(format!("{name}-{last}-{label}.png"));
        crate::app::save_picture(&file, size, &image.rgba, &format!("{name} frame {last} {label}"))?;
    }
    Ok(())
}
