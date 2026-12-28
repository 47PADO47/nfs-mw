use super::*;

const MANIFEST: &str = r#"
format = 1
places = "SURFACES/PLACES.txt"
[[picture]]
name = "TAG"
file = "SURFACES/TAG.dds"
[[picture]]
name = "LEAK"
file = "SURFACES/LEAK.dds"
blend = "stain"
[[map]]
texture = "arc_brick"
file = "SURFACES/M_BRICK.dds"
"#;

fn catalog() -> Catalog {
    let mut catalog = Catalog::default();
    catalog.add(toml::from_str(MANIFEST).unwrap());
    catalog
}

fn near(a: [f32; 3], b: [f32; 3]) -> bool {
    a.iter().zip(b).all(|(a, b)| (a - b).abs() < 1e-5)
}

#[test]
fn a_manifest_names_maps_pictures_and_places() {
    let mut catalog = catalog();
    assert_eq!(catalog.numbers.get("ARC_BRICK"), Some(&1));
    // A later mod replaces a map and keeps its number.
    catalog.add(toml::from_str("format = 1\n[[map]]\ntexture = \"ARC_BRICK\"\nfile = \"B.dds\"").unwrap());
    assert_eq!((catalog.maps.len(), catalog.maps[0].file.as_str()), (1, "B.dds"));
    assert!(toml::from_str::<Manifest>("format = 1\ncolour = 2").is_err());
}

#[test]
fn a_line_places_a_picture_upright_as_seen_from_in_front() {
    let catalog = catalog();
    let decal = catalog.place("LEAK 1 2 3 0 1 0 4 2 0 0.8").unwrap();
    assert!(decal.stain && decal.picture == 1 && decal.tint == [1.0; 3]);
    assert!(near(decal.up, [0.0, 0.0, 1.0]) && near(decal.right, [-1.0, 0.0, 0.0]));
    let turned = catalog.place("TAG 1 2 3 0 1 0 4 2 90 1 1 0.5 0").unwrap();
    // A quarter turn counterclockwise: the top points to the viewer's left.
    assert!(near(turned.up, [1.0, 0.0, 0.0]), "{:?}", turned.up);
    let floor = catalog.place("TAG 0 0 0 0 0 1 1 1 0 1").unwrap();
    assert!(near(floor.up, [0.0, 1.0, 0.0]) && near(floor.right, [1.0, 0.0, 0.0]));
}

#[test]
fn companions_follow_all_colours_and_bad_ones_fall_back() {
    let mut catalog = catalog();
    let extra = r#"
format = 1
[[picture]]
name = "TAG"
file = "colour"
relief = "detail"
[[picture]]
name = "CHIP"
file = "chip"
relief = "missing"
"#;
    catalog.add(toml::from_str(extra).unwrap());
    let (layers, indices) = catalog.picture_layers(|name| match name {
        "missing" => Vec::new(),
        "detail" => vec![7],
        _ => vec![1],
    });
    assert_eq!(indices, [Some(3), None, None]);
    assert_eq!(layers, [vec![1], vec![1], vec![1], vec![7]]);
}

#[test]
fn lines_that_cannot_be_read_are_left_out() {
    let catalog = catalog();
    let text = "# places\nTAG 0 0 0 0 1 0 1 1 0 1\nNONE 0 0 0 0 1 0 1 1 0 1\nTAG 0 0 0 0 0 0 1 1 0 1\nTAG 0 0\n\
                TAG 0 0 0 0 1 0 1 900 0 1\nTAG 0 0 0 0 1 0 1 1 0 1 0.5 # half a tint\n\n";
    assert_eq!(catalog.places_of("P", text).len(), 1);
}
