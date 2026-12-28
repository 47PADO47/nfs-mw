//! The variation maps, decal pictures and decal grid the world's materials read (`surface_layers.wgsl`).

use super::Renderer;
use blackbox_gfx::{
    LAYER_PICTURE_SIZE, MAX_PICTURES, MAX_VARIATION_MAPS, SurfaceDecal, SurfaceLayers, VARIATION_MAP_SIZE,
};

/// Side of a grid cell of the decal list in world units, and the slots the cells are hashed into. The shader has both.
const CELL: f32 = 8.0;
// A slot also remembers the next four hash bits as a presence mask. This lets a pixel skip
// unrelated cells without fetching any decal records. Keep in sync with surface_layers.wgsl.
const SLOTS: usize = 16_384;
/// Texels per row of the decal list.
const ROW: usize = 1024;
/// Most decals one cell lists: a pixel tests them all.
const MAX_IN_CELL: usize = 24;
/// Half the thickness of the slab a decal is projected through.
const DEPTH: f32 = 0.25;

type Texel = [f32; 4];

/// The three textures as materials bind them.
#[derive(Clone, PartialEq)]
pub(crate) struct Views {
    maps: wgpu::TextureView,
    pictures: wgpu::TextureView,
    list: wgpu::TextureView,
}

impl Views {
    /// No maps and no decals.
    pub(crate) fn empty(device: &wgpu::Device) -> Self {
        let one = |label, format| array(device, label, (1, 1, 1), format).create_view(&ARRAY);
        Self {
            maps: one("no variation maps", wgpu::TextureFormat::Rgba8Unorm),
            pictures: one("no decal pictures", wgpu::TextureFormat::Rgba8Unorm),
            list: list_texture(device, (SLOTS / ROW) as u32).create_view(&Default::default()),
        }
    }

    /// Their bindings, `first` and the two after it.
    pub(crate) fn entries(&self, first: u32) -> [wgpu::BindGroupEntry<'_>; 3] {
        let views = [&self.maps, &self.pictures, &self.list];
        std::array::from_fn(|i| wgpu::BindGroupEntry {
            binding: first + i as u32,
            resource: wgpu::BindingResource::TextureView(views[i]),
        })
    }
}

const ARRAY: wgpu::TextureViewDescriptor<'static> = wgpu::TextureViewDescriptor {
    label: None,
    format: None,
    dimension: Some(wgpu::TextureViewDimension::D2Array),
    usage: None,
    aspect: wgpu::TextureAspect::All,
    base_mip_level: 0,
    mip_level_count: None,
    base_array_layer: 0,
    array_layer_count: None,
};

/// The layout entries of [`Views::entries`].
pub(crate) fn layout(first: u32) -> [wgpu::BindGroupLayoutEntry; 3] {
    use wgpu::TextureViewDimension::{D2, D2Array};
    [(D2Array, true), (D2Array, true), (D2, false)].map({
        let mut binding = first;
        move |(view_dimension, filterable)| {
            let entry = wgpu::BindGroupLayoutEntry {
                binding,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Texture {
                    sample_type: wgpu::TextureSampleType::Float { filterable },
                    view_dimension,
                    multisampled: false,
                },
                count: None,
            };
            binding += 1;
            entry
        }
    })
}

fn array(
    device: &wgpu::Device,
    label: &str,
    (size, layers, mips): (u32, u32, u32),
    format: wgpu::TextureFormat,
) -> wgpu::Texture {
    device.create_texture(&wgpu::TextureDescriptor {
        label: Some(label),
        size: wgpu::Extent3d { width: size, height: size, depth_or_array_layers: layers },
        mip_level_count: mips,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
    })
}

fn list_texture(device: &wgpu::Device, rows: u32) -> wgpu::Texture {
    device.create_texture(&wgpu::TextureDescriptor {
        label: Some("surface decals"),
        size: wgpu::Extent3d { width: ROW as u32, height: rows, depth_or_array_layers: 1 },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgba32Float,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
    })
}

/// Bytes of a full mip chain of a square picture: `block` texels a block side, `bytes` a block.
fn chain_bytes(size: u32, block: u32, bytes: u32) -> usize {
    (0..=size.ilog2()).map(|level| ((size >> level).div_ceil(block).pow(2) * bytes) as usize).sum()
}

impl Renderer {
    /// Take `layers` in place of the ones before. A picture of the wrong size is left empty.
    pub fn upload_surface_layers(&mut self, layers: &SurfaceLayers) {
        let empty = Views::empty(&self.device);
        let maps = &layers.maps[..layers.maps.len().min(MAX_VARIATION_MAPS)];
        let maps = self.picture_array("variation maps", maps, VARIATION_MAP_SIZE, wgpu::TextureFormat::Rgba8Unorm);
        let pictures = &layers.pictures[..layers.pictures.len().min(2 * MAX_PICTURES)];
        let pictures = self
            .supports_bc()
            .then(|| {
                self.picture_array("decal pictures", pictures, LAYER_PICTURE_SIZE, wgpu::TextureFormat::Bc3RgbaUnorm)
            })
            .flatten();
        let known = pictures.as_ref().map_or(0, |view| view.texture().depth_or_array_layers());
        let list = self.decal_list(&layers.decals, known);
        let views = Views {
            maps: maps.unwrap_or(empty.maps),
            pictures: pictures.unwrap_or(empty.pictures),
            list: list.unwrap_or(empty.list),
        };
        self.shared.shadows.set_surface(&self.device, &self.shared.glossy.material, views);
        if let Some(glossy) = &mut self.glossy {
            glossy.rebind_shadows(&self.device, &self.shared.shadows);
        }
    }

    fn picture_array(
        &self,
        label: &str,
        pictures: &[Vec<u8>],
        size: u32,
        format: wgpu::TextureFormat,
    ) -> Option<wgpu::TextureView> {
        if pictures.is_empty() {
            return None;
        }
        let (block, bytes) = (format.block_dimensions().0, format.block_copy_size(None)?);
        let mips = size.ilog2() + 1;
        let texture = array(&self.device, label, (size, pictures.len() as u32, mips), format);
        for (layer, picture) in pictures.iter().enumerate() {
            if picture.len() != chain_bytes(size, block, bytes) {
                log::warn!("{label}: picture {layer} has {} bytes and is left out", picture.len());
                continue;
            }
            let mut rest = picture.as_slice();
            for level in 0..mips {
                let blocks = (size >> level).div_ceil(block);
                let (data, after) = rest.split_at((blocks * blocks * bytes) as usize);
                rest = after;
                self.queue.write_texture(
                    wgpu::TexelCopyTextureInfo {
                        texture: &texture,
                        mip_level: level,
                        origin: wgpu::Origin3d { x: 0, y: 0, z: layer as u32 },
                        aspect: wgpu::TextureAspect::All,
                    },
                    data,
                    wgpu::TexelCopyBufferLayout {
                        offset: 0,
                        bytes_per_row: Some(blocks * bytes),
                        rows_per_image: Some(blocks),
                    },
                    wgpu::Extent3d { width: blocks * block, height: blocks * block, depth_or_array_layers: 1 },
                );
            }
        }
        Some(texture.create_view(&ARRAY))
    }

    fn decal_list(&self, decals: &[SurfaceDecal], pictures: u32) -> Option<wgpu::TextureView> {
        let texels = pack(decals, pictures);
        if texels.len() <= SLOTS {
            return None;
        }
        let rows = texels.len().div_ceil(ROW) as u32;
        let texture = list_texture(&self.device, rows);
        self.queue.write_texture(
            texture.as_image_copy(),
            bytemuck::cast_slice(&texels),
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some((ROW * size_of::<Texel>()) as u32),
                rows_per_image: Some(rows),
            },
            texture.size(),
        );
        Some(texture.create_view(&Default::default()))
    }
}

/// The shader uses the same hash on (cell.x, cell.y, 0). All 16 mask bits fit exactly in an f32.
fn bucket(x: i32, y: i32) -> (usize, u16) {
    let mut h = (x as u32).wrapping_mul(1_597_334_677) ^ (y as u32).wrapping_mul(3_812_015_801);
    h = (h ^ (h >> 16)).wrapping_mul(2_246_822_519);
    h = (h ^ (h >> 13)).wrapping_mul(3_266_489_917);
    let key = (h ^ (h >> 16)) as usize;
    (key % SLOTS, 1 << ((key / SLOTS) & 15))
}

/// The list as texels: a header per slot (first texel, count), then the decals of each slot in the order given, four
/// texels each. A decal is listed in every cell its rectangle touches in plan.
fn pack(decals: &[SurfaceDecal], pictures: u32) -> Vec<Texel> {
    let mut slots: Vec<Vec<u32>> = vec![Vec::new(); SLOTS];
    let mut masks = vec![0_u16; SLOTS];
    let mut dropped = 0;
    for (index, decal) in decals.iter().enumerate() {
        if u32::from(decal.picture) >= pictures || decal.size.iter().any(|&side| !(side > 0.0 && side < 64.0)) {
            continue;
        }
        let reach = |axis: usize| {
            0.5 * (decal.right[axis] * decal.size[0]).abs()
                + 0.5 * (decal.up[axis] * decal.size[1]).abs()
                + DEPTH * decal.normal[axis].abs()
        };
        let cells = |axis: usize| {
            let (at, reach) = (decal.centre[axis], reach(axis));
            ((at - reach) / CELL).floor() as i32..=((at + reach) / CELL).floor() as i32
        };
        for x in cells(0) {
            for y in cells(1) {
                let (slot, bit) = bucket(x, y);
                masks[slot] |= bit;
                let list = &mut slots[slot];
                // Two cells of one decal can share a slot.
                if list.last() == Some(&(index as u32)) {
                    continue;
                }
                if list.len() >= MAX_IN_CELL {
                    dropped += 1;
                    continue;
                }
                list.push(index as u32);
            }
        }
    }
    if dropped > 0 {
        log::warn!("surface decals: {dropped} listings are left out, more than {MAX_IN_CELL} share a cell");
    }
    let mut texels = vec![[0.0; 4]; SLOTS];
    for (slot, list) in slots.iter().enumerate() {
        texels[slot] = [texels.len() as f32, list.len() as f32, f32::from(masks[slot]), 0.0];
        for &index in list {
            let mut decal = decals[index as usize];
            decal.relief = decal.relief.filter(|&layer| u32::from(layer) < pictures);
            texels.extend(texels_of(&decal));
        }
    }
    texels.resize(texels.len().next_multiple_of(ROW), [0.0; 4]);
    texels
}

fn texels_of(decal: &SurfaceDecal) -> [Texel; 4] {
    let [x, y, z] = decal.centre;
    let per = |axis: [f32; 3], side: f32| axis.map(|v| v / side);
    let [rx, ry, rz] = per(decal.right, decal.size[0]);
    let [ux, uy, uz] = per(decal.up, decal.size[1]);
    let [nx, ny, nz] = decal.normal;
    let [r, g, b] = decal.tint.map(|v| (v.clamp(0.0, 1.0) * 255.0).round() as u32);
    let kind = f32::from(decal.picture) + if decal.stain { 128.0 } else { 0.0 };
    [
        [x, y, z, kind],
        [rx, ry, rz, decal.opacity.clamp(0.0, 1.0)],
        // Zero retains the old colour-only path, including when the companion was unavailable.
        [ux, uy, uz, decal.relief.map_or(0.0, |layer| f32::from(layer) + 1.0)],
        // 24 bits: exact in an f32.
        [nx, ny, nz, (r | g << 8 | b << 16) as f32],
    ]
}

#[cfg(test)]
#[path = "surface_layers_gpu_tests.rs"]
mod gpu_tests;
#[cfg(test)]
#[path = "surface_layers_tests.rs"]
mod tests;
