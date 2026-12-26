//! Surface-selected PC tire particles, wet or dry. Spec: `rain-pc.md` and `tire-surface-dust.md`.
use super::super::drive::CarPose;
use super::pc_sparks::PcSparks;
use crate::settings::SmokeQuality;
use glam::Vec3;
use nfsmw_data::vehicle_effects::{AxleScale, TireWaterData};

/// How far behind a dust particle the scene must be to leave it whole, as a share of the particle's half size. The view
/// runs flat over the road, so this is a thin band above the ground, and next to nothing for clods and grass flecks.
const DUST_FADE: f32 = 0.75;

#[derive(Clone, Copy)]
pub(in crate::scenes::world) struct WaterContact {
    pub point: Vec3,
    pub surface: u32,
    pub normal: Vec3,
    tread: super::spray::Tread,
    pub width: f32,
    pub slip: f32,
    pub slide: f32,
    pub flat: bool,
}
impl WaterContact {
    pub fn from_wheel(
        contact: super::super::effects::Contact,
        wheel: blackbox_vehicle::WheelState,
        surface: u32,
        flat: bool,
    ) -> Self {
        Self {
            point: contact.point,
            normal: contact.normal,
            width: contact.width,
            surface,
            flat,
            slip: wheel.slip,
            slide: wheel.lateral_speed,
            tread: super::spray::Tread { forward: contact.forward, radius: wheel.radius, spin: wheel.angular_velocity },
        }
    }
}

pub(in crate::scenes::world) struct WaterEffects {
    data: TireWaterData,
    spray: [super::spray::Spray; 4],
    contact_pool: [f32; 4],
    groups: [PcSparks; 12],
    /// Rain on the car: tires run their wet records, else their dry ones (dust, grass, leaves).
    pub wet: bool,
    /// The car's per-axle slip and slide factors (`AxleScale`).
    pub scale: AxleScale,
    pub surface_water: Option<(blackbox_gfx::SurfaceWater, blackbox_gfx::RenderExperiments)>,
}
impl WaterEffects {
    pub fn new(data: TireWaterData) -> Self {
        Self {
            data,
            spray: Default::default(),
            contact_pool: [0.0; 4],
            groups: std::array::from_fn(|_| {
                let mut group = PcSparks::default();
                group.set_limit(128);
                group
            }),
            wet: false,
            scale: AxleScale::default(),
            surface_water: None,
        }
    }
    pub fn clear(&mut self) {
        self.spray = Default::default();
        self.contact_pool = [0.0; 4];
        for group in &mut self.groups {
            group.clear();
        }
    }
    pub fn set_wind(&mut self, wind: Vec3) {
        self.groups.iter_mut().for_each(|group| group.wind = wind);
    }
    pub fn disconnect(&mut self) {
        self.contact_pool = [0.0; 4];
        self.spray.iter_mut().for_each(|wake| wake.stop());
        for group in &mut self.groups {
            group.disconnect();
        }
    }
    pub fn age(&mut self, dt: f32) {
        self.spray.iter_mut().for_each(|wake| wake.age(dt));
        for group in &mut self.groups {
            group.age(dt);
        }
    }
    pub fn status(&self) -> String {
        format!(
            "tire surface wet={}: {} live, {} emitted; {} wake sections emitted; wheel pool % {:?}",
            self.wet,
            self.groups.iter().map(PcSparks::len).sum::<usize>(),
            self.groups.iter().map(|group| group.emitted).sum::<u64>(),
            self.spray.iter().map(|wake| wake.births).sum::<u64>(),
            self.contact_pool.map(|p| (p * 100.0).round() as u8),
        )
    }
    pub fn step(&mut self, contacts: [Option<WaterContact>; 4], pose: CarPose, velocity: Vec3, dt: f32) {
        for (wheel, contact) in contacts.into_iter().enumerate() {
            if self.wet
                && let (Some((water, options)), Some(c)) = (self.surface_water, contact)
                && !super::super::effects::is_loose_surface(c.surface)
                && self.data.effect(c.surface, 0, true, c.flat).is_some()
            {
                let normal = c.normal.normalize_or_zero();
                let slope = ((normal.z - 0.9) / 0.095).clamp(0.0, 1.0);
                let half_span = normal.cross(c.tread.forward) * (c.width / 3.0);
                let sample = |offset: f32| {
                    water.puddle(
                        (c.point + half_span * offset).truncate().to_array(),
                        options.puddle_coverage,
                        options.puddle_scale,
                    )
                };
                let (pool, bias) = footprint(sample);
                let pool = pool * slope * slope * (3.0 - 2.0 * slope);
                self.contact_pool[wheel] = pool;
                let film = 0.15 * water.dampness;
                let load = (film + 0.85 * pool).clamp(0.0, 1.0);
                let point = c.point + half_span * bias * (0.85 * pool / load.max(0.001));
                let left = pose.rotation * Vec3::Y;
                let side = (c.point - pose.position).dot(left).signum() * left;
                let outward = (side - normal * side.dot(normal)).normalize_or_zero();
                self.spray[wheel].emit(c.tread, point, normal, outward, velocity, load);
                for group in &mut self.groups[wheel * 3..wheel * 3 + 3] {
                    group.stop_scrape();
                }
                continue;
            }
            self.contact_pool[wheel] = 0.0;
            self.spray[wheel].stop();
            for kind in 0..3 {
                let group = &mut self.groups[wheel * 3 + kind];
                let selected = contact.and_then(|c| {
                    let effect = self.data.effect(c.surface, kind, self.wet, c.flat)?;
                    let speed = [velocity.length(), c.slip.abs(), c.slide.abs()][kind] * self.scale.factor(wheel, kind);
                    let amount = self.surface_water.filter(|_| self.wet).map_or(1.0, |(water, options)| {
                        let slope = ((c.normal.z - 0.90) / 0.095).clamp(0.0, 1.0);
                        let puddle =
                            water.puddle(c.point.truncate().to_array(), options.puddle_coverage, options.puddle_scale)
                                * slope
                                * slope
                                * (3.0 - 2.0 * slope);
                        (water.dampness * 0.35 + puddle * 0.65).clamp(0.0, 1.0)
                    });
                    let intensity = ((speed - effect.min) / (effect.max - effect.min)).clamp(0.0, 1.0) * amount;
                    (intensity > 0.0).then_some((effect, c.point, intensity))
                });
                let Some((effect, point, intensity)) = selected else {
                    group.stop_scrape();
                    continue;
                };
                group.surface_group(effect.emitters, point, pose.rotation, velocity, intensity);
                group.update(dt);
            }
        }
    }
    pub fn spray_geometry(&self, camera: Vec3, forward: Vec3, out: &mut Vec<blackbox_gfx::EffectVertex>) {
        for (wheel, wake) in self.spray.iter().enumerate() {
            wake.draw(wheel as f32 * 7.31, camera, forward, out);
        }
    }
    /// The particles of the tires. With High smoke quality the dry ones fade where they meet the road and the car, in
    /// place of the straight cut of the original; everything else about them is the same.
    pub fn geometry(
        &self,
        forward: Vec3,
        textures: &std::collections::HashMap<u32, (blackbox_gfx::TextureHandle, blackbox_gfx::BlendMode)>,
        quality: SmokeQuality,
        layer: &mut blackbox_gfx::EffectLayer,
    ) {
        let (out, fade) = match quality == SmokeQuality::High && !self.wet {
            true => (&mut layer.soft_textured, DUST_FADE),
            false => (&mut layer.textured, 0.0),
        };
        for group in &self.groups {
            group.geometry_with(forward, textures, out, [2.0, fade]);
        }
    }
}

// Three equal-width strips, sampled at their midpoints. The centroid moves the
// source toward the wet shoulder when the tread straddles a puddle boundary.
fn footprint(sample: impl Fn(f32) -> f32) -> (f32, f32) {
    let [right, middle, left] = [-1.0, 0.0, 1.0].map(sample);
    let total = right + middle + left;
    (total / 3.0, (left - right) / total.max(0.001))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dry_dust_fades_into_the_scene_only_with_high_smoke_quality() {
        let profile = super::super::pc_tests::profile();
        let mut water = WaterEffects::new(TireWaterData::default());
        let mut emitters = [None; 8];
        emitters[0] = Some(profile);
        water.groups[0].surface_group(emitters, Vec3::ZERO, glam::Quat::IDENTITY, Vec3::ZERO, 1.0);
        water.groups[0].update(0.1);
        assert!(water.groups[0].len() > 0);
        let texture = (blackbox_gfx::TextureHandle::from_raw(7), blackbox_gfx::BlendMode::AlphaBlend);
        let textures = std::collections::HashMap::from([(profile.texture, texture)]);
        let draw = |water: &WaterEffects, quality| {
            let mut layer = blackbox_gfx::EffectLayer::default();
            water.geometry(Vec3::Y, &textures, quality, &mut layer);
            (layer.textured, layer.soft_textured)
        };

        let (hard, none) = draw(&water, SmokeQuality::Standard);
        assert!(hard.len() == 1 && none.is_empty(), "Standard and the stock look keep the ordinary sprites");
        assert!(hard[0].vertices.iter().all(|v| v.detail == [2.0, 0.0]));
        let (none, soft) = draw(&water, SmokeQuality::High);
        assert!(none.is_empty() && soft.len() == 1);
        assert_eq!((soft[0].texture, soft[0].blend), texture);
        assert_eq!(soft[0].vertices.len(), hard[0].vertices.len());
        for (soft, hard) in soft[0].vertices.iter().zip(&hard[0].vertices) {
            assert_eq!(
                (soft.position, soft.color, soft.uv),
                (hard.position, hard.color, hard.uv),
                "only the fade is new"
            );
            assert_eq!(soft.detail[0], 2.0);
            assert!(soft.detail[1] > 0.0);
        }
        for square in soft[0].vertices.as_chunks::<6>().0 {
            let side = Vec3::from(square[0].position).distance(Vec3::from(square[1].position));
            assert!((square[0].detail[1] - DUST_FADE * side * 0.5).abs() < 1e-4, "small particles fade over less");
        }

        water.wet = true;
        let (spray, none) = draw(&water, SmokeQuality::High);
        assert!(!spray.is_empty() && none.is_empty(), "the spray of wet tires stays as it is");
    }

    #[test]
    fn a_clipped_puddle_wets_one_shoulder_and_shifts_the_source() {
        assert_eq!(footprint(|_| 0.0), (0.0, 0.0));
        assert_eq!(footprint(|_| 1.0), (1.0, 0.0));
        assert_eq!(footprint(|x| u8::from(x > 0.0) as f32), (1.0 / 3.0, 1.0));
        assert_eq!(footprint(|x| u8::from(x < 0.0) as f32), (1.0 / 3.0, -1.0));
    }
    #[test]
    #[ignore = "requires the original surface and emitter profiles"]
    fn installed_wet_tire_groups_emit_and_stop_when_contact_is_lost() {
        let dir = game_install::GameDir::open(std::env::var_os("NFSMW_GAME_DIR").unwrap()).unwrap();
        let db = blackbox_attrib::Database::open(&dir.read("GLOBAL/ATTRIBUTES.BIN").unwrap()).unwrap();
        let data = TireWaterData::read(&db);
        let surface = db.collection("simsurface", "asphalt").expect("installed asphalt").key();
        let effect = data.effect(surface, 0, true, false).expect("installed asphalt driving spray");
        let mut water = WaterEffects::new(data);
        water.wet = true;
        let pose = CarPose {
            position: Vec3::ZERO,
            rotation: glam::Quat::IDENTITY,
            wheels: [nfsmw_data::car::WheelPose::default(); 4],
        };
        let contact = WaterContact {
            point: Vec3::ZERO,
            normal: Vec3::Z,
            tread: super::super::spray::Tread { forward: Vec3::X, radius: 0.33, spin: 40.0 },
            width: 0.24,
            surface,
            slip: 0.0,
            slide: 0.0,
            flat: false,
        };
        for _ in 0..120 {
            water.age(1.0 / 60.0);
            water.step([Some(contact); 4], pose, Vec3::X * effect.max, 1.0 / 60.0);
        }
        let emitted = water.groups.iter().map(|g| g.emitted).sum::<u64>();
        assert!(emitted > 0, "installed surface must actually emit particles");
        water.step([None; 4], pose, Vec3::X * effect.max, 1.0 / 60.0);
        assert!(water.groups.iter().all(|g| !g.pending()));
        assert_eq!(emitted, water.groups.iter().map(|g| g.emitted).sum::<u64>());
    }
    fn pose() -> CarPose {
        CarPose {
            position: Vec3::ZERO,
            rotation: glam::Quat::IDENTITY,
            wheels: [nfsmw_data::car::WheelPose::default(); 4],
        }
    }
    fn contact(surface: u32, slide: f32) -> WaterContact {
        WaterContact {
            point: Vec3::ZERO,
            normal: Vec3::Z,
            tread: super::super::spray::Tread { forward: Vec3::X, radius: 0.33, spin: 40.0 },
            width: 0.24,
            surface,
            slip: 0.0,
            slide,
            flat: false,
        }
    }
    fn emitted(water: &WaterEffects) -> u64 {
        water.groups.iter().map(|g| g.emitted).sum()
    }
    fn installed() -> (blackbox_attrib::Database, TireWaterData) {
        let dir = game_install::GameDir::open(std::env::var_os("NFSMW_GAME_DIR").unwrap()).unwrap();
        let db = blackbox_attrib::Database::open(&dir.read("GLOBAL/ATTRIBUTES.BIN").unwrap()).unwrap();
        let data = TireWaterData::read(&db);
        (db, data)
    }

    #[test]
    #[ignore = "requires the original surface and emitter profiles"]
    fn installed_dry_loose_ground_kicks_up_dust_and_grass_without_rain() {
        let (db, data) = installed();
        for name in ["grass", "golf_fairway", "sand", "dirt"] {
            let surface = db.collection("simsurface", name).expect("installed loose surface").key();
            let effect = data.effect(surface, 0, false, false).expect("dry driving record");
            let mut water = WaterEffects::new(data.clone());
            assert!(!water.wet, "dry weather");
            for _ in 0..120 {
                water.age(1.0 / 60.0);
                water.step([Some(contact(surface, 0.0)); 4], pose(), Vec3::X * effect.max, 1.0 / 60.0);
            }
            assert!(emitted(&water) > 0, "{name} must emit dry particles with no rain");
            water.step([None; 4], pose(), Vec3::X * effect.max, 1.0 / 60.0);
            assert!(water.groups.iter().all(|g| !g.pending()), "{name}: leaving the ground ends emission");
        }
    }

    #[test]
    #[ignore = "requires the original surface and emitter profiles"]
    fn installed_dry_asphalt_is_silent_until_it_slides_and_then_throws_leaves() {
        let (db, data) = installed();
        let asphalt = db.collection("simsurface", "asphalt").expect("installed asphalt").key();
        let mut water = WaterEffects::new(data);
        for _ in 0..120 {
            water.age(1.0 / 60.0);
            water.step([Some(contact(asphalt, 0.0)); 4], pose(), Vec3::X * 40.0, 1.0 / 60.0);
        }
        assert_eq!(emitted(&water), 0, "straight dry asphalt has no dust and the smoke stays procedural");
        for _ in 0..240 {
            water.age(1.0 / 60.0);
            water.step([Some(contact(asphalt, 3.0)); 4], pose(), Vec3::X * 40.0, 1.0 / 60.0);
        }
        assert!(emitted(&water) > 0, "a sliding tire throws the authored leaves");
    }
    #[test]
    #[ignore = "requires the original surface and emitter profiles"]
    fn installed_front_axle_slide_is_damped_so_only_the_rear_throws_leaves() {
        let (db, data) = installed();
        let asphalt = db.collection("simsurface", "asphalt").expect("installed asphalt").key();
        let scale = nfsmw_data::vehicle_effects::AxleScale::read(&db, "BMWM3GTR");
        let run = |wheels: [bool; 4]| {
            let mut water = WaterEffects::new(data.clone());
            water.scale = scale;
            for _ in 0..240 {
                water.age(1.0 / 60.0);
                let contacts = wheels.map(|on| on.then(|| contact(asphalt, 1.5)));
                water.step(contacts, pose(), Vec3::X * 40.0, 1.0 / 60.0);
            }
            emitted(&water)
        };
        assert_eq!(run([true, true, false, false]), 0, "1.5 m/s on the front axle scales to 0.15, below the ramp");
        assert!(run([false, false, true, true]) > 0, "the rear axle keeps the full slide");
    }
}
