//! Parses and validates the WGSL sources with naga, so a broken shader fails `cargo test` without a GPU.

use naga::valid::{Capabilities, ValidationFlags, Validator};

const SHADERS: [(&str, &str); 15] = [
    ("flames", concat!(include_str!("shaders/flame_noise.wgsl"), include_str!("shaders/flames.wgsl"))),
    ("fireball", include_str!("shaders/fireball.wgsl")),
    ("fire blend", include_str!("shaders/fire_blend.wgsl")),
    ("rainfall", include_str!("shaders/rainfall.wgsl")),
    ("haze", include_str!("shaders/haze.wgsl")),
    ("marker rings", include_str!("shaders/marker_rings.wgsl")),
    ("light fog", include_str!("shaders/light_fog.wgsl")),
    ("light fog grid", crate::light_fog::GRID_SHADER),
    ("sun shafts", include_str!("shaders/sun_shafts.wgsl")),
    ("ui", include_str!("shaders/ui.wgsl")),
    ("ui_mask", include_str!("shaders/ui_mask.wgsl")),
    ("ui_picture", include_str!("shaders/ui_picture.wgsl")),
    ("effects", crate::EFFECTS_WGSL),
    ("soft_particles", crate::SOFT_PARTICLES_WGSL),
    ("fsr1", include_str!("shaders/fsr1.wgsl")),
];

fn entry_points(name: &str) -> Vec<String> {
    let source = SHADERS.iter().find(|(n, _)| *n == name).expect("known shader").1;
    let module =
        naga::front::wgsl::parse_str(source).unwrap_or_else(|e| panic!("{name}: {}", e.emit_to_string(source)));
    Validator::new(ValidationFlags::all(), Capabilities::default())
        .validate(&module)
        .unwrap_or_else(|e| panic!("{name}: {e:?}"));
    module.entry_points.iter().map(|e| e.name.clone()).collect()
}

fn assert_entries(name: &str, expected: &[&str]) {
    let entries = entry_points(name);
    for entry in expected {
        assert!(entries.iter().any(|e| e == entry), "{name}: {entry} in {entries:?}");
    }
}

#[test]
fn every_shader_parses_and_validates() {
    for (name, _) in SHADERS {
        assert!(!entry_points(name).is_empty(), "{name} has entry points");
    }
}

#[test]
fn the_passes_find_their_entry_points() {
    assert_entries("ui", &["vs_main", "fs_main"]);
    assert_entries("ui_picture", &["compose"]);
    assert_entries(
        "effects",
        &["vs_main", "fs_surface", "fs_particle", "fs_streak", "fs_glow", "fs_textured", "fs_textured_alpha"],
    );
    assert_entries("soft_particles", &["vs_main", "fs_main", "fs_soft_textured", "fs_soft_textured_alpha"]);
    assert_entries("soft_particles", &["fs_main_srgb", "fs_soft_textured_srgb", "fs_soft_textured_alpha_srgb"]);
    // Gas is gathered in linear light; the blend over the picture is what knows an sRGB target.
    assert_entries("fireball", &["vs_main", "fs_main"]);
    assert_entries("fire blend", &["vs_main", "fs_main", "fs_main_srgb"]);
    assert_entries("haze", &["vs_main", "fs_main", "fs_main_srgb"]);
    assert_entries("marker rings", &["vs_main", "fs_main", "fs_main_srgb"]);
    assert_entries("light fog", &["vs_main", "fs_fog", "fs_composite", "fs_composite_srgb"]);
    assert_entries(
        "sun shafts",
        &["vs_main", "fs_march", "fs_smooth", "fs_light", "fs_composite", "fs_composite_srgb"],
    );
    assert_entries("fsr1", &["vs_main", "fs_easu", "fs_rcas"]);
}

#[test]
fn fsr1_keeps_the_licence_notice() {
    let source = SHADERS.iter().find(|(n, _)| *n == "fsr1").unwrap().1;
    for needle in [
        "Copyright (c) 2021 Advanced Micro Devices, Inc.",
        "Copyright (c) 2014 Michal Drobot",
        "Permission is hereby granted, free of charge",
        "THE SOFTWARE IS PROVIDED \"AS IS\"",
    ] {
        assert!(source.contains(needle), "the notice stays in the file: {needle}");
    }
}
