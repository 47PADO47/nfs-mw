//! Bake the log trailer's painted rear lamp bank from its installed body geometry and UVs.
use super::{FlareView, focal_scale};
use crate::scenes::world::car_lights::LampState;
use blackbox_gfx::{BlendMode, EffectLayer, PixelFormat, RenderBackend, TextureDesc, TextureHandle, TexturedEffect};
use glam::{Mat4, Vec2, Vec3, Vec3Swizzles};
use nfsmw_data::car::CarModel;

const W: usize = 160;
const H: usize = 32;
// Rear panel window in body space. U increases towards the vehicle's right.
const WIDTH: f32 = 1.7;
const TOP: f32 = 0.64;
const HEIGHT: f32 = 0.26;

pub(super) struct LensBank {
    pub texture: TextureHandle,
    centres: [Vec3; 2],
    transform: Mat4,
}

fn point(x: usize, y: usize) -> Vec2 {
    Vec2::new(WIDTH * (0.5 - (x as f32 + 0.5) / W as f32), TOP - HEIGHT * (y as f32 + 0.5) / H as f32)
}

// Exclude the amber plate between the banks and retain darker red lens texels.
fn is_lens_red(p: &[u8]) -> bool {
    p[0].saturating_sub(p[1].max(p[2])) >= 18
        && f32::from(p[0]) > 1.45 * f32::from(p[1].max(p[2]))
        && u16::from(p[1]) * 4 <= u16::from(p[2]) * 5
}

impl LensBank {
    pub fn upload(renderer: &mut dyn RenderBackend, model: &CarModel) -> Option<Self> {
        let placed = model.placements.iter().find(|p| p.slot == nfsmw_data::car::slot::BODY)?;
        let solid = model.solids.get(&placed.solid)?;
        if solid.name != "TRAILERLOG_KIT00_BODY_A" {
            return None;
        }
        let mut depth = vec![f32::INFINITY; W * H];
        let mut mask = vec![0u8; W * H];
        let mut decoded = std::collections::HashMap::new();
        for g in &solid.groups {
            let Some(hash) = g.diffuse_texture(solid) else { continue };
            let art = model.textures.get(&model.swaps.resolve(hash)).or_else(|| model.textures.get(&hash));
            let start = g.first_index as usize;
            for tri in solid.indices.get(start..start.checked_add(g.num_indices as usize)?)?.as_chunks::<3>().0 {
                let vertex = |i: u16| solid.vertices.get(g.base_vertex as usize + usize::from(i));
                let [Some(a), Some(b), Some(c)] = tri.map(vertex) else { continue };
                let [pa, pb, pc] = [a, b, c].map(|v| Vec3::from_array(v.position));
                if pa.x.min(pb.x).min(pc.x) > solid.bounds_min[0] + 1.8 {
                    continue;
                }
                let ab = pb - pa;
                let ac = pc - pa;
                let det = ab.yz().perp_dot(ac.yz());
                if det.abs() < 1e-5 {
                    continue;
                }
                let [ta, tb, tc] = [a, b, c].map(|v| Vec2::from_array(v.uv));
                // Only visit mask samples inside the projected triangle bounds.
                let lo = pa.min(pb).min(pc);
                let hi = pa.max(pb).max(pc);
                let col = |y: f32| (0.5 - y / WIDTH) * W as f32;
                let row = |z: f32| (TOP - z) / HEIGHT * H as f32;
                let cols = col(hi.y).floor() as usize..(col(lo.y).ceil() as usize).min(W);
                let rows = row(hi.z).floor() as usize..(row(lo.z).ceil() as usize).min(H);
                for y in rows {
                    for x in cols.clone() {
                        let i = y * W + x;
                        let d = &mut depth[i];
                        let q = point(i % W, i / W) - pa.yz();
                        let u = q.perp_dot(ac.yz()) / det;
                        let v = ab.yz().perp_dot(q) / det;
                        if u < 0. || v < 0. || u + v > 1. {
                            continue;
                        }
                        let x = pa.x + u * ab.x + v * ac.x;
                        if x >= *d || x > solid.bounds_min[0] + 1.8 {
                            continue;
                        }
                        *d = x;
                        mask[i] = 0;
                        let Some(t) = art else { continue };
                        let Some(pixels) = decoded.entry(t.name_hash).or_insert_with(|| blackbox_tpk::decode_rgba8(t))
                        else {
                            continue;
                        };
                        let uv = ta + u * (tb - ta) + v * (tc - ta);
                        let col = ((uv.x.rem_euclid(1.) * t.width as f32) as usize).min(t.width as usize - 1);
                        let row = ((uv.y.rem_euclid(1.) * t.height as f32) as usize).min(t.height as usize - 1);
                        let p = &pixels[(row * t.width as usize + col) * 4..][..4];
                        let red = p[0].saturating_sub(p[1].max(p[2]));
                        if is_lens_red(p) && point(i % W, i / W).x.abs() > 0.26 {
                            mask[i] = (f32::from(red) * 1.24).clamp(0., 255.) as u8;
                        }
                    }
                }
            }
        }
        let mut centres = [Vec3::ZERO; 2];
        let mut weights = [0.; 2];
        for (i, &alpha) in mask.iter().enumerate().filter(|(_, a)| **a > 0) {
            let yz = point(i % W, i / W);
            let side = usize::from(yz.x < 0.);
            let weight = f32::from(alpha);
            centres[side] += Vec3::new(depth[i], yz.x, yz.y) * weight;
            weights[side] += weight;
        }
        if weights.iter().any(|&v| v < 255.) {
            return None;
        }
        for (centre, weight) in centres.iter_mut().zip(weights) {
            *centre /= weight;
        }
        let pixels: Vec<_> = mask.iter().flat_map(|&a| [255, 255, 255, a]).collect();
        let levels = blackbox_tpk::mip_chain(
            blackbox_tpk::Level { width: W as u32, height: H as u32, rgba: pixels },
            blackbox_tpk::full_mip_count(W as u32, H as u32),
        );
        let texture = renderer.create_texture(&TextureDesc {
            label: "trailer rear lens mask",
            width: W as u32,
            height: H as u32,
            format: PixelFormat::Rgba8,
            mips: levels.iter().map(|l| l.rgba.as_slice()).collect(),
        });
        Some(Self { texture, centres, transform: placed.transform })
    }

    pub fn draw(
        &self,
        world: Mat4,
        state: LampState,
        view: FlareView,
        glow: TextureHandle,
        out: &mut Vec<TexturedEffect>,
    ) {
        if state.dark {
            return;
        }
        let Some(focal) = focal_scale(view.height, view.fov_degrees) else { return };
        let body = world * self.transform;
        let rear = body.transform_vector3(Vec3::NEG_X).normalize_or_zero();
        let mut lens = Vec::new();
        let mut distant = Vec::new();
        for (side, &centre) in self.centres.iter().enumerate() {
            if state.broken & [8, 16][side] != 0 {
                continue;
            }
            let origin = body.transform_point3(centre);
            let to_eye = view.camera - origin;
            let depth = (-to_eye).dot(view.forward);
            if depth < 0.3 || to_eye.length_squared() > 40000. {
                continue;
            }
            let facing = rear.dot(to_eye.normalize_or_zero()).max(0.);
            let power = if state.brake > 0. { 1.0 } else { 0.45 * state.beam_level() };
            let level = power * facing.sqrt();
            if level <= 0. {
                continue;
            }
            let near = ((0.12 * focal / depth - 1.) / 3.).clamp(0., 1.);
            let u = side as f32 * 0.5;
            let corner = |s: f32, t: f32| {
                body.transform_point3(Vec3::new(centre.x, WIDTH * (0.5 - s), TOP - HEIGHT * t)) + rear * 0.025
            };
            if near > 0. {
                EffectLayer::particle_quad_uv(
                    &mut lens,
                    [corner(u, 0.), corner(u + 0.5, 0.), corner(u + 0.5, 1.), corner(u, 1.)],
                    [255, 37, 14, (255. * level * near) as u8],
                    [1.6, 0.],
                    [[u, 0.], [u + 0.5, 1.]],
                );
            }
            if near < 1. {
                let right = view.forward.cross(Vec3::Z).normalize_or(Vec3::Y);
                let up = right.cross(view.forward).normalize_or(Vec3::Z);
                let x = right * (depth / focal * 2.).max(0.18);
                let y = up * (depth / focal).max(0.07);
                let at = origin + rear * 0.08;
                let fade = ((200. - to_eye.length()) / 20.).clamp(0., 1.);
                EffectLayer::particle_quad(
                    &mut distant,
                    [at - x + y, at + x + y, at + x - y, at - x - y],
                    [255, 32, 14, (245. * level * (1. - near) * fade) as u8],
                    [0.; 2],
                );
            }
        }
        for (texture, vertices) in [(self.texture, lens), (glow, distant)] {
            if !vertices.is_empty() {
                out.push(TexturedEffect { texture, blend: BlendMode::Additive, vertices });
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    #[ignore = "requires installed log trailer artwork"]
    fn installed_log_lens_bank_preserves_brake_and_damage_states() {
        let dir = game_install::GameDir::open(std::env::var_os("NFSMW_GAME_DIR").expect("install")).unwrap();
        let model = nfsmw_data::car::load_driving(
            &dir,
            "TRAILERLOG",
            &nfsmw_data::car::LoadOptions { lod: 'A', all_parts: false, preset: None },
        )
        .unwrap();
        let mut backend = crate::app::test_backend::NullBackend::new(crate::settings::test_caps::native());
        let bank = LensBank::upload(&mut backend, &model).expect("two rear lens masks");
        assert!(
            bank.centres.iter().all(|c| (-7.68..-7.63).contains(&c.x) && (0.43..0.57).contains(&c.z)),
            "lens mask must sit on the painted rear panel: {:?}",
            bank.centres
        );
        let view =
            FlareView { glare: 0.0, camera: Vec3::new(-16., 0., 1.), forward: Vec3::X, fov_degrees: 45., height: 2160 };
        let draw = |state| {
            let mut out = vec![];
            bank.draw(Mat4::IDENTITY, state, view, TextureHandle::from_raw(1), &mut out);
            out
        };
        let night = LampState { headlights: true, ..Default::default() };
        let running = draw(night);
        assert_eq!(running[0].vertices.len(), 12);
        assert!(draw(LampState { brake: 1., ..night })[0].vertices[0].color[3] > running[0].vertices[0].color[3]);
        assert_eq!(draw(LampState { broken: 8, ..night })[0].vertices.len(), 6);
        assert!(draw(LampState::default()).is_empty());
    }
}
