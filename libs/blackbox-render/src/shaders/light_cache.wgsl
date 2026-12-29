// The light that arrives at the surfaces of the world, kept in the cells of a hash grid from frame to frame
// (`gpu/bounce/cache.rs`). A path that comes to a settled cell ends there: its total light already holds every bounce
// after it. The indirect part alone (without the surface's own direct sun and lamps) is kept beside it so reflections
// can light their hits with crisp direct sun and lamps plus the cached indirect light.
struct LightCell {
    // Which place this is; 0: free.
    key: atomic<u32>,
    // Total arriving light (direct + indirect) of this frame in steps of 1 / LIGHT_STEPS, and how many samples.
    red: atomic<u32>,
    green: atomic<u32>,
    blue: atomic<u32>,
    samples: atomic<u32>,
    // Indirect arriving light alone (sky and bounces from other surfaces), in steps of 1 / LIGHT_STEPS.
    indirect_red: atomic<u32>,
    indirect_green: atomic<u32>,
    indirect_blue: atomic<u32>,
    // Frames without a sample.
    idle: u32,
    // The settled averages as half floats: total (r, g) and (b, sample count), then indirect (r, g) and (b, 0).
    settled_rg: u32,
    settled_bc: u32,
    indirect_rg: u32,
    indirect_b: u32,
};
@group(0) @binding(5) var<storage, read_write> light_cells: array<LightCell>;

const LIGHT_STEPS = 4096.0;
const LIGHT_MOST = 32.0;
