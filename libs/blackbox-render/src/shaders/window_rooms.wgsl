// The lamps behind the windows at night, shared by the glass itself and by rays that hit it. Added to
// `shadow_receiver.wgsl` by `shadow_receiver_source`.
struct RoomLight { colour: vec3<f32>, level: f32, seed: f32 };

fn room_hash(cell: vec3<f32>) -> f32 {
    let p = fract(cell * vec3(0.1031, 0.1030, 0.0973));
    let h = p + dot(p, p.yzx + vec3(33.33));
    return fract((h.x + h.y) * h.z);
}

// `origin` is where the texture of the pane has its origin, in the world. Panes that share it and the repeat of the
// texture share a room. Many rooms are dark, most lamps are dim, and a few are bright. The lamps are bulbs, now and then
// a cool tube, and rarely the blue of a television.
fn room_light(origin: vec3<f32>, uv: vec2<f32>) -> RoomLight {
    let cell = floor(origin * 0.5 + 0.5);
    let tile = floor(uv);
    let seed = room_hash(cell + vec3(tile * vec2(17.0, 31.0), 0.0));
    if seed <= 0.45 { return RoomLight(vec3(1.0), 0.0, seed); }
    let other = room_hash(cell.yzx + vec3(tile.yx * vec2(13.0, 7.0), 0.0) + 5.0);
    let level = mix(0.40, 2.8, other * other * other);
    if seed > 0.95 { return RoomLight(vec3(0.50, 0.68, 1.0), level * 0.6, seed); }
    if seed > 0.84 { return RoomLight(vec3(0.88, 0.96, 0.90), level, seed); }
    return RoomLight(mix(vec3(1.0, 0.60, 0.29), vec3(1.0, 0.80, 0.54), (seed - 0.45) / 0.39), level, seed);
}

// What the room gives off through a pane whose texture reads `tex`.
fn room_glow(room: RoomLight, tex: vec4<f32>, night: f32) -> vec3<f32> {
    let fade = smoothstep(0.08 + 0.32*room.seed, 0.66 + 0.28*room.seed, night);
    let luminance = dot(tex.rgb, vec3(0.299, 0.587, 0.114));
    return fade * room.level * (0.30*sqrt(luminance) + 1.5*luminance) * tex.a * room.colour;
}
