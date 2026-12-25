use super::*;

/// A place for mods and a config file, removed at the end.
pub struct Place(pub PathBuf);

impl Place {
    pub fn new(name: &str) -> Self {
        let root = std::env::temp_dir().join(format!("nfsmw-launcher-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join("mods")).unwrap();
        Self(root)
    }

    pub fn mods(&self) -> PathBuf {
        self.0.join("mods")
    }

    pub fn config(&self) -> PathBuf {
        self.0.join("config.toml")
    }

    pub fn read(&self) -> Library {
        Library::read(&self.config(), &[self.mods()], Some(&self.0.join("game")))
    }
}

impl Drop for Place {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

pub fn write_mod(folder: &Path, id: &str, more: &str) {
    std::fs::create_dir_all(folder).unwrap();
    let text = format!(
        "[mod]\nid = \"{id}\"\nname = \"The {id}\"\nversion = \"1.0.0\"\n[api]\nblackbox_modding = \"0.1\"\n\
         [games]\nsupported = [\"nfsmw\"]\n{more}"
    );
    std::fs::write(folder.join(MANIFEST_FILE), text).unwrap();
}

fn ids(library: &Library) -> Vec<&str> {
    library.items.iter().map(|item| item.row.id.as_str()).collect()
}

fn find<'a>(library: &'a Library, id: &str) -> &'a Item {
    library.items.iter().find(|item| item.row.id == id).unwrap()
}

#[test]
fn the_list_has_every_mod_and_says_what_is_wrong() {
    let place = Place::new("list");
    crate::game_files::tests::fake_game(&place.0.join("game"));
    let mods = place.mods();
    for id in ["a.mod", "b.mod"] {
        write_mod(&mods.join(id), id, "");
        std::fs::create_dir_all(mods.join(id).join("files/GLOBAL")).unwrap();
        std::fs::write(mods.join(id).join("files/GLOBAL/GLOBALB.LZC"), b"x").unwrap();
    }
    write_mod(&mods.join("needy"), "needy", "[dependencies]\n\"not.there\" = \"1\"\n");
    write_mod(&mods.join("carbon"), "carbon", "[installs.nfsc]\n");
    write_mod(&mods.join("ported"), "ported", "[requires]\n\"bb.world\" = \"1.0\"\n");
    std::fs::create_dir_all(mods.join("rubbish")).unwrap();
    let library = place.read();
    assert_eq!(library.items.len(), 5);
    assert_eq!(library.broken.len(), 1);
    assert!(find(&library, "a.mod").row.loaded);
    assert!(find(&library, "ported").row.loaded, "an interface is the game's to check");
    let needy = find(&library, "needy");
    assert!(!needy.row.loaded && needy.row.reason.as_deref().unwrap().contains("not.there"));
    assert!(find(&library, "carbon").needs.iter().any(|need| !need.met && need.text.contains("Carbon")));
    let shared = library.changes.shared();
    assert_eq!((shared[0].winner.as_str(), shared[0].losers[0].as_str()), ("b.mod", "a.mod"));
}

#[test]
fn a_switch_and_a_move_are_in_the_file_the_game_reads() {
    let place = Place::new("switch");
    for id in ["a.mod", "b.mod", "c.mod"] {
        write_mod(&place.mods().join(id), id, "");
    }
    let library = place.read();
    assert_eq!(ids(&library), ["c.mod", "b.mod", "a.mod"], "the last one loaded wins, so it is first");
    library.toggle("b.mod").unwrap();
    library.shift(&place.config(), 2, 0).unwrap();
    let again = place.read();
    assert_eq!(ids(&again), ["a.mod", "c.mod", "b.mod"], "a mod that is off keeps its place");
    assert!(!find(&again, "b.mod").row.enabled && again.is_ordered());
    let text = std::fs::read_to_string(place.config()).unwrap();
    assert_eq!(parse_list(&text, DISABLED_KEY), ["b.mod"]);
    assert_eq!(priority::read(&text.parse().unwrap()), Priorities::from([("a.mod".into(), 1)]));
}

#[test]
fn a_setting_is_kept_where_the_game_looks_and_its_label_is_translated() {
    let place = Place::new("setting");
    let dir = place.mods().join("a.mod");
    write_mod(
        &dir,
        "a.mod",
        "[[setting]]\nid = \"glow\"\nlabel = \"glow-label\"\nkind = \"slider\"\nmin = 0\nmax = 2\nstep = 0.5\ndefault = 1\n",
    );
    std::fs::create_dir_all(dir.join("lang/en")).unwrap();
    std::fs::write(dir.join("lang/en/a.ftl"), "# note\nglow-label = Glow strength\n").unwrap();
    let library = place.read();
    let shown = &library.items[0].settings[0];
    assert_eq!((shown.setting.label.as_str(), shown.value), ("Glow strength", 1.0));
    save_setting(&place.config(), "a.mod", &shown.setting, 1.6).unwrap();
    assert_eq!(place.read().items[0].settings[0].value, 1.5, "it is on the slider's step");
}
