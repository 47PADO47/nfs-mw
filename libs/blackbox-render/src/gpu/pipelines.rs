//! The scene pipelines, one per target format × blend mode × shading model (`variants.rs` builds them), and the vertex
//! layouts.

use std::collections::HashMap;

/// Pipeline tables are looked up per draw bucket: a fast hash, as the keys are small and not attacker-chosen.
type FastMap<K, V> = HashMap<K, V, foldhash::fast::FixedState>;

use super::cull::Face;
use super::draw_list::{drawn_here, instance_store, instance_view};
use super::glossy::Layouts;
use super::instances::INSTANCE_LAYOUT;
use super::resources::{DEPTH_FORMAT, Shared};
use super::targets::write_mask;
use super::variants::{self, Builder, Kind, SLOTS, Variants, When};
use crate::{BlendMode, DrawRange, GlossyMaterialHandle, Shading, Vertex};

/// Draw order: opaque and alpha-tested first, blended last.
pub(super) const BLEND_ORDER: [BlendMode; 6] = [
    BlendMode::Opaque,
    BlendMode::AlphaTest,
    BlendMode::AlphaBlend,
    BlendMode::AlphaOverlay,
    BlendMode::Subtractive,
    BlendMode::Additive,
];
pub(super) const SHADINGS: [Shading; 14] = [
    Shading::Lit,
    Shading::Prelit,
    Shading::Sky,
    Shading::World,
    Shading::WorldFoliage,
    Shading::WorldEmissive,
    Shading::WorldDistant,
    Shading::PrelitDistant,
    Shading::Tree,
    Shading::WorldNoFog,
    Shading::WorldPrelit,
    Shading::WorldMarker,
    Shading::Character,
    // Last: the glossy screen draw finds its bucket at the end.
    Shading::Glossy(GlossyMaterialHandle::ANY),
];

pub(super) struct Pipelines {
    scene: Module,
    /// The glossy shader and layout, built when the first glossy pipeline is asked for.
    glossy: Option<Module>,
    glossy_layouts: Layouts,
    globals_layout: wgpu::BindGroupLayout,
    texture_layout: wgpu::BindGroupLayout,
    /// The scene shader's tables, by `index(blend, shading, face)`. A format gets its own the first time a scene is
    /// drawn into it.
    sets: FastMap<(wgpu::TextureFormat, Set), Variants>,
    /// The glossy shader's tables per format and clip plane, by [`variants::slot`].
    glossy_sets: FastMap<(wgpu::TextureFormat, bool), Variants>,
    /// Draws discard fragments behind the view's clip plane (a planar capture). The main view leaves it off, keeping
    /// early depth testing.
    clip: bool,
    format: wgpu::TextureFormat,
    maker: Maker,
}

/// The variants of the scene shader's pipelines for one format.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Set {
    Plain,
    /// For the draws [`equal_depth`] allows, in a pass whose depth the camera prepass already filled: `Equal` with no
    /// depth write. The rest use the plain set.
    Prepared,
    /// Discards fragments behind the view's clip plane.
    Clip,
}

impl Set {
    /// Which slots of the table hold a pipeline.
    fn valid(self) -> fn(usize) -> bool {
        match self {
            Self::Plain | Self::Clip => |i| {
                let (blend_face, shading) = split(i);
                variants::used_slot(blend_face) && !matches!(shading, Shading::Glossy(_))
            },
            Self::Prepared => |i| {
                let (blend_face, shading) = split(i);
                equal_depth(variants::key(blend_face).0, shading)
            },
        }
    }
}

/// A shader module and the pipeline layout it is used with.
#[derive(Clone)]
struct Module {
    shader: wgpu::ShaderModule,
    layout: wgpu::PipelineLayout,
}

/// What every pipeline is made with.
#[derive(Clone)]
struct Maker {
    device: wgpu::Device,
    cache: Option<wgpu::PipelineCache>,
    /// The scene shader reads its instances from the instance store (bind group 3) through a slot per instance.
    /// The glossy shader keeps reading matrices.
    store: bool,
}

pub(super) fn index(blend: BlendMode, shading: Shading, face: Face) -> usize {
    let s = SHADINGS.iter().position(|&m| m.same_pipeline(shading)).unwrap_or(0);
    variants::slot(blend, face) * SHADINGS.len() + s
}

/// The blend mode and face slot, and the shading, of an [`index`].
fn split(index: usize) -> (usize, Shading) {
    (index / SHADINGS.len(), SHADINGS[index % SHADINGS.len()])
}

/// Tell `builder` which pipelines a mesh with this draw takes. `original`: the world's own materials are drawn.
pub(super) fn mark(builder: &mut Builder, draw: &DrawRange, original: bool) {
    // A single-sided draw keeps the other faces once a mirror is involved, and any mesh may be seen in one.
    let faces: &[Face] = match draw.two_sided {
        true => &[Face::Both],
        false => &[Face::Front, Face::Back],
    };
    for &face in faces {
        let slot = variants::slot(draw.blend, face);
        match draw.shading {
            Shading::Glossy(_) => builder.mark(Kind::Glossy, slot),
            Shading::WorldNormal(_) if original => builder.mark(Kind::Normal, slot),
            Shading::WorldWindow(_) if original => builder.mark(Kind::Window, slot),
            _ => {
                for shading in SHADINGS.into_iter().filter(|&s| drawn_here(draw, s, false, original)) {
                    builder.mark(Kind::Scene, index(draw.blend, shading, face));
                }
            }
        }
    }
}

/// Mark what the menus' room, the city and every car draw with, before the first of them is loaded: a start without cached
/// shaders then builds those in one go instead of one round for each thing that arrives.
pub(super) fn mark_usual(builder: &mut Builder) {
    use BlendMode::{Additive, AlphaBlend, AlphaTest, Opaque};
    for blend in [Opaque, AlphaTest, AlphaBlend, Additive] {
        for shading in [Shading::Prelit, Shading::World] {
            builder.mark(Kind::Scene, index(blend, shading, Face::Both));
        }
    }
    for (blend, face) in [
        (Opaque, Face::Both),
        (Opaque, Face::Front),
        (Opaque, Face::Back),
        (AlphaTest, Face::Both),
        (AlphaBlend, Face::Front),
        (AlphaBlend, Face::Back),
    ] {
        builder.mark(Kind::Glossy, variants::slot(blend, face));
    }
}

/// Whether a draw may read the screen-space sun masks: only the draws the depth prepass covers (opaque and alpha-tested)
/// are the surface those masks were made for. A blended draw keeps the shadow maps (`SCREEN_SHADOW_MASK`).
pub(super) fn reads_screen_shadow_mask(blend: BlendMode) -> bool {
    matches!(blend, BlendMode::Opaque | BlendMode::AlphaTest)
}

/// Pipelines in one set: every blend mode and shading, for every face setting.
const SET_LEN: usize = SLOTS * SHADINGS.len();

/// Whether an opaque lit draw can test `Equal` against the camera prepass's depth. The prepass draws every opaque
/// draw at the same clip position (`@invariant` in both shaders, the same model and view-projection), so a visible
/// fragment has exactly the depth the prepass wrote. Glossy draws (the prepass skips those without their material),
/// sky, blended and alpha-tested draws keep the plain test: the prepass does not always cover them, or it samples
/// its cutout with another LOD bias than the colour pass.
fn equal_depth(blend: BlendMode, shading: Shading) -> bool {
    blend == BlendMode::Opaque && matches!(shading, Shading::Lit | Shading::Prelit | Shading::PrelitDistant)
}

const ADDITIVE: wgpu::BlendState = wgpu::BlendState {
    color: wgpu::BlendComponent {
        src_factor: wgpu::BlendFactor::SrcAlpha,
        dst_factor: wgpu::BlendFactor::One,
        operation: wgpu::BlendOperation::Add,
    },
    alpha: wgpu::BlendComponent::OVER,
};

pub(super) const SUBTRACTIVE: wgpu::BlendState = wgpu::BlendState {
    color: wgpu::BlendComponent {
        src_factor: wgpu::BlendFactor::Zero,
        dst_factor: wgpu::BlendFactor::OneMinusSrc,
        operation: wgpu::BlendOperation::Add,
    },
    alpha: wgpu::BlendComponent {
        src_factor: wgpu::BlendFactor::Zero,
        dst_factor: wgpu::BlendFactor::OneMinusSrc,
        operation: wgpu::BlendOperation::Add,
    },
};

pub(super) const VERTEX_ATTRIBUTES: [wgpu::VertexAttribute; 4] =
    wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x3, 2 => Unorm8x4, 3 => Float32x2];

impl Pipelines {
    /// The shader and layout of the pipelines. None is built yet: the settings that come next decide which format the
    /// scene is drawn into (see [`Self::use_format`]).
    pub(super) fn new(
        device: &wgpu::Device,
        format: wgpu::TextureFormat,
        shared: &Shared,
        cache: Option<&wgpu::PipelineCache>,
    ) -> Self {
        let store = instance_store::supported(device);
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("scene shader"),
            source: wgpu::ShaderSource::Wgsl(
                format!(
                    "{}\n{}\n{}\n{}\n{}",
                    blackbox_gpu_passes::WEATHER_FOG_WGSL,
                    instance_view::instance_source(include_str!("../shaders/scene.wgsl"), store.then_some(3)),
                    include_str!("../shaders/world_surface.wgsl"),
                    crate::shadow_receiver_source("2"),
                    crate::texture_variation_source(2, crate::LAYER_BINDING)
                )
                .into(),
            ),
        });
        let instances = store.then(|| instance_store::layout(device));
        let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("scene"),
            bind_group_layouts: &[
                Some(&shared.bindings.globals_layout),
                Some(&shared.bindings.texture_layout),
                Some(&shared.glossy.material),
                instances.as_ref(),
            ][..3 + usize::from(store)],
            immediate_size: 0,
        });
        Self {
            scene: Module { shader, layout },
            glossy: None,
            glossy_layouts: shared.glossy.clone(),
            globals_layout: shared.bindings.globals_layout.clone(),
            texture_layout: shared.bindings.texture_layout.clone(),
            sets: FastMap::default(),
            glossy_sets: FastMap::default(),
            clip: false,
            format,
            maker: Maker { device: device.clone(), cache: cache.cloned(), store },
        }
    }

    /// Draw into `format` from now on, with tables of its own from the first time on: the scene shader's, and the glossy
    /// shader's the first time `glossy` is set. `builder` builds them. Everything stays for later switches.
    pub(super) fn use_format(&mut self, builder: &mut Builder, format: wgpu::TextureFormat, glossy: bool) {
        self.format = format;
        // The game's clipped views hold a car over a floor, and only some of its menus have one.
        let when = if self.clip { When::Later } else { When::Now };
        // A clipped capture never has a camera prepass, so it needs no depth-prepared set.
        let sets: &[Set] = if self.clip { &[Set::Clip] } else { &[Set::Plain, Set::Prepared] };
        for &set in sets {
            self.sets.entry((format, set)).or_insert_with(|| {
                let (maker, module) = (self.maker.clone(), self.scene.clone());
                builder.table((Kind::Scene, when), (SET_LEN, set.valid()), move |i| {
                    let (blend_face, shading) = split(i);
                    let (blend, face) = variants::key(blend_face);
                    maker.make(&module, format, (blend, shading, face), set)
                })
            });
        }
        if !glossy || self.glossy_sets.contains_key(&(format, self.clip)) {
            return;
        }
        let module = match &self.glossy {
            Some(module) => module.clone(),
            None => self.glossy.insert(self.glossy_module()).clone(),
        };
        let (maker, set) = (self.maker.clone(), if self.clip { Set::Clip } else { Set::Plain });
        let table = builder.table((Kind::Glossy, when), (SLOTS, variants::used_slot), move |slot| {
            let (blend, face) = variants::key(slot);
            maker.make(&module, format, (blend, Shading::Glossy(GlossyMaterialHandle::ANY), face), set)
        });
        self.glossy_sets.insert((format, self.clip), table);
    }

    /// Pick the variants that discard fragments behind the clip plane. Only a planar-reflection capture sets it: the
    /// discard would disable early depth for the main view.
    pub(super) fn use_clip(&mut self, clip: bool) {
        self.clip = clip;
    }

    /// How many plain and glossy pipelines exist for `format` (the depth-prepared variants are not counted).
    #[cfg(test)]
    pub(super) fn count(&self, format: wgpu::TextureFormat) -> usize {
        self.sets.get(&(format, Set::Plain)).map_or(0, Variants::count)
            + self.glossy_sets.get(&(format, false)).map_or(0, Variants::count)
    }

    /// Whether the glossy shader has been compiled.
    #[cfg(test)]
    pub(super) fn has_glossy(&self) -> bool {
        self.glossy.is_some()
    }

    fn glossy_module(&self) -> Module {
        let device = &self.maker.device;
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("glossy shader"),
            source: wgpu::ShaderSource::Wgsl(
                format!(
                    "{}\n{}\n{}",
                    super::glossy::SHADER,
                    crate::shadow_receiver_source("3"),
                    blackbox_gpu_passes::WEATHER_FOG_WGSL
                )
                .into(),
            ),
        });
        let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("glossy"),
            bind_group_layouts: &[
                Some(&self.globals_layout),
                Some(&self.texture_layout),
                Some(&self.glossy_layouts.scene),
                Some(&self.glossy_layouts.material),
            ],
            immediate_size: 0,
        });
        Module { shader, layout }
    }

    /// The pipeline for the current format, or `None` for glossy shading before it is in use. With
    /// `depth_prepared` (the camera prepass filled this pass's depth) an [`equal_depth`] draw takes its
    /// depth-prepared variant; every other draw keeps the plain one.
    pub(super) fn get(
        &self,
        blend: BlendMode,
        shading: Shading,
        depth_prepared: bool,
        face: Face,
    ) -> Option<&wgpu::RenderPipeline> {
        if matches!(shading, Shading::Glossy(_)) {
            return Some(self.glossy_sets.get(&(self.format, self.clip))?.get(variants::slot(blend, face)));
        }
        let set = match self.clip {
            true => Set::Clip,
            false if depth_prepared && equal_depth(blend, shading) => Set::Prepared,
            false => Set::Plain,
        };
        Some(self.sets.get(&(self.format, set))?.get(index(blend, shading, face)))
    }
}

impl Maker {
    /// The pipeline of one blend mode, shading and face setting. `module` is the shader's of that shading.
    fn make(
        &self,
        module: &Module,
        format: wgpu::TextureFormat,
        (blend_mode, shading, face): (BlendMode, Shading, Face),
        set: Set,
    ) -> wgpu::RenderPipeline {
        let vertex_layout = wgpu::VertexBufferLayout {
            array_stride: std::mem::size_of::<Vertex>() as u64,
            step_mode: wgpu::VertexStepMode::Vertex,
            attributes: &VERTEX_ATTRIBUTES,
        };
        let (entry, blend, depth_write) = match blend_mode {
            BlendMode::Opaque => ("fs_opaque", None, true),
            BlendMode::AlphaTest => ("fs_alpha_test", None, true),
            BlendMode::AlphaBlend | BlendMode::AlphaOverlay => {
                ("fs_blend", Some(wgpu::BlendState::ALPHA_BLENDING), false)
            }
            BlendMode::Subtractive => ("fs_blend", Some(SUBTRACTIVE), false),
            BlendMode::Additive => ("fs_blend", Some(ADDITIVE), false),
        };
        let label = match set {
            Set::Plain => format!("{blend_mode:?} {shading:?} {face:?} {format:?}"),
            Set::Prepared => format!("{blend_mode:?} {shading:?} {face:?} {format:?} depth prepared"),
            Set::Clip => format!("{blend_mode:?} {shading:?} {face:?} {format:?} clipped"),
        };
        // The prepass wrote this depth with the same clip position, so the draw keeps it: no write needed.
        let (depth_compare, depth_write) = match set {
            Set::Prepared => (wgpu::CompareFunction::Equal, false),
            Set::Plain | Set::Clip => (wgpu::CompareFunction::GreaterEqual, depth_write),
        };
        let prelit = !matches!(shading, Shading::Lit | Shading::Character | Shading::Glossy(_));
        let world_kind = match shading {
            Shading::World
            | Shading::WorldMarker
            | Shading::WorldFoliage
            | Shading::WorldDistant
            | Shading::WorldEmissive => 1.0,
            Shading::Tree => 2.0,
            Shading::WorldPrelit => 3.0,
            Shading::WorldNoFog => 4.0,
            _ => 0.0,
        };
        // Light painted on a see-through card: nothing but its emission shows.
        let glow_card = shading == Shading::WorldEmissive && blend_mode == BlendMode::Additive;
        let clip_plane = f64::from(u8::from(set == Set::Clip));
        let screen_mask = f64::from(u8::from(reads_screen_shadow_mask(blend_mode)));
        let constants = [
            ("MASKED_EMISSIVE", f64::from(u8::from(shading == Shading::WorldEmissive))),
            ("GLOW_CARD", f64::from(u8::from(glow_card))),
            ("PRELIT", f64::from(u8::from(prelit))),
            ("CHARACTER", f64::from(u8::from(shading == Shading::Character))),
            ("FOG", f64::from(u8::from(shading != Shading::Sky))),
            ("WORLD_KIND", world_kind),
            ("WORLD_MARKER", f64::from(u8::from(shading == Shading::WorldMarker))),
            ("LEAVES", f64::from(u8::from(matches!(shading, Shading::Tree | Shading::WorldFoliage)))),
            ("DISTANT_SCENERY", f64::from(u8::from(matches!(shading, Shading::WorldDistant | Shading::PrelitDistant)))),
            ("NIGHT_OPAQUE", f64::from(u8::from(blend_mode == BlendMode::Opaque))),
            ("FOG_SHARE", f64::from(u8::from(!matches!(blend_mode, BlendMode::Additive | BlendMode::Subtractive)))),
            ("CLIP_PLANE", clip_plane),
            ("SCREEN_SHADOW_MASK", screen_mask),
        ];
        // The glossy shader has its own module and layout, and only the clip and screen mask overrides.
        let glossy_constants = [("CLIP_PLANE", clip_plane), ("SCREEN_SHADOW_MASK", screen_mask)];
        let (constants, instances): (&[(&str, f64)], _) = match shading {
            Shading::Glossy(_) => (&glossy_constants, INSTANCE_LAYOUT),
            _ => (&constants, instance_view::instance_layout(self.store)),
        };
        blackbox_gpu_passes::compile::render(
            &self.device,
            &wgpu::RenderPipelineDescriptor {
                label: Some(&label),
                layout: Some(&module.layout),
                vertex: wgpu::VertexState {
                    module: &module.shader,
                    entry_point: Some("vs_main"),
                    compilation_options: wgpu::PipelineCompilationOptions { constants, ..Default::default() },
                    buffers: &[Some(vertex_layout), Some(instances)],
                },
                primitive: wgpu::PrimitiveState {
                    topology: wgpu::PrimitiveTopology::TriangleList,
                    cull_mode: face.cull_mode(),
                    ..Default::default()
                },
                depth_stencil: Some(wgpu::DepthStencilState {
                    format: DEPTH_FORMAT,
                    depth_write_enabled: Some(depth_write),
                    // Reverse Z: near = 1, far = 0. A prepared draw passes only where the prepass depth is its own.
                    depth_compare: Some(depth_compare),
                    stencil: Default::default(),
                    bias: Default::default(),
                }),
                multisample: Default::default(),
                fragment: Some(wgpu::FragmentState {
                    module: &module.shader,
                    entry_point: Some(entry),
                    compilation_options: wgpu::PipelineCompilationOptions { constants, ..Default::default() },
                    targets: &[Some(wgpu::ColorTargetState { format, blend, write_mask: write_mask(format) })],
                }),
                multiview_mask: None,
                cache: self.cache.as_ref(),
            },
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_shading_has_its_own_slot_and_glossy_stays_last() {
        let slots: Vec<usize> = SHADINGS.iter().map(|&s| index(BlendMode::Opaque, s, Face::Both)).collect();
        assert_eq!(slots, (0..SHADINGS.len()).collect::<Vec<_>>(), "no two shadings share a pipeline slot");
        assert_eq!(index(BlendMode::Opaque, Shading::Character, Face::Both), SHADINGS.len() - 2);
        assert!(matches!(SHADINGS[SHADINGS.len() - 1], Shading::Glossy(_)));
    }

    #[test]
    fn only_prepass_draws_read_the_screen_shadow_masks() {
        assert!(reads_screen_shadow_mask(BlendMode::Opaque) && reads_screen_shadow_mask(BlendMode::AlphaTest));
        for blend in [BlendMode::AlphaBlend, BlendMode::AlphaOverlay, BlendMode::Subtractive, BlendMode::Additive] {
            assert!(!reads_screen_shadow_mask(blend), "{blend:?} is not in the depth prepass");
        }
    }

    #[test]
    fn characters_keep_the_plain_depth_test() {
        assert!(!equal_depth(BlendMode::Opaque, Shading::Character));
    }
}
