use super::*;

#[test]
#[ignore = "requires an installed game"]
fn installed_custom_parts_have_materials_and_replace_stock_wheels() {
    let dir = GameDir::open(std::env::var_os("NFSMW_GAME_DIR").unwrap()).unwrap();
    let inventory = Inventory::load(&dir).unwrap();
    let options = super::super::LoadOptions { lod: 'A', all_parts: false, preset: None };
    // Inspect all installed rim styles in one geometry/texture pass.
    let wheels: HashMap<_, _> =
        super::super::read_solids(&dir, "WHEELS").unwrap().into_iter().map(|s| (s.name_hash, s)).collect();
    let catalog = inventory.catalog(&dir, "COBALTSS").unwrap();
    let wanted = catalog.choices[Category::Wheels as usize]
        .iter()
        .flat_map(|p| {
            let part = inventory.tables.parts.by_name_hash(p.hash).unwrap();
            let hash = inventory.tables.parts.model_hash(part, 0).unwrap();
            let solid = &wheels[&hash];
            solid.groups.iter().filter_map(move |g| g.diffuse_texture(solid))
        })
        .collect();
    let atlases = super::super::textures::load_with_shared(
        &dir,
        "COBALTSS",
        &wanted,
        &std::collections::HashSet::from(["WHEELS".into()]),
    )
    .unwrap();
    for hash in wanted {
        assert!(atlases.contains_key(&hash), "missing rim atlas {hash}");
    }
    for folder in ["COBALTSS", "BMWM3GTR", "COPMIDSIZE"] {
        let catalog = inventory.catalog(&dir, folder).unwrap();
        let car = inventory.tables.car_type_for_folder(folder).unwrap();
        let stock = stock_parts(&inventory.tables, car);
        let stock_wheel = stock[slot::FRONT_WHEEL].and_then(|p| inventory.tables.parts.model_hash(&p, 0)).unwrap();
        for carbon in [false, true] {
            let mut selection = Selection::default();
            for category in [Category::Spoiler, Category::Roof, Category::Wheels] {
                let choice = catalog.choices[category as usize]
                    .iter()
                    .find(|p| category == Category::Wheels || p.carbon == carbon);
                selection.parts[category as usize] = choice.map(|p| p.hash);
            }
            let mut model = super::super::load_customized(&dir, folder, &options, &selection).unwrap();
            assert!(!model.solids.contains_key(&stock_wheel), "stock wheel must not remain in {folder}");
            let wheels: Vec<_> = model.placements.iter().filter(|p| p.corner.is_some() && !p.is_brake()).collect();
            assert_eq!(wheels.len(), 4);
            assert!(wheels.iter().all(|p| p.solid != stock_wheel));
            for p in model
                .placements
                .iter()
                .filter(|p| [slot::SPOILER, slot::ROOF, slot::FRONT_WHEEL, slot::REAR_WHEEL].contains(&p.slot))
            {
                let solid = &model.solids[&p.solid];
                for group in &solid.groups {
                    if let Some(hash) = group.diffuse_texture(solid) {
                        assert!(
                            model.textures.contains_key(&model.swaps.resolve(hash)),
                            "{} missing diffuse {hash}",
                            solid.name
                        );
                    }
                }
                if carbon && [slot::SPOILER, slot::ROOF].contains(&p.slot) {
                    // Carbon roof scoops can retain a painted base/mount group.
                    let carbon_material = solid
                        .light_material_hashes
                        .iter()
                        .any(|h| model.light_materials.get(h).is_some_and(|m| m.name.contains("CARBON")));
                    let carbon_texture = solid.texture_hashes.iter().any(|h| {
                        model.textures.get(h).is_some_and(|t| t.name.starts_with("CF") || t.name.contains("CARBON"))
                    });
                    assert!(carbon_material || carbon_texture, "{} lost its carbon finish", solid.name);
                }
            }
            if model.paintable {
                model.set_body_color([210, 30, 60]).unwrap();
                for placeholder in ["SPOILER_SKIN1", "ROOF_SKIN"] {
                    assert!(
                        model.textures[&bstring_hash(placeholder)]
                            .data
                            .as_chunks::<4>()
                            .0
                            .iter()
                            .all(|p| *p == [60, 30, 210, 255])
                    );
                }
            }
        }
    }
    println!(
        "all installed rim atlases bound; three cars replace stock wheels; painted and carbon accessories validated"
    );
}

#[test]
fn rim_names_include_manufacturer_style_and_diameter() {
    assert_eq!(rim_label("BBS_STYLE01_18_25_A"), "BBS · Style 1 · 18 in");
    assert_eq!(rim_label("ENKEI_STYLE07_20_25_A"), "ENKEI · Style 7 · 20 in");
    assert_eq!(rim_label("CUSTOM_WHEEL_A"), "CUSTOM WHEEL");
}

#[test]
fn factory_spoilers_and_wheels_do_not_unlock_aerodynamics() {
    let catalog =
        Catalog { stock: [Some(10), Some(20), None, None, Some(30), None, None, None, None], ..Default::default() };
    let mut selection = Selection::default();
    assert!(!catalog.aero_changed(&selection));
    selection.parts[Category::Spoiler as usize] = Some(20);
    assert!(!catalog.aero_changed(&selection), "compare identity rather than presence");
    selection.parts[Category::Wheels as usize] = Some(40);
    assert!(!catalog.aero_changed(&selection));
    selection.parts[Category::Body as usize] = Some(11);
    assert!(catalog.aero_changed(&selection));
    selection.parts[Category::Body as usize] = None;
    selection.parts[Category::Spoiler as usize] = Some(21);
    assert!(catalog.aero_changed(&selection));
}

#[test]
fn forged_slots_and_incomplete_wheel_assemblies_are_rejected() {
    let mut catalog = Catalog::default();
    catalog.choices[Category::Body as usize].push(Choice {
        hash: 42,
        label: "Kit".into(),
        language_hash: None,
        carbon: false,
    });
    let mut selection = Selection::default();
    selection.parts[Category::Spoiler as usize] = Some(42);
    assert!(catalog.validate(&selection).is_err());
    selection.parts[Category::Spoiler as usize] = None;
    selection.parts[Category::Body as usize] = Some(42);
    assert!(catalog.validate(&selection).is_ok());
    assert!(validate_placements(&selection, &[]).is_err());
    selection = Selection::default();
    selection.parts[Category::Wheels as usize] = Some(123);
    let placements: Vec<_> = (0..4)
        .map(|i| Placement {
            solid: 123,
            transform: glam::Mat4::IDENTITY,
            left_brake: false,
            slot: match i < 2 {
                true => slot::FRONT_WHEEL,
                false => slot::REAR_WHEEL,
            },
            corner: Some(i),
        })
        .collect();
    assert!(validate_placements(&selection, &placements[..3]).is_err());
    assert!(validate_placements(&selection, &placements).is_ok());
}

#[test]
#[ignore = "requires an installed game"]
fn installed_customization_catalogs_and_model_assemblies() {
    let dir = GameDir::open(std::env::var_os("NFSMW_GAME_DIR").unwrap()).unwrap();
    let inventory = Inventory::load(&dir).unwrap();
    let options = super::super::LoadOptions { lod: 'A', all_parts: false, preset: None };
    let mut cars = 0;
    let mut counts = [0; 5];
    for folder in super::super::list(&dir) {
        let Some(car) = inventory.tables.car_type_for_folder(&folder) else { continue };
        if ![0, 1].contains(&car.usage_type) {
            continue;
        }
        let catalog = inventory.catalog(&dir, &folder).unwrap();
        cars += 1;
        for category in Category::MODELS {
            let choices = &catalog.choices[category as usize];
            counts[category as usize] += choices.len();
            // Every advertised identity must resolve for this car; assembly probes use both ends
            // of each category, covering car-specific and shared/carbon variants without reloading
            // every identical shared pack hundreds of times.
            for choice in choices {
                let mut selection = Selection::default();
                selection.parts[category as usize] = Some(choice.hash);
                let slots = resolve(&inventory.tables, car, &selection).unwrap();
                assert_eq!(slots[category.slot()].unwrap().name_hash, choice.hash);
                if category == Category::Body {
                    let kit = super::super::stock::kit_number(&inventory.tables, &slots[slot::BODY].unwrap());
                    for s in slot::DAMAGE0 {
                        if let Some(part) = slots[s] {
                            let hash = inventory.tables.parts.model_hash(&part, 0).unwrap();
                            let name = format!("{}_KIT{kit:02}_{}_A", car.type_name, LAYOUT.slots[s].name);
                            assert_eq!(hash, bstring_hash(&name));
                        }
                    }
                }
            }
            for choice in choices.first().into_iter().chain(choices.last()).take(match choices.len() {
                1 => 1,
                _ => 2,
            }) {
                let mut selection = Selection::default();
                selection.parts[category as usize] = Some(choice.hash);
                let model = super::super::load_customized(&dir, &folder, &options, &selection).unwrap();
                assert!(model.placements.iter().any(|p| p.slot == category.slot()));
                if category == Category::Wheels {
                    assert_eq!(model.placements.iter().filter(|p| p.corner.is_some() && !p.is_brake()).count(), 4);
                }
            }
        }
    }
    assert!(cars >= 40);
    assert!(counts.iter().all(|count| *count > 20), "must exercise all five categories: {counts:?}");
    println!("{cars} car catalogs, installed choices (body/spoiler/hood/roof/rims): {counts:?}");
}

#[test]
#[ignore = "requires an installed game"]
fn installed_appearance_choices_resolve_paint_and_tint_materials() {
    let dir = GameDir::open(std::env::var_os("NFSMW_GAME_DIR").unwrap()).unwrap();
    let inventory = Inventory::load(&dir).unwrap();
    let options = super::super::LoadOptions { lod: 'A', all_parts: false, preset: None };
    for folder in ["COBALTSS", "BMWM3GTR"] {
        let catalog = inventory.catalog(&dir, folder).unwrap();
        for category in [Category::Paint, Category::WindowTint] {
            let choices = &catalog.choices[category as usize];
            assert!(!choices.is_empty(), "{folder}: no {} choices", category.label());
            for choice in choices.first().into_iter().chain(choices.last()) {
                let mut selection = Selection::default();
                selection.parts[category as usize] = Some(choice.hash);
                catalog.validate(&selection).unwrap();
                let mut model = super::super::load_customized(&dir, folder, &options, &selection).unwrap();
                let part = inventory.tables.parts.by_name_hash(choice.hash).unwrap();
                let material = inventory.tables.parts.attribute(part, "LIGHT_MATERIAL_NAME").unwrap();
                assert!(model.light_materials.contains_key(&material));
                if category == Category::WindowTint {
                    assert_eq!(model.window_tint_material, Some(material));
                    continue;
                }
                let expected = super::super::Paint::of(&inventory.tables, part);
                assert_eq!(model.paint.as_ref(), Some(&expected));
                model.set_body_color([10, 80, 230]).unwrap();
                assert_eq!(model.paint.as_ref().unwrap().light_material, Some(material));
                assert_eq!(model.paint.as_ref().unwrap().rgb, [10, 80, 230]);
            }
            println!("{folder}: {} {} choices", choices.len(), category.label());
        }
        let mut invalid = Selection::default();
        invalid.parts[Category::Paint as usize] =
            catalog.choices[Category::WindowTint as usize].first().map(|p| p.hash);
        assert!(catalog.validate(&invalid).is_err());
        let stock = super::super::load_customized(&dir, folder, &options, &Selection::default()).unwrap();
        let car = inventory.tables.car_type_for_folder(folder).unwrap();
        let slots = stock_parts(&inventory.tables, car);
        assert_eq!(stock.paint, slots[slot::BASE_PAINT].map(|p| super::super::Paint::of(&inventory.tables, &p)));
    }
}

#[test]
#[ignore = "requires an installed game"]
fn installed_fixed_vinyls_recolor_without_losing_artwork_and_rim_paint_is_isolated() {
    let dir = GameDir::open(std::env::var_os("NFSMW_GAME_DIR").unwrap()).unwrap();
    let inventory = Inventory::load(&dir).unwrap();
    let catalog = inventory.catalog(&dir, "COBALTSS").unwrap();
    let options = super::super::LoadOptions { lod: 'A', all_parts: false, preset: None };
    assert_eq!(catalog.finishes.len(), 5);
    assert_eq!(catalog.gauge_skins, (0..=10).collect::<Vec<_>>());
    let mut selection = Selection::default();
    selection.parts[Category::Wheels as usize] = catalog.paintable_wheels.iter().copied().min();
    let before = super::super::load_customized_driving(&dir, "COBALTSS", &options, &selection).unwrap();
    selection.parts[Category::RimPaint as usize] = Some(catalog.choices[Category::RimPaint as usize][0].hash);
    selection.rim_color = Some([25, 180, 230]);
    catalog.validate(&selection).unwrap();
    let painted = super::super::load_customized_driving(&dir, "COBALTSS", &options, &selection).unwrap();
    let groups = ["MAGSILVER", "MAGCHROME", "MAGGUNMETAL"];
    let eligible: std::collections::HashSet<_> = before
        .placements
        .iter()
        .chain(before.driving_lods.levels.iter().flat_map(|l| &l.placements))
        .filter(|p| [slot::FRONT_WHEEL, slot::REAR_WHEEL].contains(&p.slot))
        .map(|p| p.solid)
        .collect();
    let mut replaced = 0;
    for (hash, solid) in &before.solids {
        let after = &painted.solids[hash];
        for (old, new) in solid.light_material_hashes.iter().zip(&after.light_material_hashes) {
            let change =
                eligible.contains(hash) && ["MAGSILVER", "MAGCHROME", "MAGGUNMETAL"].map(bstring_hash).contains(old);
            if change {
                let material = &painted.light_materials[new];
                let group = groups.iter().find(|name| bstring_hash(name) == *old).unwrap();
                assert!(material.name.starts_with("__GARAGE_RIM_PAINT_") && material.name.ends_with(group));
            } else {
                assert_eq!(new, old);
            }
            replaced += usize::from(change);
        }
    }
    assert!(replaced > 0, "test wheel must contain paintable rim materials");
    let vinyls = &catalog.choices[Category::Vinyl as usize];
    assert!(vinyls.len() > 50);
    for remap in 0..=2 {
        let choice = vinyls.iter().find(|p| catalog.vinyl_remaps[&p.hash] == remap).unwrap();
        selection.parts[Category::Vinyl as usize] = Some(choice.hash);
        selection.vinyl_colors = [Some([240, 30, 10]), Some([30, 230, 60]), None];
        catalog.validate(&selection).unwrap();
        let mut model = super::super::load_customized_driving(&dir, "COBALTSS", &options, &selection).unwrap();
        let layer = model.vinyl.clone().unwrap();
        assert!(layer.data.as_chunks::<4>().0.iter().any(|p| p[3] > 0));
        model.set_body_color([10, 80, 200]).unwrap();
        assert_eq!(model.vinyl.as_ref().unwrap().data, layer.data, "recolor must retain artwork source");
        let worn: Vec<_> = model.textures.values().filter(|t| model.wears_vinyl(t)).map(|t| &t.name[..]).collect();
        assert!(worn.contains(&"GLOBAL_SKIN1") && worn.contains(&"COBALTSS_SKIN1"), "{worn:?}");
        assert!(!worn.contains(&"SPOILER_SKIN1"));
        for coverage in [false, true] {
            let skin = model.vinyl_skin(coverage).unwrap();
            assert_eq!((skin.width, skin.height), (layer.width, layer.height));
            for (art, pixel) in layer.data.as_chunks::<4>().0.iter().zip(skin.rgba.as_chunks::<4>().0) {
                let a = u32::from(art[3]);
                for (i, base) in [200u32, 80, 10].into_iter().enumerate() {
                    assert_eq!(u32::from(pixel[2 - i]), (u32::from(art[i]) * a + base * (255 - a) + 127) / 255);
                }
                assert_eq!(pixel[3], if coverage { art[3] } else { 255 });
            }
        }
        println!("{} fixed vinyls, {} recolor channels checked", vinyls.len(), remap);
    }
    selection.parts[Category::Wheels as usize] = None;
    assert!(catalog.validate(&selection).is_err(), "stock wheels cannot use rim paint");
}

#[test]
#[ignore = "requires an installed game"]
fn ui056_a_preset_keeps_its_own_vinyl_without_a_customization_selection() {
    let dir = GameDir::open(std::env::var_os("NFSMW_GAME_DIR").unwrap()).unwrap();
    let preset = super::super::LoadOptions { lod: 'A', all_parts: false, preset: Some("M3GTRCAREERSTART".into()) };
    let stock = super::super::LoadOptions { preset: None, ..preset.clone() };
    let with_preset = super::super::load(&dir, "BMWM3GTRE46", &preset).unwrap();
    assert!(with_preset.vinyl.is_some(), "the career-start M3 GTR keeps its livery");
    let plain = super::super::load(&dir, "BMWM3GTRE46", &stock).unwrap();
    assert!(plain.vinyl.is_none(), "a stock assembly adds no vinyl");
}

#[test]
#[ignore = "requires an installed game"]
fn installed_carbon_hood_shows_carbon_fibre_where_its_painted_twin_shows_paint() {
    let dir = GameDir::open(std::env::var_os("NFSMW_GAME_DIR").unwrap()).unwrap();
    let inventory = Inventory::load(&dir).unwrap();
    let options = super::super::LoadOptions { lod: 'A', all_parts: false, preset: None };
    let carbon = blackbox_hash::bstring_hash("CARBONFIBRE");
    let carbon_material = blackbox_hash::bstring_hash("CARBONFIBER");
    let catalog = inventory.catalog(&dir, "GTO").unwrap();
    let hoods = &catalog.choices[Category::Hood as usize];
    let pair = |want: bool| hoods.iter().find(|p| p.carbon == want && p.label.starts_with("HOOD 6")).unwrap().hash;
    let hood_textures = |hash: u32| {
        let mut selection = Selection::default();
        selection.parts[Category::Hood as usize] = Some(hash);
        let model = super::super::load_customized(&dir, "GTO", &options, &selection).unwrap();
        let hood = model.placements.iter().filter(|p| p.slot == super::super::slot::HOOD);
        let solids: Vec<_> = hood.map(|p| &model.solids[&p.solid]).collect();
        let textures: Vec<u32> =
            solids.iter().flat_map(|s| s.groups.iter().filter_map(|g| g.diffuse_texture(s))).collect();
        let materials: Vec<u32> = solids.iter().flat_map(|s| s.light_material_hashes.iter().copied()).collect();
        (textures, materials, model.textures.contains_key(&carbon))
    };
    let (painted, painted_materials, _) = hood_textures(pair(false));
    let (carbon_hood, carbon_materials, loaded) = hood_textures(pair(true));
    assert!(!painted.contains(&carbon), "the painted hood keeps the car's paint");
    assert!(painted_materials.contains(&super::super::CARSKIN), "the painted hood is lit as paint");
    assert!(carbon_hood.contains(&carbon), "the carbon hood draws carbon fibre: {carbon_hood:08x?}");
    assert!(loaded, "the carbon fibre texture is loaded");
    assert!(carbon_materials.contains(&carbon_material), "the carbon hood is lit as carbon fibre");
    assert!(!carbon_materials.contains(&super::super::CARSKIN), "no part of the carbon hood is lit as paint");
}

#[test]
#[ignore = "requires an installed game"]
fn installed_catalogs_list_parts_in_the_part_database_search_order() {
    // `docs/specs/garage-part-order.md`: each slot's search types in turn, the database's own order within a type.
    let dir = GameDir::open(std::env::var_os("NFSMW_GAME_DIR").unwrap()).unwrap();
    let inventory = Inventory::load(&dir).unwrap();
    let t = &inventory.tables;
    for folder in ["BMWM3GTR", "GTI", "SUPRA", "IMPREZAWRX", "CLK500"] {
        let catalog = inventory.catalog(&dir, folder).unwrap();
        let car = t.car_type_for_folder(folder).unwrap();
        for category in Category::ALL {
            let slot = category.slot();
            let types: Vec<_> = t.slot_types.search_types(slot, car.type_name_hash).collect();
            let order: Vec<u32> = super::search_order(t, &types)
                .filter(|part| part.part_id == super::super::LAYOUT.slots[slot].part_id)
                .map(|part| part.name_hash)
                .collect();
            let positions: Vec<usize> = catalog.choices[category as usize]
                .iter()
                .map(|choice| order.iter().position(|hash| *hash == choice.hash).expect("listed part is searched"))
                .collect();
            assert!(positions.windows(2).all(|pair| pair[0] < pair[1]), "{folder} {category:?}: {positions:?}");
        }
    }
}

#[test]
#[ignore = "requires an installed game"]
fn installed_paints_of_one_colour_differ_in_their_shades() {
    let dir = GameDir::open(std::env::var_os("NFSMW_GAME_DIR").unwrap()).unwrap();
    let inventory = Inventory::load(&dir).unwrap();
    let catalog = inventory.catalog(&dir, "LANCEREVO8").unwrap();
    let shades = |name: &str| {
        let paint = |hash: &u32| {
            super::super::Paint::of(&inventory.tables, inventory.tables.parts.by_name_hash(*hash).unwrap())
        };
        let hash = *catalog.paint_shades.keys().find(|hash| paint(hash).name == name).expect(name);
        (paint(&hash).rgb, catalog.paint_shades[&hash])
    };
    let (red, two) = shades("PEARL2_PAINT");
    let (same, eight) = shades("PEARL8_PAINT");
    assert_eq!(red, same, "one body colour");
    assert_ne!(two, eight, "but two paints");
    let (chrome, gloss) = (shades("CHROME04_PAINT").1, shades("GLOSS_L1_COLOR20").1);
    assert!(chrome.mirror > gloss.mirror, "chrome {chrome:?} gloss {gloss:?}");
    let matte = shades("MATTE04_PAINT").1;
    assert!(matte.facing == matte.edge && matte.mirror < chrome.mirror, "flat: {matte:?}");
}
