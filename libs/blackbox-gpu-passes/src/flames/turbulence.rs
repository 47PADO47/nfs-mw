//! A small tileable noise volume. Fetching baked turbulence keeps a wide fireball affordable, where evaluating
//! simplex noise at every sample of every pixel would not be.
use wgpu::util::DeviceExt;

/// Voxels along each side; every octave's period divides it.
const SIZE: usize = 64;

pub(super) struct Turbulence {
    texture: Option<wgpu::TextureView>,
    pub sampler: wgpu::Sampler,
}

impl Turbulence {
    pub fn new(device: &wgpu::Device) -> Self {
        Self {
            texture: None,
            sampler: device.create_sampler(&wgpu::SamplerDescriptor {
                label: Some("flame turbulence"),
                address_mode_u: wgpu::AddressMode::Repeat,
                address_mode_v: wgpu::AddressMode::Repeat,
                address_mode_w: wgpu::AddressMode::Repeat,
                mag_filter: wgpu::FilterMode::Linear,
                min_filter: wgpu::FilterMode::Linear,
                ..Default::default()
            }),
        }
    }

    /// Bake the volume with the first upload, which comes while the game loads and not at the first ignition.
    pub fn prepare(&mut self, device: &wgpu::Device, queue: &wgpu::Queue) {
        if self.texture.is_some() {
            return;
        }
        let size = SIZE as u32;
        let texture = device.create_texture_with_data(
            queue,
            &wgpu::TextureDescriptor {
                label: Some("flame turbulence"),
                size: wgpu::Extent3d { width: size, height: size, depth_or_array_layers: size },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D3,
                format: wgpu::TextureFormat::Rgba8Unorm,
                usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
                view_formats: &[],
            },
            wgpu::util::TextureDataOrder::LayerMajor,
            &volume(),
        );
        self.texture = Some(texture.create_view(&Default::default()));
    }

    pub fn view(&self) -> Option<&wgpu::TextureView> {
        self.texture.as_ref()
    }
}

/// RGB hold three independent large eddies that displace the gas, alpha the finer curls that tear its edge.
fn volume() -> Vec<u8> {
    let mut texels = vec![127.5_f32; SIZE * SIZE * SIZE * 4];
    for (channel, octaves) in [
        [(4, 1.0), (8, 0.5)].as_slice(),
        [(4, 1.0), (8, 0.5)].as_slice(),
        [(4, 1.0), (8, 0.5)].as_slice(),
        [(8, 1.0), (16, 0.55)].as_slice(),
    ]
    .into_iter()
    .enumerate()
    {
        for (octave, &(period, weight)) in octaves.iter().enumerate() {
            let lattice = Lattice::new(period, (channel * 8 + octave) as u32);
            for (index, texel) in texels.as_chunks_mut::<4>().0.iter_mut().enumerate() {
                let at = [index % SIZE, index / SIZE % SIZE, index / SIZE / SIZE];
                texel[channel] += lattice.sample(at) * weight * 100.0;
            }
        }
    }
    texels.into_iter().map(|v| v.round().clamp(0.0, 255.0) as u8).collect()
}

/// Gradient noise that repeats after `period` cells across the volume.
struct Lattice {
    period: usize,
    gradients: Vec<[f32; 3]>,
}

impl Lattice {
    fn new(period: usize, seed: u32) -> Self {
        let gradients = (0..period.pow(3) as u32)
            .map(|cell| {
                let mut hash = cell.wrapping_mul(0x9e37_79b9) ^ seed.wrapping_mul(0x85eb_ca6b);
                let mut next = || {
                    hash = (hash ^ (hash >> 15)).wrapping_mul(0x2c1b_3c6d);
                    hash = (hash ^ (hash >> 12)).wrapping_mul(0x297a_2d39);
                    hash ^= hash >> 15;
                    f32::from((hash >> 8) as u16) / 65535.0
                };
                let height = next() * 2.0 - 1.0;
                let (sin, cos) = (next() * std::f32::consts::TAU).sin_cos();
                let ring = (1.0 - height * height).sqrt();
                [ring * cos, ring * sin, height]
            })
            .collect();
        Self { period, gradients }
    }

    fn sample(&self, voxel: [usize; 3]) -> f32 {
        let cell = SIZE / self.period;
        let base = voxel.map(|v| v / cell);
        let within = voxel.map(|v| (v % cell) as f32 / cell as f32);
        let ease = within.map(|t| t * t * t * (t * (t * 6.0 - 15.0) + 10.0));
        let mut sum = 0.0;
        for corner in 0..8_usize {
            let offset = [corner & 1, corner >> 1 & 1, corner >> 2 & 1];
            let node: [usize; 3] = std::array::from_fn(|i| (base[i] + offset[i]) % self.period);
            let gradient = self.gradients[node[0] + self.period * (node[1] + self.period * node[2])];
            let mut weight = 1.0;
            let mut slope = 0.0;
            for i in 0..3 {
                let far = offset[i] as f32;
                weight *= far * ease[i] + (1.0 - far) * (1.0 - ease[i]);
                slope += gradient[i] * (within[i] - far);
            }
            sum += weight * slope;
        }
        sum
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_volume_is_centred_varied_and_tiles() {
        let texels = volume();
        for channel in 0..4 {
            let values: Vec<_> = texels.iter().skip(channel).step_by(4).map(|v| f32::from(*v)).collect();
            let mean = values.iter().sum::<f32>() / values.len() as f32;
            let spread = (values.iter().map(|v| (v - mean).powi(2)).sum::<f32>() / values.len() as f32).sqrt();
            assert!((mean - 127.5).abs() < 6.0, "channel {channel} mean {mean}");
            assert!(spread > 18.0, "channel {channel} spread {spread}");
            // The step over the seam is no larger than the steps inside.
            let step = |a: usize, b: usize| {
                (0..SIZE * SIZE).map(|row| (values[row * SIZE + a] - values[row * SIZE + b]).abs()).sum::<f32>()
            };
            let inside = (1..SIZE).map(|x| step(x, x - 1)).fold(0.0, f32::max);
            assert!(step(0, SIZE - 1) <= inside * 1.05, "channel {channel} has a seam");
        }
    }
}
