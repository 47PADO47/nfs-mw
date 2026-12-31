//! Shadow-only eligibility and alpha rules alongside the shared reflection geometry.
use super::{FastMap, Scene, mesh::Draft};
use blackbox_gfx::{
    BlendMode, FrameParams, Instance, MeshDesc, NormalMaterialDesc, NormalModel, RenderExperiments, Shading,
};

/// A vertex no draw has used yet in [`classify`].
const UNSEEN: u8 = u8::MAX;
/// Glass and glowing artwork: no shadow, and only rays that ask for it stop there.
const UNSOLID: u8 = 6;
/// The same for glass drawn over its surroundings, which only path tracing sees.
const UNSOLID_OVERLAY: u8 = 7;

pub(super) fn classify(
    mesh: &mut Draft,
    desc: &MeshDesc<'_>,
    layers: &[Option<u32>],
    surfaces: &[Option<NormalMaterialDesc>],
) {
    // New vertices already have mode zero. Without cutouts no corner can need a different mode or a copy.
    if !mesh.has_cutouts {
        return;
    }
    // The mode each source vertex was first used with, by index: every triangle corner looks it up, so a table instead
    // of a map. Copies made below are appended past its end and never looked up.
    let mut first = vec![UNSEEN; mesh.vertices.len()];
    let mut copies = FastMap::default();
    let mut at = 0;
    for ((draw, layer), surface) in desc.draws.iter().zip(layers).zip(surfaces) {
        if super::mesh::draw_layer(draw, *layer).is_none() {
            continue;
        }
        // 0 opaque, 1 ordinary cutout, 2 tree/window, 3 doubled prelit, 4 reflective normal, 5 world, 6 and 7 not solid.
        let mode: u8 = match (draw.blend, draw.shading) {
            (BlendMode::AlphaBlend | BlendMode::Additive, _) => UNSOLID,
            (BlendMode::AlphaOverlay, _) => UNSOLID_OVERLAY,
            (BlendMode::AlphaTest, Shading::Tree | Shading::WorldWindow(_)) => 2,
            (BlendMode::AlphaTest, Shading::WorldPrelit) => 3,
            (
                BlendMode::AlphaTest,
                Shading::World | Shading::WorldFoliage | Shading::WorldDistant | Shading::WorldNoFog,
            ) => 5,
            (BlendMode::AlphaTest, Shading::WorldNormal(_))
                if surface.is_some_and(|s| s.model == NormalModel::Reflective) =>
            {
                4
            }
            (BlendMode::AlphaTest, _) => 1,
            _ => 0,
        };
        let end = at + draw.index_count as usize / 3;
        for triangle in &mut mesh.triangles[at..end] {
            for index in &mut triangle[..3] {
                let original = *index;
                let previous = &mut first[original as usize];
                if *previous == UNSEEN {
                    *previous = mode;
                }
                if *previous == mode {
                    mesh.vertices[original as usize].set_shadow_mode(mode);
                    continue;
                }
                *index = *copies.entry((original, mode)).or_insert_with(|| {
                    let mut vertex = mesh.vertices[original as usize];
                    vertex.set_shadow_mode(mode);
                    let id = mesh.vertices.len() as u32;
                    mesh.vertices.push(vertex);
                    id
                });
            }
        }
        at = end;
    }
}
impl Scene {
    pub(super) fn select_shadow_casters(
        &mut self,
        candidates: &[Instance],
        frame: &FrameParams,
        options: &RenderExperiments,
        active: bool,
    ) {
        self.shadow.clear();
        if !active {
            return;
        }
        let sun = (-frame.light_dir).normalize_or_zero();
        let spread = match options.ray_soft_shadows {
            true => options.ray_shadow_length * options.sun_angle.to_radians().tan(),
            false => 0.0,
        };
        for instance in candidates {
            if !instance.shadow.cast {
                continue;
            }
            let Some(mesh) = self.meshes.get(&instance.mesh.raw()) else { continue };
            let center = instance.transform.transform_point3(mesh.center) - frame.camera_position;
            // Frobenius norm is a conservative scale bound, including sheared instances.
            let scale = (instance.transform.x_axis.truncate().length_squared()
                + instance.transform.y_axis.truncate().length_squared()
                + instance.transform.z_axis.truncate().length_squared())
            .sqrt();
            let radius = mesh.radius * scale;
            let travel = center.dot(sun).clamp(0.0, options.ray_shadow_length);
            if (center - sun * travel).length() > options.ray_shadow_range + radius + spread {
                continue;
            }
            self.shadow.push(*instance);
        }
    }
}
