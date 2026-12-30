use super::*;
use blackbox_solid::Vertex;
use nfsmw_data::world::carbon::GLOWS_AT_NIGHT;

/// A box with a glowing front (+x) and two sides of `side` metres deep.
fn lantern(name: &str, width: f32, height: f32, side: f32) -> Solid {
    let (w, h, d) = (width * 0.5, height, side);
    let faces = [
        ([[0.0, -w, 0.0], [0.0, w, 0.0], [0.0, w, h], [0.0, -w, h]], Vec3::X),
        ([[-d, -w, 0.0], [0.0, -w, 0.0], [0.0, -w, h], [-d, -w, h]], Vec3::NEG_Y),
        ([[0.0, w, 0.0], [-d, w, 0.0], [-d, w, h], [0.0, w, h]], Vec3::Y),
    ];
    let vertices: Vec<Vertex> = faces
        .iter()
        .flat_map(|(corners, normal)| {
            corners.map(|position| Vertex { position, normal: normal.to_array(), color_bgra: [255; 4], uv: [0.5; 2] })
        })
        .collect();
    let indices: Vec<u16> = (0..3u16).flat_map(|f| [0, 1, 2, 0, 2, 3].map(|i| f * 4 + i)).collect();
    let group = ShadingGroup {
        bounds_min: [-d, -w, 0.0],
        bounds_max: [0.0, w, h],
        texture_slots: [0; 5],
        light_material: 0xFF,
        effect_id: 0,
        flags: GLOWS_AT_NIGHT,
        num_vertices: vertices.len() as u32,
        num_triangles: 6,
        first_index: 0,
        num_indices: 18,
        base_vertex: 0,
        vertex_buffer: 0,
        bone_table: None,
    };
    Solid {
        name: name.into(),
        name_hash: 1,
        version: 0x16,
        flags: 0,
        bounds_min: group.bounds_min,
        bounds_max: group.bounds_max,
        transform: [0.0; 16],
        num_polys: 6,
        density: 0.0,
        texture_hashes: vec![7],
        light_material_hashes: vec![],
        markers: vec![],
        vertex_buffers: vec![],
        vertices,
        secondary_uvs: None,
        tangents: None,
        indices,
        groups: vec![group],
        skin: None,
    }
}

fn lights(solid: &Solid) -> Vec<Front> {
    Fronts::read(solid, |_| Some(Swatch::plain([255, 200, 120, 255]))).lights
}

#[test]
fn a_small_lamp_of_a_mod_lights_the_street_from_its_front() {
    let lamp = lights(&lantern("MYMOD_LAMP", 0.25, 0.4, 0.1));
    assert_eq!(lamp.len(), 1, "the narrow sides only glow");
    assert!(lamp[0].direction.x > 0.5 && lamp[0].direction.z < 0.0);
    assert!(lamp[0].colour.max_element() > 0.6 && lamp[0].colour.x > lamp[0].colour.z);
}

#[test]
fn a_large_sign_lights_both_ways_and_palmonts_details_stay_dark() {
    assert_eq!(lights(&lantern("MYMOD_SIGN", 0.1, 2.5, 0.9)).len(), 2, "a blade sign shines along the street");
    assert!(lights(&lantern("XOS_LAMP_1B_00", 0.25, 0.4, 0.1)).is_empty());
}
