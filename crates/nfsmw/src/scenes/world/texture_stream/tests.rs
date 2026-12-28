use blackbox_scene::Aabb;
use blackbox_solid::{GroupSource, Solid, SolidSource, Vertex, read_solids, write_geometry_pack};

use super::*;

#[test]
fn only_big_scenery_textures_are_read_coarse() {
    assert!(may_coarsen("ARC_BRICK_A", 1));
    assert!(!may_coarsen("SKYDOME", 1));
    assert!(!may_coarsen("ARC_BRICK_A", super::super::local_lights::lantern::TEXTURE), "the lamps mask it");
}

fn vertex(position: [f32; 3], uv: [f32; 2]) -> Vertex {
    Vertex { position, normal: [0.0, 0.0, 1.0], color_bgra: [255; 4], uv }
}

/// A wall of 8 by 4 metres that shows its texture twice across and once down.
fn wall() -> Solid {
    let vertices = vec![
        vertex([0.0, 0.0, 0.0], [0.0, 1.0]),
        vertex([8.0, 0.0, 0.0], [2.0, 1.0]),
        vertex([8.0, 0.0, 4.0], [2.0, 0.0]),
        vertex([0.0, 0.0, 4.0], [0.0, 0.0]),
    ];
    let mut source = SolidSource::new("WALL", vec![GroupSource::new(vertices, vec![0, 1, 2, 0, 2, 3])]);
    source.texture_hashes = vec![77];
    read_solids(&write_geometry_pack(&[source]).unwrap()).unwrap().remove(0)
}

#[test]
fn a_texture_spans_the_metres_one_repeat_covers() {
    let found = spans(&wall());
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].texture, 77);
    assert!((found[0].metres[0] - 4.0).abs() < 1e-3 && (found[0].metres[1] - 4.0).abs() < 1e-3, "{found:?}");
}

#[test]
fn a_model_without_a_picture_on_it_has_no_span() {
    let mut solid = wall();
    solid.vertices.iter_mut().for_each(|vertex| vertex.uv = [0.5; 2]);
    assert!(spans(&solid).is_empty());
}

/// A texture of 2048 by 2048 that came without its two finest levels, and the wall that wears it at x = 1000.
fn streamed() -> (TextureStream, Vec<Use>) {
    let data = vec![9; 2048 * 2048 / 2 + 1024 * 1024 / 2 + 512 * 512 / 2];
    let format = blackbox_tpk::PixelFormat::Dxt1;
    let whole = blackbox_tpk::TextureSource::new("ARC_WALL", 2048, 2048, format, 3, data).into_texture();
    let picture = nfsmw_data::world::Picture::coarse(whole, None, &[]).renamed(|texture| texture.name_hash = 77);
    let finer = picture.finer.expect("it is big");
    assert_eq!((picture.texture.width, finer.levels), (512, 2));
    let mut stream = TextureStream::default();
    stream.set_view(2160, 25.0_f32.to_radians().tan());
    stream.add(TextureHandle::from_raw(5), finer);
    let bounds = Aabb::new([1000.0, 0.0, 0.0], [1008.0, 0.0, 4.0]);
    let spans = spans(&wall());
    let found = uses(&stream, [(bounds, 1.0, [1_u32].into_iter())].into_iter(), |_| Some(&spans));
    (stream, found)
}

#[test]
fn a_texture_that_shows_where_the_view_goes_next_is_read_but_not_waited_for() {
    let (mut stream, uses) = streamed();
    stream.follow_route([([1004.0, 0.0], None)].into_iter());
    stream.look(&[[-9000.0, 0.0]], uses.iter());
    assert_eq!(stream.wanted, [0]);
    assert!(stream.sharp(), "it does not show yet");
    stream.follow_route(std::iter::empty());
    stream.look(&[[-9000.0, 0.0]], uses.iter());
    assert!(stream.wanted.is_empty());
}

#[test]
fn a_long_lens_on_the_route_reads_what_it_shows_from_far_off() {
    let (mut stream, uses) = streamed();
    // Out of reach of the view's own lens (47 m), within that of a lens five times as long.
    stream.follow_route([([850.0, 0.0], None)].into_iter());
    stream.look(&[[-9000.0, 0.0]], uses.iter());
    assert!(stream.wanted.is_empty());
    stream.follow_route([([850.0, 0.0], Some(5.0_f32.to_radians().tan()))].into_iter());
    stream.look(&[[-9000.0, 0.0]], uses.iter());
    assert_eq!(stream.wanted, [0]);
}

#[test]
fn a_texture_is_wanted_near_what_wears_it_and_given_back_far_away() {
    let (mut stream, uses) = streamed();
    assert_eq!(uses.len(), 1);
    // A coarse texel is 4 m / 512 = 8 mm: with the margins it can be told from finer ones up to about 47 m.
    let reach = uses[0].texel * UPSCALER_BIAS * stream.view;
    assert!((40.0..55.0).contains(&reach), "{reach}");
    stream.look(&[[1000.0 - reach - AHEAD - 5.0, 0.0]], uses.iter());
    assert!(stream.wanted.is_empty() && stream.sharp());
    stream.look(&[[1000.0 - reach - AHEAD + 5.0, 0.0]], uses.iter());
    assert_eq!(stream.wanted, [0], "read ahead of time");
    assert!(stream.sharp(), "nothing shows yet");
    stream.look(&[[1000.0 - reach + 5.0, 0.0]], uses.iter());
    assert!(!stream.sharp(), "its finest levels could be seen");
    stream.items[0].state = State::Full;
    assert!(stream.sharp());
    stream.look(&[[1000.0 - reach - AHEAD - 5.0, 0.0]], uses.iter());
    assert!(stream.dropped.is_empty(), "kept for a car that turns around");
    stream.look(&[[1000.0 - reach - AHEAD - BEHIND - 5.0, 0.0]], uses.iter());
    assert_eq!(stream.dropped, [0]);
    stream.pin(77);
    stream.look(&[[-9000.0, 0.0]], uses.iter());
    assert!(stream.dropped.is_empty(), "a pinned one stays whole");
}

#[test]
fn a_look_is_taken_again_after_some_metres_or_when_the_world_changed() {
    let (mut stream, _) = streamed();
    let view = stream.view;
    stream.looked = Some(Look { centres: vec![[0.0, 0.0]], route: Vec::new(), view, revision: 3 });
    assert!(!stream.must_look(&[[STEP * 0.5, 0.0]], 3));
    assert!(stream.must_look(&[[STEP * 1.5, 0.0]], 3));
    assert!(stream.must_look(&[[0.0, 0.0]], 4));
    assert!(stream.must_look(&[[0.0, 0.0], [0.0, 0.0]], 3));
    stream.set_view(2160, 0.2);
    assert!(stream.must_look(&[[0.0, 0.0]], 3), "the view zoomed in");
}
