//! Which folder holds the player's own copy of the game: look for likely ones, and say in plain words what a folder is and what it
//! lacks. The files are only read.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use game_install::{DiscoverError, Discovered, GameDir, Source};
use nfsmw_data::game::SPEC;

/// What a folder turned out to be.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Verdict {
    /// The game can run from it.
    Ready,
    /// It is the game, but files are missing.
    Incomplete(Vec<&'static str>),
    /// It holds another game, named here.
    OtherGame(&'static str),
    /// Nothing of the game is in it.
    NotTheGame,
    /// It cannot be read.
    Unreadable(String),
}

/// A folder and what it is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Install {
    pub dir: PathBuf,
    pub verdict: Verdict,
}

impl Install {
    pub fn is_ready(&self) -> bool {
        self.verdict == Verdict::Ready
    }

    /// The verdict in a sentence for the player.
    pub fn told(&self) -> String {
        match &self.verdict {
            Verdict::Ready => "Everything the game needs is here.".to_owned(),
            Verdict::Incomplete(missing) => {
                let rest = if missing.len() > 3 { format!(" and {} more", missing.len() - 3) } else { String::new() };
                let named = missing.iter().take(3).copied().collect::<Vec<_>>().join(", ");
                format!(
                    "This is Most Wanted, but files are missing: {named}{rest}. Repair or reinstall the game, or pick another copy."
                )
            }
            Verdict::OtherGame(name) => {
                format!("This is {name}. Pick the folder of Need for Speed: Most Wanted (2005) for PC.")
            }
            Verdict::NotTheGame => {
                "Need for Speed: Most Wanted (2005) is not in this folder. Pick the folder that has speed.exe in it."
                    .to_owned()
            }
            Verdict::Unreadable(error) => format!("This folder cannot be read: {error}"),
        }
    }
}

/// Files that only these games have, to name a folder picked by mistake.
const OTHERS: [(&str, &str); 4] = [
    ("TRACKS/STREAML5RA.BUN", "Need for Speed: Carbon"),
    ("TRACKS/STREAML4RA.BUN", "Need for Speed: Underground 2"),
    ("SHADERS.BNDL", "Need for Speed: Most Wanted from 2012"),
    ("default.xex", "a copy for the Xbox 360"),
];

/// Look at one folder.
pub fn assess(dir: &Path) -> Install {
    let verdict = |verdict| Install { dir: dir.to_path_buf(), verdict };
    let quick: Vec<&'static str> =
        SPEC.required_files.iter().copied().filter(|file| !dir.join(file).is_file()).collect();
    if quick.is_empty() {
        return verdict(Verdict::Ready);
    }
    if let Some((_, name)) = OTHERS.iter().find(|(file, _)| dir.join(file).is_file()) {
        return verdict(Verdict::OtherGame(name));
    }
    if quick.len() == SPEC.required_files.len() && !dir.join("speed.exe").is_file() {
        return verdict(if dir.is_dir() {
            Verdict::NotTheGame
        } else {
            Verdict::Unreadable("it does not exist".into())
        });
    }
    // Where names are case-sensitive the quick look is not enough; the game's own check is.
    match GameDir::open(dir).map(|found| found.missing_files(&SPEC)) {
        Ok(missing) if missing.is_empty() => verdict(Verdict::Ready),
        Ok(missing) => verdict(Verdict::Incomplete(missing)),
        Err(error) => verdict(Verdict::Unreadable(error.to_string())),
    }
}

/// Look at the folder the player picked. Someone who picks a folder inside the game, or the one around it, gets the game's own.
pub fn assess_picked(picked: &Path) -> Install {
    let own = assess(picked);
    if own.is_ready() {
        return own;
    }
    let around = picked.parent().map(Path::to_path_buf);
    let near = around.into_iter().chain(subfolders(picked)).map(|dir| assess(&dir)).find(Install::is_ready);
    near.unwrap_or(own)
}

/// Every likely folder with the game in it, those that are ready first. Takes a moment on a slow disk.
pub fn search() -> Vec<Install> {
    let mut found: Vec<Install> = Vec::new();
    let mut seen = BTreeSet::new();
    let mut look = |dir: PathBuf| {
        let install = assess(&dir);
        let is_game = matches!(install.verdict, Verdict::Ready | Verdict::Incomplete(_));
        if is_game && seen.insert(dir.to_string_lossy().to_lowercase().replace('/', "\\")) {
            found.push(install);
        }
    };
    let registered = SPEC.registry.iter().filter_map(game_install::registry_string);
    registered.map(|text| PathBuf::from(text.trim().trim_matches('"'))).for_each(&mut look);
    for root in likely_roots() {
        for dir in subfolders(&root) {
            subfolders(&dir).into_iter().filter(|inner| is_likely(inner)).for_each(&mut look);
            look(dir);
        }
    }
    found.sort_by_key(|install| !install.is_ready());
    found
}

/// The first copy the game can run from.
pub fn first_ready(found: &[Install]) -> Option<&Path> {
    found.iter().find(|install| install.is_ready()).map(|install| install.dir.as_path())
}

/// What names the game's folder in a way that wins over a choice made in the launcher, if anything does. A folder that is gone counts
/// too: the game would not start, whatever the player chose.
pub fn fixed_by(found: &Result<Discovered, DiscoverError>) -> Option<String> {
    let (source, gone) = match found {
        Ok(found) => (&found.source, None),
        Err(DiscoverError::NotADirectory { path, origin }) => (origin, Some(path)),
        Err(DiscoverError::NotFound { .. }) => return None,
    };
    if matches!(source, Source::ConfigFile(_) | Source::Registry(_)) {
        return None;
    }
    let gone = gone.map(|path| format!(" ({}, which does not exist)", path.display())).unwrap_or_default();
    Some(format!("{source}{gone}"))
}

/// A folder inside another is looked at only when its name says it could be the game.
fn is_likely(dir: &Path) -> bool {
    let name = dir.file_name().map(|name| name.to_string_lossy().to_lowercase()).unwrap_or_default();
    ["need for speed", "most wanted", "nfs", "mostwanted"].iter().any(|word| name.contains(word))
}

/// Where games are usually installed, on every disk.
#[cfg(windows)]
fn likely_roots() -> Vec<PathBuf> {
    const FOLDERS: [&str; 7] = [
        "Games",
        "Program Files (x86)\\EA GAMES",
        "Program Files\\EA GAMES",
        "Program Files (x86)",
        "Program Files",
        "GOG Games",
        "",
    ];
    let drives = ('C'..='Z').map(|letter| PathBuf::from(format!("{letter}:\\"))).filter(|drive| drive.is_dir());
    drives.flat_map(|drive| FOLDERS.map(|folder| drive.join(folder))).filter(|dir| dir.is_dir()).collect()
}

#[cfg(not(windows))]
fn likely_roots() -> Vec<PathBuf> {
    let home = std::env::var_os("HOME").map(PathBuf::from);
    let folders = ["Games", ".wine/drive_c/Program Files (x86)/EA GAMES", ".wine/drive_c/Program Files/EA GAMES"];
    home.iter().flat_map(|home| folders.map(|folder| home.join(folder))).filter(|dir| dir.is_dir()).collect()
}

/// The folders in `dir`, sorted. Folders that do not open have none.
pub fn subfolders(dir: &Path) -> Vec<PathBuf> {
    let entries = std::fs::read_dir(dir).into_iter().flatten().flatten();
    let mut found: Vec<PathBuf> = entries.map(|entry| entry.path()).filter(|path| path.is_dir()).collect();
    found.sort();
    found
}

#[cfg(test)]
pub mod tests {
    use super::*;

    /// A folder with empty files of the names the game needs.
    pub fn fake_game(dir: &Path) {
        for file in SPEC.required_files {
            let path = dir.join(file);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, b"x").unwrap();
        }
    }

    #[test]
    fn a_folder_is_told_apart() {
        let root = std::env::temp_dir().join(format!("nfsmw-launcher-files-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let game = root.join("Need for Speed Most Wanted");
        fake_game(&game);
        assert!(assess(&game).is_ready());
        assert_eq!(assess_picked(&game.join("TRACKS")).dir, game, "a folder in the game leads to the game");
        assert_eq!(assess_picked(&root).dir, game, "and so does the folder around it");
        std::fs::remove_file(game.join("TRACKS/L2RA.BUN")).unwrap();
        assert_eq!(assess(&game).verdict, Verdict::Incomplete(vec!["TRACKS/L2RA.BUN"]));
        assert_eq!(assess(&root).verdict, Verdict::NotTheGame);
        assert!(matches!(assess(&root.join("nowhere")).verdict, Verdict::Unreadable(_)));
        let carbon = root.join("Carbon/TRACKS");
        std::fs::create_dir_all(&carbon).unwrap();
        std::fs::write(carbon.join("STREAML5RA.BUN"), b"x").unwrap();
        assert_eq!(assess(&root.join("Carbon")).verdict, Verdict::OtherGame("Need for Speed: Carbon"));
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn the_first_complete_copy_is_taken() {
        let install = |dir: &str, verdict| Install { dir: dir.into(), verdict };
        let broken = install("a", Verdict::Incomplete(vec!["TRACKS/L2RA.BUN"]));
        assert_eq!(first_ready(std::slice::from_ref(&broken)), None);
        let found = [broken, install("b", Verdict::Ready), install("c", Verdict::Ready)];
        assert_eq!(first_ready(&found), Some(Path::new("b")));
    }

    #[test]
    fn a_folder_fixed_elsewhere_is_named_even_when_it_is_gone() {
        let gone = |origin| Err(DiscoverError::NotADirectory { path: "Z:/gone".into(), origin });
        let told = fixed_by(&gone(Source::Environment(SPEC.env_var))).unwrap();
        assert!(told.contains(SPEC.env_var) && told.contains("Z:/gone"), "{told}");
        assert_eq!(fixed_by(&gone(Source::ConfigFile("config.toml".into()))), None, "the launcher can change that one");
        let kept = Discovered { path: "game".into(), source: Source::Environment(SPEC.env_var) };
        assert!(fixed_by(&Ok(kept)).is_some());
    }
}
