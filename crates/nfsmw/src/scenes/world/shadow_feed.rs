//! Shadow candidates from resident geometry, including tiles outside the camera's drawn set.
//!
//! Nearly all of the resident geometry is static, so its caster list is built once per scenery change
//! ([`statics`]); a frame only appends the casters that can move: props, fragments, traffic and the player's car.
use super::WorldScene;
use super::resident::Placed;
use super::scenery_groups::SceneryGroups;
use super::visibility::{self, NOT_A_PROP};
use blackbox_gfx::{Instance, RenderBackend};

mod cache;
pub(super) mod cars;
mod rig;
mod statics;

use statics::Eligibility;

/// The sun-shadow casters for the current frame, and whether the renderer draws shadows from them.
#[derive(Default)]
pub(super) struct ShadowFeed {
    /// The static casters (`statics.value.fixed_len` of them, sorted by mesh), then this frame's moving ones.
    pub casters: Vec<Instance>,
    /// True once the renderer reads `casters` for its sun shadows, so the frame lists need not carry
    /// the off-camera casters.
    pub fed: bool,
    /// The traffic cars without per-view detail, shared by the shadow casters and the car environment capture of one
    /// frame (`update.rs` invalidates it once both have run).
    pub cars: cars::SharedCars,
    /// The static part of `casters`, and what it was built for.
    statics: cache::Cached<statics::Statics>,
    /// The car lighting rig the renderer has.
    rig: rig::RigMemory,
    /// Whether fixture emission was copied onto the casters last frame, so the kept static part must be reset.
    lit: bool,
}

impl ShadowFeed {
    /// Rebuilds the static casters from `placed` unless the scenery is the one they were built for. Returns whether
    /// it did; `placed` is not read otherwise.
    fn refresh_statics<'a>(
        &mut self,
        revision: u64,
        groups: &SceneryGroups,
        eligible: Eligibility,
        placed: impl Iterator<Item = &'a Placed>,
    ) -> bool {
        let casters = &mut self.casters;
        self.statics.refresh(revision, groups, eligible.bits(), |statics| statics.build(placed, eligible, casters))
    }
}

impl WorldScene {
    /// Apply a changed mode to existing actors, including detached cargo snapshots.
    pub(super) fn update_car_shading(&mut self, renderer: &mut dyn RenderBackend) {
        if let Some(drive) = self.players.lead_mut() {
            let replacements = drive.set_car_shading(renderer, self.car_shading, self.sun.to_sun());
            self.residency.world_parts().1.remap_fragment_meshes(&replacements);
        }
        if let Some(traffic) = &mut self.traffic {
            traffic.reshade(renderer, self.car_shading, self.sun.to_sun(), self.residency.world_parts().1);
        }
        // Uploading the cars' materials set the renderer's rig.
        self.shadow_feed.rig.forget();
    }

    pub(super) fn update_shadow_casters(&mut self, renderer: &mut dyn RenderBackend) {
        let _trace = blackbox_trace::scope("World: prepare shadow casters");
        let _span = bevy_log::info_span!("world::shadow_feed").entered();
        let settings = renderer.render_experiments();
        self.car_environment.enabled = settings.per_car_environment && !self.car_shading.is_original();
        if self.car_shading.is_original() {
            let rig = crate::scenes::car::original_lighting::gameplay(self.sun.to_sun(), self.car_specular_scale());
            self.shadow_feed.rig.send(renderer, &rig);
        }
        if !self.car_shading.is_original() {
            let mut rig = crate::scenes::car::lighting::world_rig(
                self.sun.to_sun(),
                settings.weather_car_lighting.then(|| self.surface_light()).flatten(),
            );
            // The sky probe replaces the rig's ambient fills, so the light the moon gave up comes in as ambient.
            if settings.weather_car_lighting && settings.car_skylight {
                rig.ambient += self.moon_fill() + self.storm.ambient();
            }
            self.shadow_feed.rig.send(renderer, &rig);
        }
        self.shadow_feed.fed = false;
        if !needs_casters(&settings) {
            self.shadow_feed.casters.clear();
            self.shadow_feed.statics.invalidate();
            renderer.set_shadow_casters(None);
            return;
        }
        self.shadow_feed.refresh_statics(
            self.residency.visual_revision(),
            &self.scenery_groups,
            Eligibility { min_radius: settings.shadow_caster_min_radius, detail: self.detail.settings.world },
            self.residency.shadow_placed(),
        );
        let lens = self.gameplay_lens(renderer.aspect_ratio());
        let sway = blackbox_scenery::sway::SwayFrame {
            phase: blackbox_scenery::layout::MOST_WANTED.sway.phase(self.clock),
            axis: self.wind.axis(0, lens.position, lens.forward).to_array(),
        };
        let feed = &mut self.shadow_feed;
        let fixed = feed.statics.value.fixed_len;
        feed.casters.truncate(fixed);
        let props = self.residency.props();
        feed.statics.value.push_props(props, &mut feed.casters);
        feed.statics.value.push_swaying(&sway, &mut feed.casters);
        props.fragment_instances(&mut feed.casters);
        self.mesh_animations.place(&self.residency, &mut feed.casters);
        if let Some(traffic) = &self.traffic {
            feed.casters.extend_from_slice(feed.cars.get(traffic, cars::User::Shadows));
        }
        if let Some(drive) = self.players.lead() {
            drive.instances(&mut feed.casters);
        }
        // The static casters are already sorted; only what this frame added needs it.
        visibility::sort_by_mesh(&mut feed.casters[fixed..]);
        // Casters carry the drawn emission so a lit fixture keeps one instance slot for both passes.
        if feed.lit {
            feed.casters[..fixed].iter_mut().for_each(|caster| caster.emission = 0.0);
        }
        feed.lit = !self.fixture_emission.is_empty();
        super::local_lights::set_instance_emission(&mut feed.casters, &self.fixture_emission);
        feed.fed = renderer.capabilities().separate_shadow_casters;
        renderer.set_shadow_casters(Some(&feed.casters));
    }
}

/// Whether any shadow map reads the caster list: the sun's, or a local light's when local shadow slots exist.
fn needs_casters(settings: &blackbox_gfx::RenderExperiments) -> bool {
    let local = settings.local_lamps
        || settings.local_street_lights
        || settings.local_headlights
        || settings.local_traffic_headlights
        || (settings.moving_spill_shadows && (settings.local_tail_lights || settings.local_emergency_lights));
    settings.sun_shadows || (local && settings.local_shadow_count > 0)
}

#[cfg(test)]
fn stable_mesh<T: Copy>(lods: &[Option<T>; 4]) -> Option<T> {
    stable_lod(lods).map(|(_, mesh)| mesh)
}

/// The slot and mesh of [`stable_mesh`].
fn stable_lod<T: Copy>(lods: &[Option<T>; 4]) -> Option<(usize, T)> {
    lods.iter().enumerate().find_map(|(slot, mesh)| mesh.map(|mesh| (slot, mesh)))
}

fn admits_scenery(radius: f32, prop_id: u32, minimum: f32) -> bool {
    // Keep dynamic props, unknown radii, and the full-detail default intact.
    prop_id != NOT_A_PROP || minimum <= 0.0 || radius <= 0.0 || !radius.is_finite() || radius >= minimum
}

#[cfg(test)]
mod tests {
    use super::{Eligibility, ShadowFeed, stable_mesh};
    use crate::scenes::world::resident::Placed;
    use crate::scenes::world::scenery_groups::SceneryGroups;
    use blackbox_gfx::{InstanceKey, MeshHandle};

    #[test]
    fn scenery_detail_preserves_dynamic_props_and_the_full_detail_default() {
        assert!(super::admits_scenery(0.1, 0, 0.0));
        assert!(!super::admits_scenery(0.1, 0, 1.0));
        assert!(super::admits_scenery(0.1, 12, 1.0));
        assert!(super::admits_scenery(1.0, 0, 1.0));
        assert!(super::admits_scenery(f32::NAN, 0, 1.0));
        assert!(super::admits_scenery(0.0, 0, 1.0));
    }

    #[test]
    fn a_missing_coarse_lod_never_removes_a_detailed_caster() {
        assert_eq!(stable_mesh(&[Some(7), None, None, None]), Some(7));
        assert_eq!(stable_mesh(&[None, None, Some(9), None]), Some(9));
        assert_eq!(stable_mesh(&[Some(7), Some(8), Some(9), None]), Some(7));
        assert_eq!(stable_mesh::<u8>(&[None; 4]), None);
        assert_eq!(super::stable_lod(&[None, None, Some(9), None]), Some((2, 9)));
    }

    #[test]
    fn local_lights_feed_casters_only_with_shadow_slots() {
        let off = blackbox_gfx::RenderExperiments {
            sun_shadows: false,
            local_lamps: false,
            local_street_lights: false,
            local_headlights: false,
            local_traffic_headlights: false,
            experimental_night: true,
            local_shadow_count: 8,
            ..Default::default()
        };
        assert!(!super::needs_casters(&off), "night alone draws no shadow map");
        for spill in [
            blackbox_gfx::RenderExperiments { local_tail_lights: true, ..off },
            blackbox_gfx::RenderExperiments { local_emergency_lights: true, ..off },
        ] {
            assert!(!super::needs_casters(&spill));
            let active = blackbox_gfx::RenderExperiments { moving_spill_shadows: true, ..spill };
            assert!(super::needs_casters(&active));
            assert!(!super::needs_casters(&blackbox_gfx::RenderExperiments { local_shadow_count: 0, ..active }));
        }
        let street = blackbox_gfx::RenderExperiments { local_street_lights: true, ..off };
        assert!(super::needs_casters(&street));
        assert!(!super::needs_casters(&blackbox_gfx::RenderExperiments { local_shadow_count: 0, ..street }));
        assert!(super::needs_casters(&blackbox_gfx::RenderExperiments { sun_shadows: true, ..off }));
    }

    fn scenery(mesh: usize, index: u32) -> Placed {
        Placed {
            lods: [Some(MeshHandle::from_raw(mesh)), None, None, None],
            detailed: None,
            transform: glam::Mat4::from_translation(glam::Vec3::splat(index as f32)),
            bounds: blackbox_scene::Aabb::EMPTY,
            radius: 5.0,
            flags: 0,
            group: 0,
            prop: None,
            prop_id: 0,
            key: InstanceKey::new(1, index),
            original_shadow: false,
            casts_sun_shadow: true,
            spawner: None,
            parts: None,
            signal: None,
            sway_lods: 0,
        }
    }

    #[test]
    fn the_static_casters_are_rebuilt_only_when_the_scenery_changes() {
        let mut feed = ShadowFeed::default();
        let groups = SceneryGroups::default();
        let list = [scenery(3, 0), scenery(1, 1)];
        let walked = std::cell::Cell::new(0);
        let refresh = |feed: &mut ShadowFeed, revision, list: &[Placed]| {
            feed.refresh_statics(
                revision,
                &groups,
                Eligibility::default(),
                list.iter().inspect(|_| walked.set(walked.get() + 1)),
            )
        };
        assert!(refresh(&mut feed, 4, &list));
        assert_eq!(walked.get(), 2);
        assert_eq!(feed.casters.len(), 2);
        assert_eq!(feed.casters[0].mesh, MeshHandle::from_raw(1), "sorted by mesh");
        for _ in 0..3 {
            assert!(!refresh(&mut feed, 4, &list), "an unchanged revision does not rebuild");
        }
        assert_eq!(walked.get(), 2, "and does not walk the placed objects");
        assert!(refresh(&mut feed, 5, &list[..1]), "a changed revision rebuilds");
        assert_eq!(feed.casters.len(), 1);
    }

    #[test]
    #[ignore = "needs installed lighting presets selected by NFSMW_GAME_DIR"]
    fn installed_original_car_rig_updates_without_custom_lighting() {
        use super::super::{Options, WorldScene};
        use crate::app::test_backend::NullBackend;
        use crate::settings::CarShading;
        use blackbox_gfx::RenderBackend;
        let dir = game_install::GameDir::open(std::env::var_os("NFSMW_GAME_DIR").unwrap()).unwrap();
        let mut scene = WorldScene::open(
            &dir,
            Options {
                at: None,
                height: 40.0,
                heading: 0.0,
                pitch: -15.0,
                fog_distance: 1500.0,
                wait_for_load: false,
                drive: None,
            },
        )
        .unwrap();
        let mut renderer = NullBackend::new(crate::settings::test_caps::native());
        let experiments = renderer.render_experiments();
        assert!(!experiments.sun_shadows && !experiments.contact_shadows && !experiments.car_skylight);
        for mode in [CarShading::Original, CarShading::OriginalUnshadowed] {
            scene.car_shading = mode;
            scene.sun.set_phase(0.5);
            scene.update_shadow_casters(&mut renderer);
            let first = renderer.lighting_rig.unwrap();
            assert_eq!(first.material_specular_scale, scene.car_specular_scale());
            assert!(first.material_specular_scale.is_finite());
            scene.sun.set_phase(0.15);
            scene.update_shadow_casters(&mut renderer);
            let next = renderer.lighting_rig.unwrap();
            assert_ne!(first.lights, next.lights);
            assert_eq!(next.material_specular_scale, scene.car_specular_scale());
        }
        let authored = scene.time_of_day.take().expect("installed presets");
        scene.update_shadow_casters(&mut renderer);
        assert_eq!(
            renderer.lighting_rig.unwrap().material_specular_scale,
            1.0,
            "unavailable authored inputs use neutral fallback"
        );
        scene.time_of_day = Some(authored);
        eprintln!(
            "original car lighting: {} per-frame updates with every custom option off",
            renderer.lighting_updates
        );
    }
}
