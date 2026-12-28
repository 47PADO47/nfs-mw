//! Single-scatter split-sum GGX response. See docs/reflection-filtering.md.
//! The table depends on the BRDF only. Build it once per process, never per capture.
use std::sync::LazyLock;

use glam::{Vec2, Vec3};
use wgpu::util::DeviceExt;

const SIZE: u32 = 64;
const SAMPLES: usize = 512;

pub(super) fn texture(device: &wgpu::Device, queue: &wgpu::Queue) -> wgpu::TextureView {
    static TABLE: LazyLock<Vec<u8>> = LazyLock::new(generate);
    let descriptor = wgpu::TextureDescriptor {
        label: Some("environment BRDF scale and bias"),
        size: wgpu::Extent3d { width: SIZE, height: SIZE, depth_or_array_layers: 1 },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rg16Float,
        usage: wgpu::TextureUsages::TEXTURE_BINDING,
        view_formats: &[],
    };
    device
        .create_texture_with_data(queue, &descriptor, wgpu::util::TextureDataOrder::LayerMajor, &TABLE)
        .create_view(&Default::default())
}

fn generate() -> Vec<u8> {
    let points = quadrature::<SAMPLES>();
    let unit = |i| i as f32 / (SIZE - 1) as f32;
    let mut data = Vec::with_capacity((SIZE * SIZE * 4) as usize);
    for y in 0..SIZE {
        for x in 0..SIZE {
            // Concentrate columns at grazing incidence. The shader reverses the square.
            for c in integrate(unit(x).powi(2), unit(y), &points).to_array() {
                data.extend_from_slice(&half::f16::from_f32(c).to_le_bytes());
            }
        }
    }
    data
}

fn quadrature<const N: usize>() -> [Vec3; N] {
    std::array::from_fn(|i| {
        let phi = std::f32::consts::TAU * (i as u32).reverse_bits() as f32 / 4294967296.0;
        let (sin, cos) = phi.sin_cos();
        Vec3::new(cos, sin, (i as f32 + 0.5) / N as f32)
    })
}

fn integrate(nv: f32, roughness: f32, points: &[Vec3]) -> Vec2 {
    let nv = nv.max(0.001);
    let v = Vec3::new((1.0 - nv * nv).sqrt(), 0.0, nv);
    let alpha = (roughness * roughness).max(0.0064);
    let stretched = Vec3::new(v.x * alpha, 0.0, nv);
    let sv = stretched.length();
    let axis = stretched / sv;
    let mut sum = Vec2::ZERO;
    for p in points {
        // Dupuy & Benyoub (2023): visible normals from a spherical cap in stretched view space.
        let z = 1.0 - p.z * (1.0 + axis.z);
        let radius = (1.0 - z * z).sqrt();
        let h = Vec3::new((axis.x + p.x * radius) * alpha, p.y * radius * alpha, axis.z + z).normalize();
        let vh = v.dot(h).clamp(0.0, 1.0);
        let nl = 2.0 * vh * h.z - nv;
        if nl <= 0.0 {
            continue;
        }
        // The visible-normal PDF cancels D and G1(V), leaving G2(V,L) / G1(V).
        let sl = (alpha * alpha * (1.0 - nl * nl) + nl * nl).sqrt();
        let weight = nl * (nv + sv) / (nl * sv + nv * sl);
        let edge = (1.0 - vh).powi(5);
        sum += Vec2::new(1.0 - edge, edge) * weight;
    }
    sum / points.len() as f32
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn split_sum_cannot_reflect_more_than_the_incident_energy() {
        let points = quadrature::<SAMPLES>();
        for x in 0..=20 {
            for y in 0..=20 {
                let ab = integrate(x as f32 / 20.0, y as f32 / 20.0, &points);
                assert!(ab.min_element() >= 0.0 && ab.element_sum() <= 1.00001, "{x}, {y}: {ab}");
            }
        }
    }

    #[test]
    fn polished_dielectric_and_rough_mirror_follow_their_analytic_limits() {
        let points = quadrature::<SAMPLES>();
        let reflectance = |nv| integrate(nv, 0.0, &points).dot(Vec2::new(0.04, 1.0));
        assert!((reflectance(1.0) - 0.04).abs() < 0.001);
        assert!((reflectance(0.5) - 0.07).abs() < 0.002);
        // F=1, N=V, alpha=1 gives integral from 0 to 1 of t/(1+t).
        let rough = integrate(1.0, 1.0, &points).element_sum();
        assert!((rough - (1.0 - std::f32::consts::LN_2)).abs() < 0.001);
        assert!(integrate(0.1, 0.8, &points).y < reflectance(0.1) * 0.2);
    }
}
