use super::*;

fn decal(centre: [f32; 3], size: [f32; 2]) -> SurfaceDecal {
    SurfaceDecal {
        picture: 1,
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
    texels[slot(x, y)][1] as usize
}

#[test]
fn a_decal_is_listed_in_every_cell_it_touches() {
    let texels = pack(&[decal([7.0, 4.0, 2.0], [4.0, 1.0]), decal([4.0, 4.0, 0.0], [1.0, 1.0])], 2);
    assert_eq!((listed(&texels, 0, 0), listed(&texels, 1, 0), listed(&texels, 3, 3)), (2, 1, 0));
    let at = texels[slot(1, 0)][0] as usize;
    assert_eq!(texels[at], [7.0, 4.0, 2.0, 65.0]);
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
fn a_crowded_cell_is_cut_off() {
    let texels = pack(&vec![decal([4.0; 3], [1.0, 1.0]); 40], 2);
    assert_eq!(listed(&texels, 0, 0), MAX_IN_CELL);
}

#[test]
fn chains_of_the_two_formats_have_the_expected_size() {
    assert_eq!(chain_bytes(512, 1, 4), 1_398_100);
    assert_eq!(chain_bytes(1024, 4, 16), 1_398_128);
}
