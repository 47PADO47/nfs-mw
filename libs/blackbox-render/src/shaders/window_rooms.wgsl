// The lamps behind the windows at night, shared by the glass itself and by rays that hit it. Added to
// `shadow_receiver.wgsl` by `shadow_receiver_source`.
struct RoomLight { colour: vec3<f32>, level: f32, seed: f32 };

fn room_hash(cell: vec3<f32>) -> f32 {
    let p = fract(cell * vec3(0.1031, 0.1030, 0.0973));
    let h = p + dot(p, p.yzx + vec3(33.33));
    return fract((h.x + h.y) * h.z);
}

// `origin` is where the texture of the pane has its origin, in the world: panes that share it share a room.
fn room_light(origin: vec3<f32>) -> RoomLight {
    let seed = room_hash(floor(origin * 0.5 + 0.5));
    return RoomLight(mix(vec3(1.0, 0.56, 0.27), vec3(1.0, 0.83, 0.59), seed), select(0.0, 1.0, seed > 0.42), seed);
}

// What the room gives off through a pane whose texture reads `tex`.
fn room_glow(room: RoomLight, tex: vec4<f32>, night: f32) -> vec3<f32> {
    let fade = smoothstep(0.08 + 0.32*room.seed, 0.66 + 0.28*room.seed, night);
    let luminance = dot(tex.rgb, vec3(0.299, 0.587, 0.114));
    return fade * room.level * (0.30*sqrt(luminance) + 1.5*luminance) * tex.a * room.colour;
}
