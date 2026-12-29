// Take the samples of a frame into the averages of the light cache.

// How many samples an average remembers. More is calmer, fewer follows a change of the light sooner.
const MEMORY = 96.0;
const FORGET_AFTER = 180u;

@compute @workgroup_size(64)
fn settle(@builtin(global_invocation_id) id: vec3<u32>) {
    if id.x >= arrayLength(&light_cells) || atomicLoad(&light_cells[id.x].key) == 0u { return; }
    let count = f32(atomicExchange(&light_cells[id.x].samples, 0u));
    let red = atomicExchange(&light_cells[id.x].red, 0u);
    let green = atomicExchange(&light_cells[id.x].green, 0u);
    let blue = atomicExchange(&light_cells[id.x].blue, 0u);
    let ired = atomicExchange(&light_cells[id.x].indirect_red, 0u);
    let igreen = atomicExchange(&light_cells[id.x].indirect_green, 0u);
    let iblue = atomicExchange(&light_cells[id.x].indirect_blue, 0u);
    if count == 0.0 {
        light_cells[id.x].idle += 1u;
        if light_cells[id.x].idle > FORGET_AFTER {
            light_cells[id.x].settled_rg = 0u;
            light_cells[id.x].settled_bc = 0u;
            light_cells[id.x].indirect_rg = 0u;
            light_cells[id.x].indirect_b = 0u;
            light_cells[id.x].idle = 0u;
            atomicStore(&light_cells[id.x].key, 0u);
        }
        return;
    }
    let scale = 1.0 / (LIGHT_STEPS * count);
    let now = vec3<f32>(vec3<u32>(red, green, blue)) * scale;
    let now_indirect = vec3<f32>(vec3<u32>(ired, igreen, iblue)) * scale;
    let last = unpack2x16float(light_cells[id.x].settled_bc);
    let before = min(last.y, MEMORY);
    let blend = count / (before + count);
    let light = mix(vec3<f32>(unpack2x16float(light_cells[id.x].settled_rg), last.x), now, blend);
    let prev_indirect = vec3<f32>(
        unpack2x16float(light_cells[id.x].indirect_rg),
        unpack2x16float(light_cells[id.x].indirect_b).x,
    );
    let indirect = mix(prev_indirect, now_indirect, blend);
    light_cells[id.x].settled_rg = pack2x16float(light.rg);
    light_cells[id.x].settled_bc = pack2x16float(vec2<f32>(light.b, min(before + count, MEMORY)));
    light_cells[id.x].indirect_rg = pack2x16float(indirect.rg);
    light_cells[id.x].indirect_b = pack2x16float(vec2<f32>(indirect.b, 0.0));
    light_cells[id.x].idle = 0u;
}
