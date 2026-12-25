//! Tangent-space lit scenery material inputs, independent of game effect indices.

use crate::TextureHandle;

/// Arithmetic used by a tangent-space surface.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum NormalModel {
    #[default]
    Bump,
    /// Doubled highlights, projected reflection masked by texture and vertex alpha.
    Reflective,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct NormalMaterialDesc {
    pub model: NormalModel,
    pub diffuse: TextureHandle,
    pub normal: TextureHandle,
    pub specular: TextureHandle,
    /// Optional perceptual roughness for enhanced direct highlights.
    pub roughness: Option<f32>,
    /// Explicit projected texture, or the live projected scene for reflective materials.
    /// Without either source the backend binds black, never an unrelated environment cube.
    pub reflection: Option<TextureHandle>,
    /// Shared UV translation for all three texture samples.
    pub uv_offset: [f32; 2],
    /// What the surface is, for the optional road surface detail and road paint (`RenderExperiments::road_detail`,
    /// `RenderExperiments::road_paint`). [`RoadSurface::Other`] keeps the material as authored with both on.
    pub surface: RoadSurface,
    /// Whose road it is and what it is made of. The default is the road the options were made for.
    pub road: RoadTraits,
}

/// What tells the roads of one place from those of another (`RenderBackend::set_road_looks`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct RoadTraits {
    /// The road's place among the looks, below [`MAX_ROAD_LOOKS`]. The strips of look 0 are 4 m wide with junctions of 10 m;
    /// those of the others may be up to 6 m wide, with junctions of 10 or 20 m, and are pale enough to need a stricter
    /// test for paint.
    pub look: u8,
    /// Concrete: the asphalt detail shows at a third of its strength.
    pub concrete: bool,
}

/// A straight piece of road under a roof, for the enhanced wet surfaces (`RenderBackend::set_sheltered_roads`): rain never
/// reaches it, so it dries towards the middle.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ShelteredRoad {
    /// Its ends on the road surface, in world space (z up).
    pub ends: [[f32; 3]; 2],
    /// How far in from the open each end is along the road, metres.
    pub depths: [f32; 2],
    /// How far the road reaches to either side of the line, metres.
    pub half_width: f32,
    /// How far above and below its line the shelter counts, metres: a street over a tunnel is out in the rain.
    pub half_height: f32,
}

/// How many sheltered pieces of road a backend takes at once.
pub const MAX_SHELTERED_ROADS: usize = 32;

/// How many looks the roads of a world can have.
pub const MAX_ROAD_LOOKS: usize = 4;

/// How much of each effect of the road options the roads of one place show, as factors on what the options say: 1 is what
/// they say, 0 is none.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RoadLook {
    /// Patches of another tone, and grime.
    pub tone: f32,
    pub wheel_paths: f32,
    /// Worn, dirty and older paint.
    pub paint_wear: f32,
    /// Oil, tar and rubber.
    pub stains: f32,
    /// Skid marks: how many.
    pub skids: f32,
    pub leaves: f32,
    /// The close-range detail.
    pub detail: f32,
    /// A factor on the asphalt's linear light.
    pub brightness: f32,
    /// Where these roads begin to look like themselves: along `x * [0] + y * [1] + [2]`, 0 is look 0 and 1 this one.
    /// `[0, 0, 1]` is this one everywhere.
    pub join: [f32; 3],
    /// The factors on the asphalt's linear light where the join is 0: what makes it the colour of look 0's.
    pub join_tint: [f32; 3],
}

impl Default for RoadLook {
    fn default() -> Self {
        Self {
            tone: 1.0,
            wheel_paths: 1.0,
            paint_wear: 1.0,
            stains: 1.0,
            skids: 1.0,
            leaves: 1.0,
            detail: 1.0,
            brightness: 1.0,
            join: [0.0, 0.0, 1.0],
            join_tint: [1.0; 3],
        }
    }
}

/// A road material the caller identified, for the enhanced road surface options. The backend only uses it while
/// those options are on.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum RoadSurface {
    /// Not a road surface: no detail layer, no paint response.
    #[default]
    Other,
    /// Plain asphalt: the close-range detail layer.
    Asphalt,
    /// Asphalt with painted lines in its diffuse (edge and centre lines, crosswalk bars): the detail layer on the
    /// asphalt and the paint response where the diffuse shows paint.
    Marking,
    /// A road strip whose diffuse alpha is its paint coverage (0 asphalt, 1 paint) instead of a reflection mask: the
    /// backend reads the paint there and puts a stand-in reflection mask in its place, whatever the options.
    MaskedMarking,
}

impl RoadSurface {
    /// The value the backend's material data carries: 0 other, 1 asphalt, 2 painted asphalt, 3 painted asphalt with a
    /// paint mask in the diffuse alpha.
    pub fn code(self) -> f32 {
        match self {
            Self::Other => 0.0,
            Self::Asphalt => 1.0,
            Self::Marking => 2.0,
            Self::MaskedMarking => 3.0,
        }
    }
}

/// The tiling detail texture of the road surface detail (`RenderBackend::set_surface_detail`): a zero-mean
/// (high-passed) height and roughness field of `size` x `size` texels that repeats across its edges.
#[derive(Debug, Clone, PartialEq)]
pub struct SurfaceDetail {
    pub size: u32,
    /// One byte per texel, rows top to bottom; 128 is the mean height.
    pub height: Vec<u8>,
    /// One byte per texel; 128 is the mean roughness.
    pub roughness: Vec<u8>,
    /// Surface slope (rise over run) of one height step across one texel.
    pub slope_per_step: f32,
    /// Perceptual roughness of one roughness step.
    pub roughness_per_step: f32,
}
