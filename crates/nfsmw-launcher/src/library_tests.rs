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
        Library::read(&self.config(), &[self.mods()], Some(&self.0.join("game")), Language::En)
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
    assert!(library.changes.shadowed("a.mod"));
    assert!(!nfsmw_config::modding::catalog::Filter::Problems.accepts(&find(&library, "a.mod").row));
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

#[test]
fn a_mods_russian_messages_overlay_its_english_labels() {
    let place = Place::new("setting-ru");
    let dir = place.mods().join("a.mod");
    write_mod(
        &dir,
        "a.mod",
        r#"[[setting]]
id = "glow"
label = "glow-label"
help = "glow-help"
kind = "slider"
min = 0
max = 2
step = 0.5
default = 1
"#,
    );
    std::fs::create_dir_all(dir.join("lang/en")).unwrap();
    std::fs::create_dir_all(dir.join("lang/ru")).unwrap();
    std::fs::write(dir.join("lang/en/settings.ftl"), "glow-label = Glow strength\nglow-help = Changes the glow\n")
        .unwrap();
    std::fs::write(dir.join("lang/ru/settings.ftl"), "glow-label = Яркость свечения\n").unwrap();
    let library = Library::read(&place.config(), &[place.mods()], None, Language::Ru);
    let setting = &library.items[0].settings[0].setting;
    assert_eq!(setting.label, "Яркость свечения");
    assert_eq!(setting.help, "Changes the glow");
    assert_eq!(place.read().items[0].settings[0].setting.label, "Glow strength");
}

#[test]
fn compatible_disabled_dependencies_have_a_fix_and_too_old_ones_do_not() {
    let place = Place::new("needed");
    let mods = place.mods();
    write_mod(&mods.join("base"), "base", "");
    write_mod(&mods.join("extra"), "extra", "[dependencies]\nbase='>=1.0.0'");
    write_mod(&mods.join("next"), "next", "[dependencies]\nbase='>=1.1.0'");
    write_mod(&mods.join("future"), "future", "[manager]\nmin_game='99.0.0'");
    write_mod(&mods.join("bad"), "bad", "[requires.interfaces]\n'bb.world'='99.0'");
    place.read().toggle("base").unwrap();
    let library = place.read();
    assert_eq!(find(&library, "extra").needs[0].fix.as_ref().map(|fix| fix.id.as_str()), Some("base"));
    assert!(find(&library, "extra").row.reason.as_deref().unwrap().contains("switched off"));
    assert_eq!(find(&library, "next").needs[0].fix, None);
    library.toggle("base").unwrap();
    let library = place.read();
    assert!(find(&library, "extra").row.loaded);
    for id in ["bad", "future", "next"] {
        assert!(find(&library, id).row.reason.is_some());
    }
    assert!(!find(&library, "next").needs[0].met);
}

#[test]
fn the_conflicting_old_copy_can_be_switched_off_without_deleting_it() {
    let place = Place::new("conflicting-copy");
    write_mod(&place.mods().join("old"), "old", "");
    write_mod(&place.mods().join("new"), "new", "[conflicts]\nold='*'");
    let library = place.read();
    let new = find(&library, "new");
    assert!(!new.row.loaded);
    let fix = new.needs[0].fix.as_ref().unwrap();
    assert!(!fix.enable);
    library.toggle(&fix.id).unwrap();
    let library = place.read();
    assert!(find(&library, "new").row.loaded);
    assert!(!find(&library, "old").row.enabled);
    assert!(place.mods().join("old/mod.toml").exists());
}
