use super::*;

fn decal(centre: [f32; 3], size: [f32; 2]) -> SurfaceDecal {
    SurfaceDecal {
        picture: 1,
        relief: None,
        stain: true,
        centre,
        normal: [0.0, 1.0, 0.0],
        right: [-1.0, 0.0, 0.0],
        up: [0.0, 0.0, 1.0],
        size,
        opacity: 0.5,
        tint: [1.0, 0.0, 1.0],
    }
}

fn listed(texels: &[Texel], x: i32, y: i32) -> usize {
    texels[bucket(x, y).0][1] as usize
}

#[test]
fn a_decal_is_listed_in_every_cell_it_touches() {
    let texels = pack(&[decal([7.0, 4.0, 2.0], [4.0, 1.0]), decal([4.0, 4.0, 0.0], [1.0, 1.0])], 2);
    assert_eq!((listed(&texels, 0, 0), listed(&texels, 1, 0), listed(&texels, 3, 3)), (2, 1, 0));
    let at = texels[bucket(1, 0).0][0] as usize;
    assert_eq!(texels[at], [7.0, 4.0, 2.0, 129.0]);
    assert_eq!(texels[at + 1], [-0.25, 0.0, 0.0, 0.5]);
    assert_eq!(texels[at + 3][3], (255 + (255 << 16)) as f32);
    assert_eq!(texels.len() % ROW, 0);
}

#[test]
fn decals_without_a_picture_or_a_size_are_left_out() {
    let lost = pack(&[decal([4.0; 3], [1.0, 1.0])], 1);
    assert_eq!(listed(&lost, 0, 0), 0);
    let flat = pack(&[decal([4.0; 3], [f32::NAN, 1.0]), decal([4.0; 3], [0.0, 1.0])], 2);
    assert_eq!(listed(&flat, 0, 0), 0);
}

#[test]
fn a_relief_layer_is_one_based_and_must_be_present() {
    let mut mark = decal([4.0; 3], [1.0; 2]);
    mark.relief = Some(255);
    let at = |pictures| {
        let data = pack(&[mark], pictures);
        data[data[bucket(0, 0).0][0] as usize + 2][3]
    };
    assert_eq!(at(256), 256.0);
    assert_eq!(at(255), 0.0);
}

#[test]
fn a_crowded_cell_is_cut_off() {
    let texels = pack(&vec![decal([4.0; 3], [1.0, 1.0]); 40], 2);
    assert_eq!(listed(&texels, 0, 0), MAX_IN_CELL);
}

#[test]
fn chains_of_the_two_formats_have_the_expected_size() {
    assert_eq!(chain_bytes(512, 1, 4), 1_398_100);
    assert_eq!(chain_bytes(1024, 4, 16), 1_398_128);
}

#[test]
fn distant_cells_sharing_a_slot_keep_distinct_presence_bits() {
    // Find a collision including a negative coordinate, as the world spans both sides of zero.
    let (slot, bit) = bucket(-1, 0);
    let x = (1..200_000)
        .find(|&x| {
            let (other, flag) = bucket(x, 0);
            slot == other && bit != flag
        })
        .unwrap();
    let near = decal([-4.0, 4.0, 0.0], [1.0, 1.0]);
    let far = decal([x as f32 * CELL + 4.0, 4.0, 0.0], [1.0, 1.0]);
    let just_near = pack(&[near], 2);
    assert_eq!(just_near[slot][2] as u16, bit);
    let both = pack(&[near, far], 2);
    assert_eq!(both[slot][2] as u16, bit | bucket(x, 0).1);
    assert_eq!(both[slot][1], 2.0);
}

#[test]
fn the_last_picture_and_the_stain_flag_fit_the_packed_kind() {
    let mut d = decal([0.0; 3], [1.0; 2]);
    d.picture = (MAX_PICTURES - 1) as u8;
    assert_eq!(texels_of(&d)[0][3], 255.0);
    d.stain = false;
    assert_eq!(texels_of(&d)[0][3], 127.0);
}
