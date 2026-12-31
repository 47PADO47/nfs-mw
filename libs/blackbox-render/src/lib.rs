//! Renderer for EA Black Box game reimplementations.
//!
//! The public API is backend-neutral: callers hand over meshes (the games'
//! common 36-byte vertex), textures and per-frame instance lists, and never see
//! a `wgpu` type. Everything runs on `wgpu`, which gives Vulkan, Direct3D 12
//! and OpenGL.
//!
//! The renderer-neutral types (meshes, textures, frame parameters, effect and UI layers, post and
//! upscale settings, the graphics API enum) live in `blackbox-gfx` and are re-exported here, so
//! callers keep importing them from this crate.
//!
//! Layout:
//! - [`options`](crate::RendererOptions): how a renderer is created;
//! - `gpu/`: the wgpu implementation (device setup, resources, pipelines, the scene targets (the
//!   surface itself, or an offscreen image), the post-process chain, frames).

// Proving `wgpu::RenderPipeline: Send` for the parallel pipeline builds walks wgpu's whole hub of resource types.
#![recursion_limit = "256"]

mod caps;
mod gpu;
mod options;
mod ray_session;
#[cfg(test)]
mod shader_tests;

pub use blackbox_gfx::{
    Antialiasing, Backend, BlendMode, DEFAULT_RENDER_SCALE, DEFAULT_SOFT_DISTANCE, DEFAULT_UPSCALE_SHARPNESS,
    DirectionalLight, DrawRange, EffectLayer, EffectVertex, FrameParams, GlossyMaterial, GlossyMaterialHandle,
    GlossyModel, GraphicsApi, Instance, LightingRig, MAX_RENDER_SCALE, MAX_TEXTURE_LOD_BIAS, MIN_RENDER_SCALE,
    MIN_TEXTURE_LOD_BIAS, MeshDesc, MeshHandle, ParseBackendError, ParseGraphicsApiError, PixelFormat, PostEffect,
    PostSettings, RenderError, Shading, SkyGradient, TextureDesc, TextureHandle, TexturedEffect, UiLayer, UiMesh,
    UiTextureId, UiTexturePatch, UiVertex, Upscaler, Vertex, clamp_render_scale, clamp_texture_lod_bias,
    clamp_upscale_sharpness, scaled_size, suggested_temporal_texture_lod_bias, suggested_texture_lod_bias,
};
pub use gpu::{Renderer, available_apis, on_out_of_memory, simulate_out_of_memory};
pub use options::RendererOptions;
pub use ray_session::{RaySession, ray_session, want_rays};

/// The shadow receiver WGSL with its bind group set to `group`: the sun, cascade and projected shadows
/// (`shaders/shadow_receiver.wgsl`), then the local lights (`shaders/local_lights.wgsl`).
/// Texture variation with the surface layers (variation maps and decals), whose three textures sit in `group` from
/// binding `first` on.
pub(crate) fn texture_variation_source(group: u32, first: u32) -> String {
    let layers = include_str!("shaders/surface_layers.wgsl")
        .replace("LAYER_GROUP", &group.to_string())
        .replace("LAYER_MAPS", &first.to_string())
        .replace("LAYER_PICTURES", &(first + 1).to_string())
        .replace("LAYER_LIST", &(first + 2).to_string());
    format!("{}\n{layers}", include_str!("shaders/texture_variation.wgsl"))
}

/// The first of the surface layers' bindings in the shadow receiver group.
pub(crate) const LAYER_BINDING: u32 = 10;

pub(crate) fn shadow_receiver_source(group: &str) -> String {
    concat!(
        include_str!("shaders/shadow_receiver.wgsl"),
        "\n",
        include_str!("shaders/underbody.wgsl"),
        include_str!("shaders/local_lights.wgsl"),
        include_str!("shaders/window_rooms.wgsl"),
        "\n",
        include_str!("shaders/rain_film.wgsl")
    )
    .replace("SHADOW_GROUP", group)
}
