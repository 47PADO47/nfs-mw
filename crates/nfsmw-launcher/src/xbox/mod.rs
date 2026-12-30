//! Optional artwork and movies from the player's own Xbox 360 disc. All conversion is local.

mod disc;
mod pack;
mod pixels;
#[cfg(test)]
mod tests;
mod usa;

use crate::i18n::t;
use std::fs;
use std::path::Path;

use anyhow::{Context, Result, ensure};
use game_install::GameDir;

use crate::{job::Progress, mod_files, versions};
use disc::Disc;

const SKY_FILE: &str = "GLOBAL/DYNTEX.BIN";
const SKY_DIGEST: &str = "1a9e9559f791fb0fcc787ebe5c12a2d88903e51a592dd14e29ece5049e31426a";
const VINYLS: u64 = 10874;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Part {
    Vinyls,
    World,
    Movies,
}

impl Part {
    pub fn id(self) -> &'static str {
        match self {
            Self::Vinyls => "local.xbox360-vinyls",
            Self::World => "local.xbox360-world",
            Self::Movies => nfsmw_data::xbox_movies::MOD_ID,
        }
    }
    pub fn name(self) -> &'static str {
        match self {
            Self::Vinyls => "Xbox 360 vinyls",
            Self::World => "Xbox 360 world and sky",
            Self::Movies => "Xbox 360 movies",
        }
    }

    fn manifest(self) -> String {
        format!(
            r#"[mod]
id = "{}"
name = "{}"
version = "1.0.0"
authors = ["EA"]
description = "Imported from your own USA Xbox 360 disc. For personal use only."
license = "LicenseRef-Local-Disc-Only"

[api]
blackbox_modding = "0.1"
[games]
supported = ["nfsmw"]
[content]
priority = -100
[manager]
category = "{}"
"#,
            self.id(),
            self.name(),
            match self {
                Self::Movies => "other",
                _ => "textures",
            }
        )
    }
}

fn running(progress: &Progress) -> Result<()> {
    ensure!(!progress.stopped(), "Import cancelled. No mod was installed.");
    Ok(())
}

pub fn check(path: &Path) -> Result<()> {
    Disc::open(path).map(drop)
}

fn overlay(
    game: &GameDir,
    disc: &Disc,
    relative: &str,
    digest: &str,
    part: Part,
    stage: &Path,
    progress: &Progress,
) -> Result<()> {
    running(progress)?;
    let source = disc.verified(relative, None, digest)?;
    ensure!(game.size(relative)? <= 64 << 20, "Unexpectedly large PC texture pack");
    let pc = game.read(relative)?;
    let bytes = pack::rebuild(&pc, &source, part, progress)?;
    let path = stage.join("files").join(relative);
    fs::create_dir_all(path.parent().context("Missing folder")?)?;
    Ok(fs::write(path, bytes)?)
}

fn world(disc: &Disc, stage: &Path, progress: &Progress) -> Result<()> {
    let textures = stage.join("textures");
    fs::create_dir(&textures)?;
    for group in usa::WORLD {
        running(progress)?;
        let name = match group.start {
            0 => "GLOBAL/INGAMEA.BUN",
            _ => "TRACKS/STREAML2RA.BUN",
        };
        let source = disc.verified(name, Some((group.start, group.size)), group.digest)?;
        let section = ea_compress::unwrap(&source)?;
        for &(key, at, width, height, format) in group.images {
            running(progress)?;
            let dds = pixels::dds(section.get(at..).context("Short world section")?, width, height, format)?;
            fs::write(textures.join(format!("0x{key:08X}.dds")), dds)?;
            progress.add(1);
        }
    }
    Ok(())
}

/// Stage a whole part beside the mods folder. Cancellation drops only our temporary directory.
pub fn install(path: &Path, pc: &Path, mods: &Path, part: Part, progress: &Progress) -> Result<()> {
    let disc = Disc::open(path)?;
    running(progress)?;
    let game = GameDir::open(pc)?;
    stage_mod(mods, part, progress, |stage| convert(&game, &disc, stage, part, progress))
}

fn stage_mod(mods: &Path, part: Part, progress: &Progress, write: impl FnOnce(&Path) -> Result<()>) -> Result<()> {
    fs::create_dir_all(mods)?;
    let root = mods.canonicalize()?;
    let parent = root.parent().with_context(|| t!("xbox-mods-root"))?;
    let temp = tempfile::Builder::new().prefix(".xbox-art-").tempdir_in(parent)?;
    let stage = temp.path().join(part.id());
    fs::create_dir(&stage)?;
    fs::write(stage.join("mod.toml"), part.manifest())?;
    fs::write(stage.join(".nfsmw-local-only"), "Made from your own disc. Do not share.\n")?;
    let found = mod_files::look(&stage)?.pop().context("Invalid local mod")?;
    write(&stage)?;
    running(progress)?;
    versions::install(&root, &stage, &found, progress, None)?;
    Ok(())
}

fn convert(game: &GameDir, disc: &Disc, stage: &Path, part: Part, progress: &Progress) -> Result<()> {
    // Only a few 4 MiB records and compression workspaces in memory at once.
    let pool = rayon::ThreadPoolBuilder::new().num_threads(4).build()?;
    pool.install(|| -> Result<()> {
        match part {
            Part::Vinyls => {
                progress.set_total(VINYLS);
                for (car, digest) in usa::CARS {
                    let relative = format!("CARS/{car}/VINYLS.BIN");
                    overlay(game, disc, &relative, digest, part, stage, progress).with_context(|| relative)?;
                }
            }
            Part::World => {
                progress
                    .set_total(usa::WORLD.iter().map(|g| g.images.len() as u64).sum::<u64>() + usa::SKY.len() as u64);
                world(disc, stage, progress)?;
                overlay(game, disc, SKY_FILE, SKY_DIGEST, part, stage, progress).context(SKY_FILE)?;
            }
            Part::Movies => disc.copy_movies(stage, progress)?,
        }
        Ok(())
    })
}
