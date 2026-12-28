//! Installed world-icon geometry and particle groups; see world-activity-icons.md.
use blackbox_attrib::vlt_hash;
use blackbox_gfx::{Instance, InstanceKey};
use blackbox_hash::bstring_hash;
use glam::{Mat4, Vec3};
use nfsmw_data::gameplay::RaceType;
use nfsmw_data::world::emitter_placements::Placement;

use super::super::entry_zones::{EntryZones, ZoneKind};
use super::super::resident::SectionResources;

pub(in crate::scenes::world) const DRAW_RANGE: f32 = 250.0;
const ID_NAMESPACE: usize = usize::MAX - 1;
// Trap indexes occupy the upper half of the shared activity icon key space.
const CAMERA_ID_BASE: usize = 1 << 31;
const BREAKER_ID_BASE: usize = 1 << 30;
const BREAKER: Icon = Icon { model: "", group: "fxgame_icongrp_pursuit" };

#[derive(Clone, Copy)]
struct Icon {
    model: &'static str,
    group: &'static str,
}

fn icon(kind: ZoneKind, race: Option<RaceType>) -> Option<Icon> {
    let (model, group) = match kind {
        ZoneKind::AutoShop => ("CHECKPOINT_GEOMETRY_CHOPSHOP_00", "fxgame_icongrp_chop"),
        ZoneKind::SafeHouse => ("CHECKPOINT_GEOMETRY_SAFEHOUSE_00", "fxgame_icongrp_safe"),
        ZoneKind::CarLot => ("CHECKPOINT_GEOMETRY_CARLOT_00", "fxgame_icongrp_lot"),
        ZoneKind::Race => match race? {
            RaceType::Sprint => ("CHECKPOINT_GEOMETRY_SPRINT_00", "fxgame_icongrp_sprint"),
            RaceType::Circuit => ("CHECKPOINT_GEOMETRY_CIRCUIT_00", "fxgame_icongrp_circuit"),
            RaceType::Drag => ("CHECKPOINT_GEOMETRY_DRAG_00", "fxgame_icongrp_drag"),
            RaceType::Knockout => ("CHECKPOINT_GEOMETRY_KNOCKOUT_00", "fxgame_icongrp_lapk"),
            RaceType::Tollbooth => ("CHECKPOINT_GEOMETRY_TOLLBOOTH_00", "fxgame_icongrp_tollb"),
            RaceType::SpeedTrap => ("CHECKPOINT_GEOMETRY_SPEEDTRAP_00", "fxgame_icongrp_speedt"),
            _ => return None,
        },
    };
    Some(Icon { model, group })
}

const HIDDEN: Icon = Icon { model: "CHECKPOINT_GEOMETRY_HIDECAR_00", group: "fxgame_icongrp_hidecar" };
const RIVAL: Icon = Icon { model: "CHECKPOINT_GEOMETRY_RIVAL_00", group: "fxgame_icongrp_rivalr" };

const SPEED_CAMERA: Icon = Icon { model: "CHECKPOINT_GEOMETRY_SHORT_ORANGE_00", group: "fxgame_icongrp_speedt" };

impl super::super::WorldScene {
    pub(in crate::scenes::world) fn activity_icons(&self, camera: Vec3) -> Vec<VisibleIcon> {
        let car = self.players.lead().map_or(camera, |drive| drive.position());
        let pursuing = self.traffic.as_ref().is_some_and(|traffic| traffic.is_pursuing());
        let cooldown = pursuing
            && self
                .traffic
                .as_ref()
                .is_some_and(|traffic| traffic.cooldown_status() == blackbox_pursuit::CooldownStatus::CoolDown);
        let entries = self.race.is_none() && !self.cutscene_playing();
        let hiding =
            self.traffic.iter().filter(|_| entries && cooldown).flat_map(|traffic| traffic.hiding_icon_positions());
        let mut icons = collect(&self.entry.zones, car, &self.shut_race_zones(), entries, hiding);
        let current_bin = self.career.handle.with(|career| career.blacklist.current_bin());
        icons.retain(|item| {
            item.kind.is_none_or(|kind| entry_visible(kind, pursuing, cooldown))
                && unlocked(item.unlock_bin, current_bin)
        });
        if pursuing && !self.cutscene_playing() {
            let range = effect_range(self.physics.database(), BREAKER);
            for (index, at) in self.breaker_icons.visible_markers() {
                let position = super::super::space::to_render(at.to_array());
                if position.truncate().distance_squared(car.truncate()) <= range * range {
                    icons.push(VisibleIcon {
                        id: BREAKER_ID_BASE + index,
                        position,
                        icon: BREAKER,
                        kind: None,
                        unlock_bin: None,
                    });
                }
            }
        }
        if entries {
            self.append_speed_camera_icons(car, &mut icons);
        }
        if self.race.is_some() && !self.cutscene_playing() {
            self.append_race_cameras(car, &mut icons);
        }
        for item in &mut icons {
            let p = item.position;
            if !needs_ground_snap(p) {
                continue;
            }
            if let Some(height) =
                super::super::space::ground_below(self.residency.collision(), p.x, p.y, 1000.0, -1000.0)
            {
                item.position.z = height;
            }
        }
        icons
    }

    fn append_race_cameras(&self, car: Vec3, out: &mut Vec<VisibleIcon>) {
        let mut cameras = self.race_cameras().peekable();
        if cameras.peek().is_none() {
            return;
        }
        // At high speed the normal entry range leaves the slowest emitter still fading in.
        let range = camera_range(self.physics.database());
        for (index, position) in cameras {
            if position.distance_squared(car) <= range * range {
                out.push(camera_icon(index, position));
            }
        }
    }

    fn append_speed_camera_icons(&self, car: Vec3, out: &mut Vec<VisibleIcon>) {
        let Some(data) = &self.gameplay else { return };
        let range = camera_range(self.physics.database());
        self.career.handle.with(|career| {
            for (index, trap) in data.speed_traps.iter().enumerate() {
                let Some(position) = trap.position else { continue };
                let position = super::super::space::to_render(position.to_array());
                if position.distance_squared(car) <= range * range
                    && career.traps.iter().any(|state| state.key() == trap.key && state.is_active())
                {
                    out.push(camera_icon(index, position));
                }
            }
        });
    }
}

pub(in crate::scenes::world) fn camera_range(db: &blackbox_attrib::Database) -> f32 {
    effect_range(db, SPEED_CAMERA)
}

fn effect_range(db: &blackbox_attrib::Database, icon: Icon) -> f32 {
    db.collection("emittergroup", icon.group)
        .and_then(|group| group.get_f32("FarClip"))
        .filter(|far| far.is_finite() && *far > 0.0)
        .unwrap_or(DRAW_RANGE)
}

fn camera_icon(index: usize, position: Vec3) -> VisibleIcon {
    VisibleIcon { id: CAMERA_ID_BASE + index, position, icon: SPEED_CAMERA, kind: None, unlock_bin: None }
}

fn entry_visible(kind: ZoneKind, pursuing: bool, cooldown: bool) -> bool {
    !pursuing || (kind == ZoneKind::SafeHouse && cooldown)
}

pub(in crate::scenes::world) fn unlocked(threshold: Option<i32>, current_bin: Option<u8>) -> bool {
    let Some(current) = current_bin else { return true };
    threshold.is_none_or(|threshold| threshold > 0 && i32::from(current) <= threshold)
}

fn needs_ground_snap(position: Vec3) -> bool {
    position.z == 0.0
}

/// A stable icon identity and its location, shared by geometry and particles.
#[derive(Clone)]
pub(in crate::scenes::world) struct VisibleIcon {
    id: usize,
    position: Vec3,
    icon: Icon,
    kind: Option<ZoneKind>,
    unlock_bin: Option<i32>,
}

pub(in crate::scenes::world) fn collect(
    zones: &EntryZones,
    car: Vec3,
    shut: &[String],
    show_entries: bool,
    hiding: impl Iterator<Item = Vec3>,
) -> Vec<VisibleIcon> {
    let mut result = Vec::new();
    if show_entries {
        for (id, zone) in zones.zones.iter().enumerate() {
            if zone.centre.distance_squared(car) > DRAW_RANGE * DRAW_RANGE {
                continue;
            }
            if zone.kind == ZoneKind::Race && shut.contains(&zone.name) {
                continue;
            }
            let asset = match zone.kind == ZoneKind::Race && zones.rivals.contains(&zone.name) {
                true => Some(RIVAL),
                false => icon(zone.kind, zone.race_type),
            };
            if let Some(icon) = asset {
                result.push(VisibleIcon {
                    id,
                    position: zone.centre,
                    icon,
                    kind: Some(zone.kind),
                    unlock_bin: zones.unlock_bins.get(&zone.name).copied(),
                });
            }
        }
    }
    let first_hiding = zones.zones.len();
    for (i, position) in hiding.enumerate() {
        if position.distance_squared(car) <= DRAW_RANGE * DRAW_RANGE {
            result.push(VisibleIcon { id: first_hiding + i, position, icon: HIDDEN, kind: None, unlock_bin: None });
        }
    }
    result
}

pub(in crate::scenes::world) fn placements(icons: &[VisibleIcon]) -> Vec<((usize, usize), Placement)> {
    icons
        .iter()
        .map(|item| {
            (
                (ID_NAMESPACE, item.id),
                Placement {
                    group: vlt_hash(item.icon.group),
                    section: 1,
                    matrix: Mat4::from_translation(item.position).to_cols_array(),
                    triggers: Vec::new(),
                },
            )
        })
        .collect()
}

impl VisibleIcon {
    pub(super) fn model(&self) -> &'static str {
        self.icon.model
    }

    pub(super) fn position(&self) -> Vec3 {
        self.position
    }
}

/// The installed marker band of each icon. With `enhanced` rings, a band that has a ring shape is left to
/// [`super::entry_rings`].
pub(in crate::scenes::world) fn geometry(
    icons: &[VisibleIcon],
    resources: &SectionResources,
    enhanced: bool,
    out: &mut Vec<Instance>,
) {
    for item in icons {
        if item.icon.model.is_empty() {
            continue;
        }
        let hash = bstring_hash(item.icon.model);
        if enhanced && resources.marker_shapes.contains_key(&hash) {
            continue;
        }
        let Some((mesh, _, _)) = resources.meshes.get(&hash) else { continue };
        out.push(Instance::keyed(
            *mesh,
            Mat4::from_translation(item.position),
            InstanceKey::new(0x7fff_fffc, item.id as u32),
        ));
    }
}

#[cfg(test)]
mod tests {
    use super::super::super::entry_zones::Zone;
    use super::*;

    #[test]
    fn breaker_effects_have_no_band_and_keep_their_ids_through_destruction() {
        use super::super::super::breaker_icons::{BreakerIcons, Fired};
        let mut sites = BreakerIcons::default();
        sites.place([Vec3::ZERO, Vec3::X * 50.0]);
        sites.fired(&[Fired { position: Vec3::ZERO, section: Some(5) }]);
        assert_eq!(sites.visible_markers().map(|(i, _)| i).collect::<Vec<_>>(), [1]);
        sites.step(&[], &[5]);
        assert_eq!(sites.visible_markers().count(), 2);
        assert!(BREAKER.model.is_empty());
        assert_eq!(vlt_hash(BREAKER.group), 0x7546_c031);
    }

    #[test]
    fn pursuit_phases_keep_only_safehouse_entries_during_cooldown() {
        for kind in [ZoneKind::Race, ZoneKind::AutoShop, ZoneKind::CarLot, ZoneKind::SafeHouse] {
            assert!(entry_visible(kind, false, false));
            assert!(!entry_visible(kind, true, false));
            assert_eq!(entry_visible(kind, true, true), kind == ZoneKind::SafeHouse);
            assert!(entry_visible(kind, false, true), "escape restores all entry kinds");
        }
    }

    #[test]
    fn explicit_heights_survive_and_only_zero_requests_ground() {
        assert!(needs_ground_snap(Vec3::new(100.0, 200.0, 0.0)));
        assert!(!needs_ground_snap(Vec3::new(100.0, 200.0, 147.8)));
        assert!(!needs_ground_snap(Vec3::new(100.0, 200.0, -3.0)));
    }

    #[test]
    fn gate_bin_threshold_opens_as_career_rank_decreases() {
        assert!(!unlocked(Some(8), Some(9)));
        assert!(unlocked(Some(8), Some(8)));
        assert!(unlocked(Some(8), Some(1)));
        assert!(!unlocked(Some(0), Some(1)));
        assert!(unlocked(Some(8), None), "viewers have no career restrictions");
    }

    #[test]
    fn icon_table_selects_matching_stock_assets() {
        let sprint = icon(ZoneKind::Race, Some(RaceType::Sprint)).unwrap();
        assert_eq!(sprint.model, "CHECKPOINT_GEOMETRY_SPRINT_00");
        assert_eq!(sprint.group, "fxgame_icongrp_sprint");
        assert!(icon(ZoneKind::Race, None).is_none());
        assert_eq!(icon(ZoneKind::SafeHouse, None).unwrap().group, "fxgame_icongrp_safe");
    }

    #[test]
    fn locked_events_and_distant_icons_are_excluded() {
        let zone = |name: &str, position| Zone {
            kind: ZoneKind::Race,
            race_type: Some(RaceType::Circuit),
            name: name.into(),
            centre: position,
            radius: 6.0,
            respawn: None,
        };
        let zones =
            EntryZones { zones: vec![zone("locked", Vec3::ZERO), zone("far", Vec3::X * 300.0)], ..Default::default() };
        assert!(collect(&zones, Vec3::ZERO, &["locked".into()], true, std::iter::empty()).is_empty());
    }

    #[test]
    fn particles_do_not_require_the_model() {
        let zones = EntryZones {
            zones: vec![Zone {
                kind: ZoneKind::SafeHouse,
                race_type: None,
                name: "safe".into(),
                centre: Vec3::X,
                radius: 6.0,
                respawn: None,
            }],
            ..Default::default()
        };
        let icons = collect(&zones, Vec3::ZERO, &[], true, std::iter::empty());
        assert_eq!(placements(&icons).len(), 1);
        let mut meshes = Vec::new();
        geometry(&icons, &SectionResources::default(), false, &mut meshes);
        assert!(meshes.is_empty());
    }

    #[test]
    fn model_is_drawn_without_a_particle_asset() {
        let zones = EntryZones {
            zones: vec![Zone {
                kind: ZoneKind::SafeHouse,
                race_type: None,
                name: "safe".into(),
                centre: Vec3::X,
                radius: 6.0,
                respawn: None,
            }],
            ..Default::default()
        };
        let icons = collect(&zones, Vec3::ZERO, &[], true, std::iter::empty());
        let mut resources = SectionResources::default();
        let mesh = blackbox_gfx::MeshHandle::from_raw(7);
        resources.meshes.insert(
            bstring_hash("CHECKPOINT_GEOMETRY_SAFEHOUSE_00"),
            (mesh, blackbox_scenery::LodModel { num_polys: 1, density: 1.0 }, Default::default()),
        );
        let mut out = Vec::new();
        geometry(&icons, &resources, false, &mut out);
        assert_eq!(out.len(), 1);
        assert_eq!(out[0].mesh, mesh);
        assert_eq!(out[0].transform.w_axis.truncate(), Vec3::X);
        out.clear();
        geometry(&icons, &resources, true, &mut out);
        assert_eq!(out.len(), 1, "an enhanced ring needs a known band shape");
        out.clear();
        let shape = super::super::entry_rings::test_shape();
        resources.marker_shapes.insert(bstring_hash("CHECKPOINT_GEOMETRY_SAFEHOUSE_00"), shape);
        geometry(&icons, &resources, true, &mut out);
        assert!(out.is_empty(), "the enhanced ring replaces the band");
        let mut rings = Vec::new();
        super::super::entry_rings::rings(&icons, &resources.marker_shapes, Vec3::ZERO, 0.0, &mut rings);
        assert_eq!(rings.len(), 1);
        assert_eq!(rings[0].base, Vec3::X);
        assert_eq!(rings[0].fade, 1.0);
    }

    #[test]
    #[ignore = "needs installed bin 15 camera and world data"]
    fn installed_milestone_camera_world_marker_tracks_bin_15_availability() {
        use super::super::super::{Options, WorldScene};
        use crate::career::{Career, CareerData, CareerHandle};
        use nfsmw_career::blacklist::enter_first_bin;

        let dir = game_install::GameDir::open(std::env::var_os("NFSMW_GAME_DIR").unwrap()).unwrap();
        let data = CareerData::cached(&dir).unwrap();
        let career = Career::new("CAMERA", data, &Default::default()).unwrap();
        let key = career.traps.iter().find(|trap| trap.bin() == 15).unwrap().key();
        assert_eq!(key, 0xa3d3f573);
        let handle = CareerHandle::default();
        handle.set(career);
        let mut scene = WorldScene::open(
            &dir,
            Options {
                at: None,
                height: 40.0,
                heading: 0.0,
                pitch: 0.0,
                fog_distance: 1500.0,
                wait_for_load: false,
                drive: None,
            },
        )
        .unwrap();
        let records = &scene.gameplay.as_ref().unwrap().speed_traps;
        let index = records.iter().position(|trap| trap.key == key).unwrap();
        let raw = records[index].position.unwrap();
        let position = Vec3::new(raw.z, -raw.x, raw.y);
        let visible = |scene: &WorldScene, camera| {
            scene.activity_icons(camera).into_iter().find(|icon| icon.id == CAMERA_ID_BASE + index)
        };

        assert!(visible(&scene, position).is_none(), "no career");
        scene.set_career(handle.clone(), None);
        assert!(visible(&scene, position).is_none(), "unarmed");
        handle.with(|career| {
            enter_first_bin(&mut career.settings, &mut career.blacklist, &mut career.milestones, &mut career.traps);
        });
        let marker = visible(&scene, position).unwrap();
        assert_eq!(marker.position, position);
        assert_eq!(bstring_hash(marker.icon.model), 0xc1fd605b);
        assert_eq!(vlt_hash(marker.icon.group), 0x60bb33ec);
        assert_eq!(visible(&scene, position + Vec3::X).unwrap().id, marker.id);
        let effects = placements(std::slice::from_ref(&marker));
        assert_eq!(effects[0].0, (ID_NAMESPACE, marker.id));
        assert_eq!(effects[0].1.matrix[12..15], position.to_array());
        let range = camera_range(scene.physics.database());
        assert!(scene.physics.database().collection("emittergroup", BREAKER.group).is_some());
        assert_eq!(visible(&scene, position + Vec3::X * (DRAW_RANGE + 1.0)).unwrap().id, marker.id);
        assert!(visible(&scene, position + Vec3::X * (range + 1.0)).is_none(), "beyond emitter range");
        handle.with(|career| {
            let trap = career.traps.iter_mut().find(|trap| trap.key() == key).unwrap();
            let _ = trap.crossing(f32::from(trap.threshold_kmh()) + 1.0);
        });
        assert!(visible(&scene, position).is_none(), "completed");
    }

    #[test]
    #[ignore = "needs installed InGameA and attributes"]
    fn installed_activity_icon_models_and_groups_resolve() {
        let dir = game_install::GameDir::open(std::env::var_os("NFSMW_GAME_DIR").expect("set NFSMW_GAME_DIR")).unwrap();
        let assets = nfsmw_data::world::load_global_textures(&dir).unwrap();
        let db = nfsmw_data::shared::attributes(&dir).unwrap();
        let icons = [
            icon(ZoneKind::AutoShop, None).unwrap(),
            icon(ZoneKind::SafeHouse, None).unwrap(),
            icon(ZoneKind::CarLot, None).unwrap(),
            icon(ZoneKind::Race, Some(RaceType::Sprint)).unwrap(),
            icon(ZoneKind::Race, Some(RaceType::Circuit)).unwrap(),
            icon(ZoneKind::Race, Some(RaceType::Drag)).unwrap(),
            icon(ZoneKind::Race, Some(RaceType::Knockout)).unwrap(),
            icon(ZoneKind::Race, Some(RaceType::Tollbooth)).unwrap(),
            icon(ZoneKind::Race, Some(RaceType::SpeedTrap)).unwrap(),
            HIDDEN,
            RIVAL,
        ];
        for icon in icons {
            assert!(assets.solids.iter().any(|solid| solid.name_hash == bstring_hash(icon.model)), "{}", icon.model);
            let group = db.collection_by_key(vlt_hash("emittergroup"), vlt_hash(icon.group)).expect(icon.group);
            assert!(group.get_f32("FarClip").is_some(), "{} requires a far clip", icon.group);
            assert!(!nfsmw_data::car::exhaust::group_emitters(&db, group).is_empty(), "{}", icon.group);
        }
    }
}
