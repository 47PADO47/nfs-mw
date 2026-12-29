// The light that arrives at the surfaces of the world, kept in the cells of a hash grid from frame to frame
// (`gpu/bounce/cache.rs`). A path that comes to a settled cell ends there: its light already holds every bounce after it.
struct LightCell {
    // Which place this is; 0: free.
    key: atomic<u32>,
    // The samples of this frame in steps of 1 / LIGHT_STEPS, and how many.
    red: atomic<u32>,
    green: atomic<u32>,
    blue: atomic<u32>,
    samples: atomic<u32>,
    // Frames without a sample.
    idle: u32,
    // The average of the frames before, as half floats: red and green, blue and the number of samples in it.
    settled: vec2<u32>,
};
@group(0) @binding(5) var<storage, read_write> light_cells: array<LightCell>;

const LIGHT_STEPS = 4096.0;
const LIGHT_MOST = 32.0;
