//! Immutable per-mesh BLAS and compact CPU hit-shading sidecar.
use super::{triangles::Triangles, vertex::Vertex};
use blackbox_gfx::{BlendMode, MeshDesc, Shading};
use wgpu::util::DeviceExt;

/// The hit data of a mesh while the passes over its draws still change it. [`Draft::finish`] keeps it as a [`Mesh`].
pub(super) struct Draft {
    pub vertices: Vec<Vertex>,
    /// Three corners and the hit flags, in draw order.
    pub triangles: Vec<[u32; 4]>,
    /// At least one included triangle uses alpha testing or blending.
    pub has_cutouts: bool,
    pub textures: Vec<usize>,
}
pub(super) struct Mesh {
    pub blas: Option<wgpu::Blas>,
    pub center: glam::Vec3,
    pub radius: f32,
    pub vertices: Box<[Vertex]>,
    pub triangles: Triangles,
    pub textures: Vec<usize>,
    /// Alpha-tested triangles, stored first. The rest form a second, `OPAQUE` BLAS geometry whose
    /// shadow-ray hits commit without shader involvement; see [`Draft::finish`].
    pub cutouts: u32,
}
/// Whether `draw` enters the ray scene: its texture layer and whether its triangles belong in non-opaque geometry 0.
/// Car glass and glowing sign artwork are blended: the shaders that want them ask for them, and they cast no shadow
/// (`shadow::UNSOLID`).
pub(super) fn draw_layer(draw: &blackbox_gfx::DrawRange, layer: Option<u32>) -> Option<(u32, bool)> {
    if matches!(draw.shading, Shading::Sky | Shading::SkyLayer(_)) {
        return None;
    }
    let layer = layer?;
    match (draw.blend, draw.shading) {
        (BlendMode::Opaque, _) => Some((layer, false)),
        (BlendMode::AlphaTest, _)
        | (BlendMode::AlphaBlend | BlendMode::AlphaOverlay, Shading::Glossy(_))
        | (BlendMode::Additive, Shading::World | Shading::WorldEmissive) => Some((layer, true)),
        _ => None,
    }
}

impl Draft {
    pub fn new(desc: &MeshDesc<'_>, layers: &[Option<u32>]) -> Option<Self> {
        let mut has_cutouts = false;
        let mut triangles = Vec::with_capacity(desc.indices.len() / 3);
        // The layers of the draws that gave triangles: the low half of every triangle's flags, collected per draw.
        let mut textures = std::collections::BTreeSet::new();
        for (draw, layer) in desc.draws.iter().zip(layers) {
            let Some((layer, non_opaque)) = draw_layer(draw, *layer) else { continue };
            let kind = match draw.shading {
                Shading::World
                | Shading::WorldFoliage
                | Shading::WorldDistant
                | Shading::WorldNormal(_)
                | Shading::Tree => 1,
                Shading::Lit => 2,
                Shading::WorldEmissive => 3,
                Shading::WorldWindow(_) => 4,
                Shading::Glossy(h) if h.raw() < super::bindings::MAX_MATERIALS => h.raw() as u32 + 5,
                Shading::Glossy(_) => 2,
                _ => 0,
            };
            let flags = layer
                | ((kind & 255) << 16)
                | ((kind >> 8) << 26)
                | (u32::from(non_opaque) << 24)
                | (u32::from(!draw.two_sided) << 25);
            let start = draw.first_index as usize;
            let end = start.checked_add(draw.index_count as usize)?;
            if end - start >= 3 {
                has_cutouts |= non_opaque;
                textures.insert(layer as usize);
            }
            for triangle in desc.indices.get(start..end)?.as_chunks::<3>().0 {
                let mut ids = [0; 3];
                for (id, index) in ids.iter_mut().zip(triangle) {
                    let value = i64::from(*index) + i64::from(draw.base_vertex);
                    if value < 0 || value >= desc.vertices.len() as i64 {
                        return None;
                    }
                    *id = value as u32;
                }
                triangles.push([ids[0], ids[1], ids[2], flags]);
            }
        }
        if triangles.is_empty() {
            return None;
        }
        let vertices: Vec<_> = desc
            .vertices
            .iter()
            .map(|v| {
                let [blue, green, red, alpha] = v.color_bgra;
                Vertex::new(v.position, v.normal, [red, green, blue, alpha], v.uv)
            })
            .collect();
        Some(Self { vertices, triangles, has_cutouts, textures: textures.into_iter().collect() })
    }
    /// Moves alpha-tested triangles (flag bit 24) ahead of opaque ones, keeping each group's order.
    /// Runs once after per-draw passes that walk `triangles` in draw order. Opaque-blend triangles
    /// then form their own BLAS geometry flagged `OPAQUE`: the sun-shadow query confirms such hits
    /// unconditionally anyway, and reflection rays force every hit non-opaque. A hit in geometry 1 is
    /// at triangle `cutouts + primitive_index`; the reflection shader reads `cutouts` from the
    /// instance's winding word.
    pub fn finish(self) -> Mesh {
        let Self { vertices, triangles, has_cutouts, textures } = self;
        let (ordered, cutouts) = if has_cutouts {
            let (mut ordered, opaque): (Vec<[u32; 4]>, Vec<[u32; 4]>) =
                triangles.into_iter().partition(|t| t[3] & (1 << 24) != 0);
            let cutouts = ordered.len() as u32;
            ordered.extend(opaque);
            (ordered, cutouts)
        } else {
            (triangles, 0)
        };
        let mut low = glam::Vec3::splat(f32::INFINITY);
        let mut high = glam::Vec3::splat(f32::NEG_INFINITY);
        for v in &vertices {
            let p = glam::Vec3::from_array(v.position);
            low = low.min(p);
            high = high.max(p);
        }
        let center = (low + high) * 0.5;
        let radius = (high - low).length() * 0.5;
        let triangles = Triangles::new(&ordered, vertices.len());
        Mesh { blas: None, center, radius, vertices: vertices.into_boxed_slice(), triangles, textures, cutouts }
    }
}
impl Mesh {
    /// Create the BLAS and its inputs, unless the mesh has one. [`Builds::submit`] fills it.
    pub fn build(&mut self, device: &wgpu::Device, builds: &mut Builds) {
        if self.blas.is_some() {
            return;
        }
        let vertices = &self.vertices;
        let indices: Vec<u32> = self.triangles.corners().flatten().collect();
        let vertex_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("RT BLAS vertices"),
            contents: bytemuck::cast_slice::<Vertex, u8>(vertices),
            usage: wgpu::BufferUsages::BLAS_INPUT,
        });
        let index_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("RT BLAS indices"),
            contents: bytemuck::cast_slice(&indices),
            usage: wgpu::BufferUsages::BLAS_INPUT,
        });
        let split = self.cutouts as usize * 3;
        let sizes: Vec<_> = [
            (0, split, wgpu::AccelerationStructureGeometryFlags::empty()),
            (split, indices.len(), wgpu::AccelerationStructureGeometryFlags::OPAQUE),
        ]
        .into_iter()
        .filter(|(start, end, _)| end > start)
        .map(|(start, end, flags)| {
            let size = wgpu::BlasTriangleGeometrySizeDescriptor {
                vertex_format: wgpu::VertexFormat::Float32x3,
                vertex_count: vertices.len() as u32,
                index_format: Some(wgpu::IndexFormat::Uint32),
                index_count: Some((end - start) as u32),
                flags,
            };
            (start as u32, size)
        })
        .collect();
        let blas = device.create_blas(
            &wgpu::CreateBlasDescriptor {
                label: Some("RT resident mesh"),
                flags: wgpu::AccelerationStructureFlags::PREFER_FAST_TRACE,
                update_mode: wgpu::AccelerationStructureUpdateMode::Build,
            },
            wgpu::BlasGeometrySizeDescriptors::Triangles {
                descriptors: sizes.iter().map(|(_, size)| size.clone()).collect(),
            },
        );
        builds.0.push(Build { blas: blas.clone(), sizes, vertex_buffer, index_buffer });
        self.blas = Some(blas);
    }
}

/// One BLAS waiting to be filled: its geometries (first index and size) and their data.
struct Build {
    blas: wgpu::Blas,
    sizes: Vec<(u32, wgpu::BlasTriangleGeometrySizeDescriptor)>,
    vertex_buffer: wgpu::Buffer,
    index_buffer: wgpu::Buffer,
}

/// The BLASes created since the last submission. They go out together: a submission each cost the frame more than
/// recording them.
#[derive(Default)]
pub(super) struct Builds(Vec<Build>);
impl Builds {
    /// Build every waiting BLAS, before the TLAS that refers to them.
    pub fn submit(self, device: &wgpu::Device, queue: &wgpu::Queue) {
        if self.0.is_empty() {
            return;
        }
        let entries: Vec<_> = self
            .0
            .iter()
            .map(|build| {
                let geometries = build.sizes.iter().map(|(first, size)| wgpu::BlasTriangleGeometry {
                    size,
                    vertex_buffer: &build.vertex_buffer,
                    first_vertex: 0,
                    vertex_stride: size_of::<Vertex>() as u64,
                    index_buffer: Some(&build.index_buffer),
                    first_index: Some(*first),
                    transform_buffer: None,
                    transform_buffer_offset: None,
                });
                wgpu::BlasBuildEntry {
                    blas: &build.blas,
                    geometry: wgpu::BlasGeometries::TriangleGeometries(geometries.collect()),
                }
            })
            .collect();
        let mut encoder = device.create_command_encoder(&Default::default());
        encoder.build_acceleration_structures(&entries, std::iter::empty());
        queue.submit([encoder.finish()]);
    }
}
