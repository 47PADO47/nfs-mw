//! One vertex as a ray hit reads it, in 32 bytes.
//!
//! The arena holds every vertex near the camera in one storage buffer of at most 128 MiB. At 64 bytes each a street of
//! detailed traffic cars filled it, and every mesh that joined from then on repacked and uploaded the whole arena.

/// Bits of [`Vertex::surface`] that hold the normal map; the shadow mode is above them.
const NORMAL_MAP_BITS: u32 = 28;
const NORMAL_MAP: u32 = (1 << NORMAL_MAP_BITS) - 1;
/// The packed form of a normal without a direction. [`encode_normal`] gives it for nothing else.
const NO_NORMAL: u32 = 0x8000_8000;

/// Matches `RtVertex` in `ray_reflection.wgsl` and `ray_shadow.wgsl`.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, bytemuck::Pod, bytemuck::Zeroable)]
pub(super) struct Vertex {
    pub position: [f32; 3],
    colour: [u8; 4],
    pub uv: [f32; 2],
    /// Direction folded onto an octahedron, 16 signed bits an axis.
    normal: u32,
    /// Low bits: 0 without a normal map, else 1 + its texture handle (in a mesh) or atlas layer (in the arena). Top
    /// four: the shadow mode.
    surface: u32,
}

impl Vertex {
    pub fn new(position: [f32; 3], normal: [f32; 3], rgba: [u8; 4], uv: [f32; 2]) -> Self {
        Self { position, colour: rgba, uv, normal: encode_normal(normal), surface: 0 }
    }

    /// How a shadow ray tests a hit here; see `shadow::classify`.
    pub fn set_shadow_mode(&mut self, mode: u8) {
        self.surface = (self.surface & NORMAL_MAP) | (u32::from(mode) << NORMAL_MAP_BITS);
    }

    pub fn normal_map(&self) -> Option<usize> {
        (self.surface & NORMAL_MAP).checked_sub(1).map(|map| map as usize)
    }

    pub fn set_normal_map(&mut self, map: Option<usize>) {
        let word = map.map_or(0, |map| map as u32 + 1);
        debug_assert!(word <= NORMAL_MAP);
        self.surface = (self.surface & !NORMAL_MAP) | word;
    }
}

fn encode_normal(normal: [f32; 3]) -> u32 {
    let n = glam::Vec3::from_array(normal);
    let size = n.abs().element_sum();
    if !size.is_finite() || size <= f32::MIN_POSITIVE {
        return NO_NORMAL;
    }
    let n = n / size;
    let mut folded = n.truncate();
    if n.z < 0.0 {
        let sign = glam::Vec2::new(1.0_f32.copysign(n.x), 1.0_f32.copysign(n.y));
        folded = (glam::Vec2::ONE - glam::Vec2::new(n.y, n.x).abs()) * sign;
    }
    let [x, y] = folded.to_array().map(|v| (v.clamp(-1.0, 1.0) * 32767.0).round() as i16 as u16);
    u32::from(x) | (u32::from(y) << 16)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `rt_normal` in `ray_reflection.wgsl`.
    fn decode_normal(packed: u32) -> glam::Vec3 {
        if packed == NO_NORMAL {
            return glam::Vec3::ZERO;
        }
        let axis = |bits: u32| f32::from(bits as u16 as i16) / 32767.0;
        let e = glam::Vec2::new(axis(packed), axis(packed >> 16));
        let z = 1.0 - e.x.abs() - e.y.abs();
        let t = (-z).max(0.0);
        glam::Vec3::new(e.x - t.copysign(e.x), e.y - t.copysign(e.y), z).normalize()
    }

    #[test]
    fn layout_matches_shader_storage_stride() {
        assert_eq!(size_of::<Vertex>(), 32);
        assert_eq!(std::mem::offset_of!(Vertex, uv), 16);
    }

    #[test]
    fn a_normal_keeps_its_direction() {
        for x in -8_i8..=8 {
            for y in -8_i8..=8 {
                for z in -8_i8..=8 {
                    let n = glam::Vec3::new(f32::from(x), f32::from(y), f32::from(z));
                    let back = decode_normal(encode_normal(n.to_array()));
                    assert!(back.distance(n.normalize_or_zero()) < 1e-4, "{n} came back as {back}");
                }
            }
        }
        assert_eq!(encode_normal([f32::NAN, 0.0, 1.0]), NO_NORMAL);
    }

    #[test]
    fn the_normal_map_and_the_shadow_mode_do_not_disturb_each_other() {
        let mut vertex = Vertex::new([0.0; 3], [0.0, 0.0, 1.0], [255; 4], [0.0; 2]);
        assert_eq!(vertex.normal_map(), None);
        vertex.set_shadow_mode(5);
        vertex.set_normal_map(Some(70_000));
        assert_eq!((vertex.normal_map(), vertex.surface >> NORMAL_MAP_BITS), (Some(70_000), 5));
        vertex.set_shadow_mode(1);
        vertex.set_normal_map(None);
        assert_eq!((vertex.normal_map(), vertex.surface >> NORMAL_MAP_BITS), (None, 1));
    }
}
