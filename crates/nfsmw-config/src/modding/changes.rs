//! What each mod changes and which mod wins where two change the same thing (docs/specs/mod-manager.md): for the Mods panel and the
//! `mods` console command. Read from the layers of the install, so it says what the game really uses.

use std::collections::BTreeMap;

use game_install::{GameDir, Provider};

/// A file of the install's layout that one mod or more ship.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Shipped {
    /// The mods, the one whose file the game uses first.
    mods: Vec<String>,
    /// The game has a file of that name itself.
    stock: bool,
}

/// Every file the mods ship.
#[derive(Debug, Clone, Default)]
pub struct Changes {
    files: BTreeMap<String, Shipped>,
    shadowed: std::collections::BTreeSet<String>,
}

/// One file of a mod.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileChange {
    /// Other mods that ship this path, regardless of which copy the game reads.
    pub shared_with: Vec<String>,
    pub path: String,
    /// It takes the place of the game's own.
    pub stock: bool,
    /// The mod whose file is used instead of this mod's.
    pub loses_to: Option<String>,
    /// The mods whose file this mod's is used instead of.
    pub wins_over: Vec<String>,
}

/// A file more than one mod ships.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Shared {
    pub path: String,
    pub winner: String,
    pub losers: Vec<String>,
}

impl FileChange {
    /// File priority alone says nothing about lost content.
    pub fn sharing(&self) -> String {
        let name = match self.path.as_str() {
            "global/globalb.lzc" => "the car parts list",
            "global/attributes.bin" => "the attributes database",
            _ => &self.path,
        };
        match self.shared_with.len() {
            1 => format!("Shares {name} with 1 other mod"),
            n => format!("Shares {name} with {n} other mods"),
        }
    }
}

impl Changes {
    pub fn read(dir: &GameDir) -> Self {
        let mut files: BTreeMap<String, Shipped> = BTreeMap::new();
        for layer in dir.layers() {
            let Provider::Overlay(id) = layer.provider else { continue };
            for path in dir.layer_files(id) {
                let stock = dir.in_install(&path);
                files.entry(path).or_insert_with(|| Shipped { mods: Vec::new(), stock }).mods.push(id.to_owned());
            }
        }
        let shadowed = files.values().flat_map(|file| file.mods.iter().skip(1).cloned()).collect();
        Self { files, shadowed }
    }

    /// Is another overlay supplying at least one of this mod's files?
    pub fn shadowed(&self, id: &str) -> bool {
        self.shadowed.contains(id)
    }

    /// The files of the mod `id`: those that lose first, then those that win, then the rest.
    pub fn of(&self, id: &str) -> Vec<FileChange> {
        let mut out: Vec<FileChange> = self
            .files
            .iter()
            .filter_map(|(path, shipped)| {
                let at = shipped.mods.iter().position(|owner| owner == id)?;
                Some(FileChange {
                    path: path.clone(),
                    shared_with: shipped.mods.iter().filter(|owner| owner.as_str() != id).cloned().collect(),
                    stock: shipped.stock,
                    loses_to: (at > 0).then(|| shipped.mods[0].clone()),
                    wins_over: match at {
                        0 => shipped.mods[1..].to_vec(),
                        _ => Vec::new(),
                    },
                })
            })
            .collect();
        out.sort_by_key(|file| (file.loses_to.is_none(), file.wins_over.is_empty(), !file.stock));
        out
    }

    /// The files more than one mod ships, those with the most mods first.
    pub fn shared(&self) -> Vec<Shared> {
        let several = self.files.iter().filter(|(_, shipped)| shipped.mods.len() > 1);
        let mut out: Vec<Shared> = several
            .map(|(path, shipped)| Shared {
                path: path.clone(),
                winner: shipped.mods[0].clone(),
                losers: shipped.mods[1..].to_vec(),
            })
            .collect();
        out.sort_by_key(|file| std::cmp::Reverse(file.losers.len()));
        out
    }

    /// One line for every file whose path has `word` in it: which mod's the game uses, and what it takes the place of.
    pub fn who(&self, word: &str) -> Vec<String> {
        let word = word.replace('\\', "/").to_ascii_lowercase();
        let named = self.files.iter().filter(|(path, _)| path.contains(&word));
        named.map(|(path, shipped)| format!("{}: {}", path.to_ascii_uppercase(), told(shipped))).collect()
    }
}

fn told(shipped: &Shipped) -> String {
    let mut text = shipped.mods[0].clone();
    if shipped.mods.len() > 1 {
        text.push_str(&format!(", over {}", shipped.mods[1..].join(", ")));
    }
    if shipped.stock {
        text.push_str(", in place of the game's own");
    }
    text
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_says_which_mod_wins_and_what_is_the_games_own() {
        let root = std::env::temp_dir().join(format!("nfsmw-changes-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        for file in ["game/GLOBAL/A.BIN", "one/GLOBAL/a.bin", "one/CARS/NEW/G.BIN", "two/global/A.BIN"] {
            let path = root.join(file);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, b"x").unwrap();
        }
        let mut dir = GameDir::open(root.join("game")).unwrap();
        dir.add_overlay("one", root.join("one"), 0).unwrap();
        dir.add_overlay("two", root.join("two"), 0).unwrap();
        let changes = Changes::read(&dir);
        let one = changes.of("one");
        assert_eq!(one.len(), 2);
        assert_eq!((one[0].stock, one[0].loses_to.as_deref()), (true, Some("two")));
        assert_eq!((one[1].path.as_str(), one[1].stock), ("cars/new/g.bin", false));
        assert_eq!(changes.of("two")[0].wins_over, ["one"]);
        assert_eq!(one[0].shared_with, ["two"]);
        assert!(one[0].stock);
        assert!(one[0].sharing().contains("1 other mod"));
        assert_eq!(changes.shared().len(), 1);
        assert_eq!(changes.who("global\\"), ["GLOBAL/A.BIN: two, over one, in place of the game's own"]);
        let _ = std::fs::remove_dir_all(root);
    }
}
