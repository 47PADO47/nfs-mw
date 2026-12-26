//! Renderer-neutral graphics interface for EA Black Box game reimplementations.
//!
//! No GPU API and no engine dependency: this crate holds the types a game hands to a renderer,
//! the [`RenderBackend`] trait renderers implement, what a renderer can do ([`Capabilities`]) and
//! the user's graphics options with the pure rule that maps them onto what is available.

pub mod api;
pub mod backend;
#[cfg(test)]
mod backend_tests;
pub mod caps;
pub mod capture;
pub mod display;
pub mod latency;
pub mod local_light;
pub use latency::{LatencySettings, LatencyStatus, ReflexMode};
pub use local_light::{BeamCutoff, LocalLight};
pub mod distortion;
pub mod effects;
pub use distortion::{DistortionRegion, ScreenDistortion, WaterDrop};
pub mod error;
pub mod film;
pub mod fireball;
pub mod picture;
pub use fireball::Fireball;
pub mod experiments;
pub mod focus;
pub mod frame;
pub mod grading;
pub use experiments::{ExperimentStats, LightingDebug, MAX_LOCAL_LIGHTS, MAX_LOCAL_SHADOWS, RenderExperiments};
pub mod handles;
pub mod material;
pub mod mesh;
pub mod normal;
pub mod projected;
pub mod rainfall;
pub mod reflection;
pub use projected::{PlanarReflectionScene, ProjectedReflectionScene};
pub mod settings;
pub mod shadow;
pub mod sky;
pub mod stats;
pub mod surface_layers;
pub mod texture;
pub mod treatment;
pub mod ui;
mod variation;
pub use surface_layers::{
    LAYER_PICTURE_SIZE, MAX_PICTURES, MAX_VARIATION_MAPS, SurfaceDecal, SurfaceLayers, VARIATION_MAP_SIZE,
};
pub use variation::{TextureVariation, VariationAxis, VariationTone};
pub mod water;
pub mod window;
pub use water::SurfaceWater;

pub use api::{GraphicsApi, ParseGraphicsApiError};
pub use backend::RenderBackend;
pub use caps::{
    AaSet, Capabilities, Denoiser, Downgrade, EnumSet, Note, Resolved, RestartSet, RtSupport, SetMember, Setting,
    TonemapSet, UpscalerSet, resolve,
};
pub use capture::{RgbaImage, ViewCaptureUi};
pub use display::{DisplaySettings, DisplayStatus, HdrMode};
pub use effects::{
    DEFAULT_SOFT_DISTANCE, EffectLayer, EffectVertex, FlameAppearance, FlameBillow, FlameVolume, FogShelter, LightHaze,
    MarkerRing, TexturedEffect,
};
pub use error::RenderError;
pub use film::{FilmEffects, LensBend};
pub use focus::{DepthOfField, FocusFilter, MotionBlur, ScreenGrade, SharpCar};
pub use frame::{
    Fog, FogBank, FrameParams, FrameStatus, Instance, InstanceKey, Projection, Scattering, SceneReuse, ShadowFlags,
    SurfaceLight,
};
pub use grading::{CUBE_SIZE_RANGE, ColourCube, ColourGrade};
pub use handles::{
    CaptureId, GlossyMaterialHandle, MeshHandle, NormalMaterialHandle, SkyMaterialHandle, TextureHandle, UiTextureId,
    WindowMaterialHandle,
};
pub use material::{
    DirectionalLight, Environment, GlossyMaterial, GlossyModel, GlossySurface, LightingRig, SkyGradient, SurfaceKind,
};
pub use mesh::{BlendMode, DrawRange, MeshDesc, Shading, Vertex};
pub use normal::{
    MAX_ROAD_LOOKS, MAX_SHELTERED_ROADS, NormalMaterialDesc, NormalModel, RoadLook, RoadSurface, RoadTraits,
    ShelteredRoad, SurfaceDetail,
};
pub use picture::{PictureGrade, PictureLook};
pub use rainfall::{RAIN_GROUPS, Rainfall};
pub use reflection::{ReflectionQuality, ReflectionScene};
pub use settings::{
    Antialiasing, AoMethod, AoQuality, AoSettings, DEFAULT_BLOOM_THRESHOLD, DEFAULT_RENDER_SCALE,
    DEFAULT_UPSCALE_SHARPNESS, GraphicsSettings, MAX_BLOOM_INTENSITY, MAX_BLOOM_THRESHOLD, MAX_EXPOSURE,
    MAX_RENDER_SCALE, MAX_TEXTURE_LOD_BIAS, MIN_EXPOSURE, MIN_RENDER_SCALE, MIN_TEXTURE_LOD_BIAS, PostEffect,
    PostSettings, RayTracing, Tonemap, UpscaleQuality, Upscaler, clamp_render_scale, clamp_texture_lod_bias,
    clamp_upscale_sharpness, fsr1_active, rcas_stops, scaled_size, suggested_temporal_texture_lod_bias,
    suggested_texture_lod_bias,
};
pub use settings::{RayReconstruction, ShadowQuality, TextureFiltering};
pub use shadow::ShadowProjection;
pub use sky::{SkyLayerKind, SkyMaterialDesc, SkyPanorama, SkyPanoramaState, SkyState, SunGlare, SunGlareLayer};
pub use stats::{BackendInfo, FramePerformance, GpuMemoryReport, GpuMemoryReporter, RenderStats, WorkloadActivity};
pub use texture::{PixelFormat, TextureDesc};
pub use treatment::{ColourLook, ColourTreatment, ColourTreatmentOverride};
pub use ui::{UiLayer, UiMesh, UiTextureComposition, UiTexturePatch, UiVertex};
pub use window::WindowMaterialDesc;

/// The former name of [`GraphicsApi`], kept so existing callers compile unchanged.
pub type Backend = GraphicsApi;
/// The former name of [`ParseGraphicsApiError`].
pub type ParseBackendError = ParseGraphicsApiError;
