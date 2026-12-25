use super::*;

const SET: &str = "format = 1\n[set]\nalways = true\n[[texture]]\ntarget = \"WALL\"\nfile = \"SETS/wall.png\"\n";

struct Folder(PathBuf);

impl Folder {
    fn new(name: &str) -> Self {
        let root = std::env::temp_dir().join(format!("nfsmw-live-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        Self(root)
    }

    fn put(&self, path: &str, text: &str) {
        let path = self.0.join(path);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }

    /// A mod that replaces one texture; `extra` is added to its manifest.
    fn pack(&self, id: &str, extra: &str) {
        let head = "[api]\nblackbox_modding = \"0.1\"\n[games]\nsupported = [\"nfsmw\"]\n";
        self.put(
            &format!("{id}/mod.toml"),
            &format!("[mod]\nid = \"{id}\"\nname = \"x\"\nversion = \"1.0.0\"\n{head}{extra}"),
        );
        self.put(&format!("{id}/replace/walls.toml"), SET);
        self.put(&format!("{id}/files/SETS/wall.png"), "x");
    }

    fn live(&self, off: &[&str]) -> Vec<String> {
        let policy = Policy::Except(off.iter().map(|id| (*id).to_owned()).collect());
        switchable(std::slice::from_ref(&self.0), &super::super::policy::offer(), &policy).into_iter().collect()
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

#[test]
fn a_mod_that_only_replaces_is_switched_live_on_or_off() {
    let mods = Folder::new("plain");
    mods.pack("a.walls", "[manager]\ncategory = 'world'\nmin_game='0.1.0'\ncredits='Someone'\nchangelog='New'\nhomepage='https://example.org'");
    mods.put("a.walls/README.md", "words are fine");
    assert_eq!(mods.live(&[]), ["a.walls"]);
    assert_eq!(mods.live(&["a.walls"]), ["a.walls"], "a mod that is off can be switched on");
}

#[test]
fn a_mod_with_anything_read_at_the_start_is_not() {
    let mods = Folder::new("start");
    mods.pack("a.files", "");
    mods.put("a.files/files/GLOBAL/GLOBALB.LZC", "a file the game reads");
    mods.pack("b.cars", "");
    mods.put("b.cars/cars/x.toml", "");
    mods.pack("c.music", "[music]\nalways = true\n");
    mods.pack("d.choice", "");
    mods.put("d.choice/replace/walls.toml", &SET.replace("always = true", "kind = \"walls\"\nvalue = \"new\""));
    mods.put("e.cars/mod.toml", "[mod]\nid = \"e.cars\"\n");
    assert!(mods.live(&[]).is_empty(), "{:?}", mods.live(&[]));
}

#[test]
fn a_mod_another_one_needs_is_switched_at_the_start_while_that_one_is_on() {
    let mods = Folder::new("tied");
    mods.pack("a.base", "");
    mods.pack("b.more", "[dependencies]\n\"a.base\" = \"*\"\n");
    assert!(mods.live(&[]).is_empty());
    assert_eq!(mods.live(&["b.more"]), ["a.base"]);
}

#[test]
fn the_live_mods_load_whether_they_are_on_or_off() {
    let live = BTreeSet::from(["a".to_owned()]);
    let off = |ids: &[&str]| Policy::Except(ids.iter().map(|id| (*id).to_owned()).collect());
    assert!(widened(off(&["a"]), &live).allows("a"));
    let both = widened(off(&["a", "b"]), &live);
    assert!(both.allows("a") && !both.allows("b"));
}
