use super::*;

fn games(name: &str) -> PathBuf {
    let root = std::env::temp_dir().join(format!("nfsmw-other-games-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(root.join("This Game")).unwrap();
    root
}

fn install(root: &Path, folder: &str, game: &OtherGame) -> PathBuf {
    let dir = root.join(folder);
    for file in game.files {
        let path = dir.join(file);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, b"x").unwrap();
    }
    dir
}

fn config(text: &str) -> Table {
    text.parse().unwrap()
}

#[test]
fn a_game_next_to_this_one_is_found_and_the_players_word_goes_first() {
    let root = games("beside");
    let here = root.join("This Game");
    let nothing = |_: &str| None;
    assert!(find(&Table::new(), &nothing, &here).iter().all(|place| place.found().is_none()));
    let carbon = install(&root, "Some Racer", &KNOWN[0]);
    let found = find(&Table::new(), &nothing, &here);
    assert_eq!((found[0].found(), found[0].source), (Some(carbon.as_path()), Source::Beside));
    assert_eq!(found[1].found(), None, "the other game is not there");

    let wrong = find(&config("[installs]\nnfsc = 'nowhere'\n"), &nothing, &here);
    assert_eq!(wrong[0].found(), None, "a wrong folder is shown, not passed over");
    assert_eq!(wrong[0].missing, Some("TRACKS/L5RA.BUN"));
    let offers = offers(&wrong);
    assert_eq!((offers[0].id.as_str(), offers[0].dir.as_ref()), ("nfsc", None));
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn the_folder_comes_from_the_table_then_the_environment_then_the_earlier_key() {
    let root = games("order");
    let dirs = ["A", "B", "C"].map(|name| install(&root, name, &KNOWN[0]).to_string_lossy().replace('\\', "/"));
    let env = |name: &str| (name == "NFSC_GAME_DIR").then(|| dirs[1].clone());
    let both = config(&format!("[installs]\nnfsc = '{}'\n[carbon]\nfolder = '{}'\n", dirs[0], dirs[2]));
    let at = |table: &Table, env: &dyn Fn(&str) -> Option<String>| {
        find(table, env, &root.join("This Game"))[0].found().map(|dir| dir.to_string_lossy().into_owned())
    };
    assert_eq!(at(&both, &env).as_deref(), Some(dirs[0].as_str()));
    let old = config(&format!("[installs]\nnfsc = ' '\n[carbon]\nfolder = '{}'\n", dirs[2]));
    assert_eq!(at(&old, &env).as_deref(), Some(dirs[1].as_str()), "an empty text says nothing");
    assert_eq!(at(&old, &|_| None).as_deref(), Some(dirs[2].as_str()));
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn a_saved_folder_keeps_the_rest_of_the_file_and_an_empty_one_goes() {
    let root = games("save");
    let path = root.join("config.toml");
    std::fs::write(&path, "backend = \"vulkan\"\n[installs]\nnfsmw2012 = 'E:/x'\n").unwrap();
    let carbon = install(&root, "Carbon", &KNOWN[0]);
    let place = save(&path, &KNOWN[0], &format!(" \"{}\" ", carbon.display())).unwrap();
    assert_eq!(place.found(), Some(carbon.as_path()), "quotes of a copied path are left out");
    let read = config(&std::fs::read_to_string(&path).unwrap());
    assert_eq!(read["installs"].as_table().unwrap().len(), 2);
    assert_eq!(read["backend"].as_str(), Some("vulkan"));
    assert_eq!(save(&path, &KNOWN[0], "").unwrap().found(), None);
    let read = config(&std::fs::read_to_string(&path).unwrap());
    assert!(read["installs"].get("nfsc").is_none() && read["installs"].get("nfsmw2012").is_some());
    let _ = std::fs::remove_dir_all(root);
}
