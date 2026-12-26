use super::*;
use crate::frontend::look::{CarLook, CarRecordRef};
use nfsmw_career::stable::CustomizationRecord;
use nfsmw_data::car::customization::Category;

#[test]
#[ignore = "requires installed career customization and car geometry; set NFSMW_GAME_DIR"]
fn career_batch13_backdrop_restores_the_captured_owned_slots_parts() {
    let dir = GameDir::open(std::env::var_os("NFSMW_GAME_DIR").unwrap()).unwrap();
    let model = catalog(&dir, "COBALTSS").unwrap();
    let parts = model.cars[0].parts.as_ref().unwrap();
    let body = parts.choices[Category::Body as usize]
        .iter()
        .find(|choice| Some(choice.hash) != parts.stock[Category::Body as usize])
        .expect("installed body kit")
        .hash;
    let tables = CarTables::load(&dir).unwrap();
    let index = tables.parts.parts().iter().position(|part| part.name_hash == body).unwrap();
    let mut modified = CustomizationRecord::default();
    assert!(modified.set_part(Category::Body.slot(), Some(index.try_into().unwrap())));
    let look = |record| {
        Look::SafeHouse(CarLook {
            car: "COBALTSS".into(),
            preset: None,
            my_car: None,
            record: Some(CarRecordRef {
                handle: 27,
                alias: Some("UI13PREVIEW".into()),
                customization: Some(record),
                ..Default::default()
            }),
        })
    };
    let selected = look(modified.clone());
    // Another slot's record is not consulted by the worker, even when it changes after the request.
    let stock = look(CustomizationRecord::default());
    let restored =
        crate::scenes::world::career_preview_selection(&dir, &model, "COBALTSS", "UI13PREVIEW", 27, &modified, None)
            .unwrap();
    assert_eq!(restored.parts.parts[Category::Body as usize], Some(body));
    let (car, _) = load(&dir, &selected).expect("owned record").unwrap();
    let (original, _) = load(&dir, &stock).expect("owned stock record").unwrap();
    assert_eq!(car.name, "COBALTSS");
    let solids = |car: &CarModel| {
        let mut keys: Vec<_> = car.placements.iter().map(|placement| placement.solid).collect();
        keys.sort_unstable();
        keys
    };
    assert_ne!(solids(&car), solids(&original), "the preview must assemble the saved kit, not its base car");
}

#[test]
#[ignore = "requires installed career customization; set NFSMW_GAME_DIR"]
fn career_batch13_saved_rgb_extension_is_scoped_to_the_owned_slot_and_record() {
    let dir = GameDir::open(std::env::var_os("NFSMW_GAME_DIR").unwrap()).unwrap();
    let model = catalog(&dir, "COBALTSS").unwrap();
    let record = CustomizationRecord::default();
    let selection =
        crate::garage::Selection { car: "COBALTSS".into(), color: Some([17, 83, 211]), ..Default::default() };
    let root = std::env::temp_dir().join(format!(
        "career-preview-{}-{}",
        std::process::id(),
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()
    ));
    let profiles = crate::career::ProfileDir::new(&root);
    let path = profiles.mod_data_dir("UI13").unwrap().join("garage.toml");
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    let write = |record: &CustomizationRecord, selection: &crate::garage::Selection| {
        let fingerprint: String =
            save_store::digest::md5(record.as_bytes()).iter().map(|byte| format!("{byte:02x}")).collect();
        let mut payload = toml::Table::new();
        payload.insert("record".into(), fingerprint.into());
        payload.insert("selection".into(), crate::garage::presets::encode(selection).unwrap().into());
        let store = crate::preset_store::updated(&path, "0000001b", &toml::to_string(&payload).unwrap()).unwrap();
        std::fs::write(&path, store).unwrap();
    };
    write(&record, &selection);
    let restore = |handle, record: &CustomizationRecord| {
        crate::scenes::world::career_preview_selection(
            &dir,
            &model,
            "COBALTSS",
            "UI13",
            handle,
            record,
            Some(&profiles),
        )
        .unwrap()
    };
    assert_eq!(restore(27, &record).color, selection.color);
    assert_eq!(restore(28, &record).color, None, "a neighbouring owned slot does not inherit this paint");
    let mut changed = record.clone();
    changed.set_tuning([[0.0; 7]; 3], 1);
    assert_eq!(restore(27, &changed).color, None, "stale extension must not override a changed native record");
    // A modded spoiler can disappear with its mod. The rest of the stored setup and the
    // stored extension itself must survive.
    let parts = model.cars[0].parts.as_ref().unwrap();
    let body = Category::Body as usize;
    let kit = parts.choices[body].iter().find(|p| Some(p.hash) != parts.stock[body]).unwrap().hash;
    let tables = CarTables::load(&dir).unwrap();
    let index = tables.parts.parts().iter().position(|p| p.name_hash == kit).unwrap();
    assert!(changed.set_part(Category::Body.slot(), Some(index.try_into().unwrap())));
    let mut missing = selection.clone();
    missing.parts.parts[body] = Some(kit);
    missing.parts.parts[Category::Spoiler as usize] = Some(u32::MAX);
    let payload = crate::garage::presets::encode(&missing).unwrap();
    assert!(crate::garage::presets::decode(&payload, &model).is_err());
    write(&changed, &missing);
    let before = std::fs::read(&path).unwrap();
    let fallback = restore(27, &changed);
    assert_eq!(fallback.parts.parts[body], Some(kit));
    assert_eq!(fallback.parts.parts[Category::Spoiler as usize], None);
    assert_eq!(fallback.color, selection.color);
    assert_eq!(std::fs::read(&path).unwrap(), before);
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
#[ignore = "requires installed car assemblies, career rewards and livery textures"]
fn installed_pink_slip_models_assemble_in_the_safehouse_and_on_the_road() {
    use crate::career::{Career, CareerData, grant_rewards};
    use nfsmw_career::blacklist::{KIND_PINK_SLIP, Reward};
    let dir = GameDir::open(std::env::var_os("NFSMW_GAME_DIR").unwrap()).unwrap();
    let data = CareerData::cached(&dir).unwrap();
    let tables = CarTables::load(&dir).unwrap();
    for rank in (2..=15).rev() {
        let name = format!("BL{rank}");
        let mut career = Career::new("award", data.clone(), &Default::default()).unwrap();
        let reward = Reward { kind: Some(KIND_PINK_SLIP), preset: Some(name.clone()), ..Reward::default() };
        grant_rewards(&mut career, &[reward], false);
        let back = Career::from_profile_bytes("award", &career.profile_bytes(), data.clone()).unwrap();
        let look = CarLook::of_handle(&back, blackbox_hash::bstring_hash(&name));
        let folder = &tables.preset(&name).unwrap().car_type_name;
        let (car, options) =
            load(&dir, &Look::SafeHouse(look.clone())).unwrap().unwrap_or_else(|e| panic!("{name}: {e:#}"));
        assert_eq!(&car.name, folder);
        assert!(car.placements.iter().any(|part| part.slot == slot::BODY), "{name} body");
        let record = look.record.clone().unwrap();
        let selection = crate::scenes::world::career_preview_selection(
            &dir,
            &catalog(&dir, folder).unwrap(),
            folder,
            "award",
            record.handle,
            record.customization.as_ref().unwrap(),
            None,
        )
        .unwrap();
        let drive = nfsmw_data::car::load_customized_driving(&dir, folder, &options, &selection.parts).unwrap();
        assert!(drive.placements.iter().any(|part| part.slot == slot::BODY), "{name} driving body");
        if rank == 15 {
            assert!(car.vinyl.is_some() && drive.vinyl.is_some());
            assert!(selection.parts.parts[Category::Body as usize].is_some());
            // Imported aliases keep the original preset as a bonus entry. An owned
            // copy has its own numeric handle and a complete list of native indices.
            let mut native = record.customization.unwrap();
            let car_type = tables.car_type_for_folder(folder).unwrap();
            let ride = tables.preset(&name).unwrap();
            for (slot, part) in nfsmw_data::car::preset_parts(&tables, car_type, ride).into_iter().enumerate() {
                let Some(part) = part else { continue };
                let index = tables.parts.parts().iter().position(|p| *p == part).unwrap();
                assert!(native.set_part(slot, Some(index.try_into().unwrap())));
            }
            let mut copy = look;
            copy.record = Some(CarRecordRef { handle: 82, customization: Some(native), ..record });
            let (owned, _) = load(&dir, &Look::SafeHouse(copy)).unwrap().unwrap();
            assert_eq!(owned.name, "GTI");
            assert!(owned.vinyl.is_some());
            assert_eq!(owned.placements.len(), car.placements.len());
        }
    }
}
