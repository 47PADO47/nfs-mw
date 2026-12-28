//! Which Carbon install to read.

use std::path::{Path, PathBuf};

use anyhow::{Context, Result, bail};
use game_install::{GameDir, GameSpec};

/// No executable: the city is the same in every release of the PC game, and some installs have another program file.
pub const SPEC: GameSpec = GameSpec {
    name: "NFS: Carbon",
    env_var: "NFSC_GAME_DIR",
    app_dir: "nfsmw",
    registry: &[],
    required_files: &["TRACKS/L5RA.BUN", "TRACKS/STREAML5RA.BUN"],
    executable: None,
    known_builds: &[],
};

/// The Carbon install to join: `explicit` (the player's setting), else the folder the environment names. `None` when
/// neither does, which is the normal game.
pub fn open_install(explicit: Option<&Path>) -> Result<Option<GameDir>> {
    let named = std::env::var_os(SPEC.env_var).filter(|v| !v.is_empty()).map(PathBuf::from);
    let Some(path) = named.or_else(|| explicit.map(Path::to_path_buf)) else { return Ok(None) };
    let dir = GameDir::open(&path).with_context(|| format!("indexing {}", path.display()))?;
    let missing = dir.missing_files(&SPEC);
    if !missing.is_empty() {
        bail!("{} does not look like an {} install; missing: {}", path.display(), SPEC.name, missing.join(", "));
    }
    Ok(Some(dir))
}
