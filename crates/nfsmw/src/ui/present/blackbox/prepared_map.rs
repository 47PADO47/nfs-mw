//! Prepare the free-roam map's one large upload before the player opens it. The presenter still issues
//! the upload at the original draw, falling back to the normal path if the job is late or unavailable.

use std::sync::{Arc, Weak};

use blackbox_tpk::{Texture, decode_rgba8};

use super::{BlackboxPresenter, Image, OwnedPatch, UiAssets, id_of, patch};
use crate::ui::Job;
use crate::ui::late_textures::TextureRef;

/// At most one prepared picture, up to the joined map's 6144-pixel limit.
const MAX_PIXELS: u64 = 6144 * 6144;

pub(super) struct Pending {
    assets: Weak<UiAssets>,
    key: u32,
    job: Option<Job<Option<Ready>>>,
}

struct Ready {
    patch: OwnedPatch,
    /// The joined world can be rebuilt with new pixels under the same name.
    source: Option<Weak<Texture>>,
}

impl Ready {
    fn decode(assets: &UiAssets, key: u32) -> Option<Self> {
        let t = assets.map_texture(key)?;
        if u64::from(t.width) * u64::from(t.height) > MAX_PIXELS {
            return None;
        }
        let image = Image { width: t.width, height: t.height, rgba: decode_rgba8(&t)?, blend: t.alpha_blend };
        let source = match t {
            TextureRef::Stock(_) => None,
            TextureRef::Late(t) => Some(Arc::downgrade(&t)),
        };
        Some(Self { patch: patch(id_of(key), image), source })
    }

    fn current(self, texture: TextureRef<'_>) -> Option<OwnedPatch> {
        match (self.source, texture) {
            (None, TextureRef::Stock(_)) => Some(self.patch),
            (Some(old), TextureRef::Late(t)) if old.as_ptr() == Arc::as_ptr(&t) => Some(self.patch),
            _ => None,
        }
    }
}

impl BlackboxPresenter {
    /// Remember the key even after upload, so the common case only compares its identity.
    pub(crate) fn prepare_map(&mut self, assets: &Arc<UiAssets>, key: u32) {
        if self.map.as_ref().is_some_and(|p| p.key == key && p.assets.as_ptr() == Arc::as_ptr(assets)) {
            return;
        }
        let job = (!self.uploaded.contains(&key)).then(|| {
            let assets = assets.clone();
            Job::spawn("world-map-upload", move || Ready::decode(&assets, key))
        });
        self.map = Some(Pending { assets: Arc::downgrade(assets), key, job });
    }

    pub(super) fn take_map(&mut self, assets: &UiAssets, key: u32) -> Option<OwnedPatch> {
        let map = self.map.as_mut()?;
        if map.key != key || !std::ptr::eq(map.assets.as_ptr(), assets) {
            return None;
        }
        let ready = map.job.take()?.take().flatten()?;
        ready.current(assets.map_texture(key)?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use blackbox_feng::fe_hash_upper;
    use nfsmw_career::regions::MapVariant;
    use std::time::{Duration, Instant};

    #[test]
    fn a_rebuilt_map_cannot_pick_up_the_previous_pixels() {
        use blackbox_tpk::{Level, PixelFormat, TextureSource};

        let assets = UiAssets::empty();
        let name = "TRACK_MAP_JOINED";
        let key = fe_hash_upper(name);
        let texture = |colour: u8| {
            let rgba = [colour, 51, 0, 128].repeat(16);
            let level = Level { width: 4, height: 4, rgba };
            let mut t = TextureSource::from_rgba(name, level, PixelFormat::Dxt5, 1).unwrap().into_texture();
            t.name_hash = key;
            t
        };
        assets.add_textures([texture(64)]);
        let old = Ready::decode(&assets, key).unwrap();
        assets.remove_textures(&[key]);
        assert!(Ready::decode(&assets, key).is_none());
        assets.add_textures([texture(255)]);
        let new = Ready::decode(&assets, key).unwrap();
        assert!(old.current(assets.map_texture(key).unwrap()).is_none());
        let patch_now = new.current(assets.map_texture(key).unwrap()).unwrap();
        assert_eq!(patch_now.rgba, patch(id_of(key), assets.image(key).unwrap()).rgba);
    }

    #[test]
    #[ignore = "needs the game (set NFSMW_GAME_DIR)"]
    fn installed_map_worker_matches_the_first_draw_for_each_stage() {
        let dir = game_install::GameDir::open(std::env::var_os("NFSMW_GAME_DIR").unwrap()).unwrap();
        let assets = Arc::new(UiAssets::load(&dir).unwrap());
        let mut presenter = BlackboxPresenter::default();
        for variant in [MapVariant::Full, MapVariant::Unlock1, MapVariant::Unlock2] {
            let key = fe_hash_upper(variant.world_map_texture());
            presenter.prepare_map(&assets, key);
            assert!(presenter.take_map(&assets, key ^ 1).is_none());
            assert!(presenter.take_map(&UiAssets::empty(), key).is_none());
            let expected = patch(id_of(key), assets.image(key).expect("installed map"));
            let job = presenter.map.as_mut().unwrap().job.as_mut().expect("map fits the budget");
            let start = Instant::now();
            let ready = loop {
                if let Some(result) = job.take() {
                    break result.expect("map decoded").patch;
                }
                assert!(start.elapsed() < Duration::from_secs(10));
                std::thread::yield_now();
            };
            assert_eq!(ready.id, expected.id);
            assert_eq!(ready.size, expected.size);
            assert_eq!(ready.rgba, expected.rgba);
        }
    }
}
