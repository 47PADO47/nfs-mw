//! Only the USA retail edition. All paths come from the importer, never the disc.

use anyhow::{Context, Result, ensure};
use disc_image::{Entry, Image, Section};
use sha2::{Digest, Sha256};
use std::io::{Read, Seek, SeekFrom};
use std::path::Path;

const USA: &str = "aebdf3c14d1e4e4ed2c130d94bc1a0e97bd6d5bf39bdfdef33c3909c9cc4ba4c";
const EDITION: &str = "Choose a Most Wanted (2005) Xbox 360 USA disc image. Other editions are not supported.";

pub(super) struct Disc {
    image: Image,
    index: Vec<u8>,
}

fn entry<'a>(image: &'a Image, name: &str) -> Result<&'a Entry> {
    image.files().iter().find(|f| f.path.eq_ignore_ascii_case(name)).with_context(|| format!("Missing {name}"))
}

fn read(image: &Image, name: &str, limit: u64) -> Result<Vec<u8>> {
    let source = entry(image, name)?;
    ensure!(source.size <= limit, "Unexpected size for {name}");
    let mut bytes = vec![0; source.size as usize];
    image.read(source)?.read_exact(&mut bytes)?;
    Ok(bytes)
}

fn check(data: &[u8], digest: &str) -> bool {
    format!("{:x}", Sha256::digest(data)) == digest
}

impl Disc {
    pub fn open(path: &Path) -> Result<Self> {
        let image = Image::open_xbox(path).context(EDITION)?;
        let exe = read(&image, "default.xex", 32 << 20).context(EDITION)?;
        ensure!(check(&exe, USA), EDITION);
        let index = read(&image, "nfs/zdir.bin", 1 << 20)?;
        ensure!(index.len() == 33360, "The disc index is damaged.");
        Ok(Self { image, index })
    }

    fn file(&self, name: &str) -> Result<(Section, u64, u64)> {
        let hash = blackbox_hash::bstring_hash(&name.replace('/', "\\").to_ascii_uppercase());
        let row = self
            .index
            .as_chunks::<24>()
            .0
            .iter()
            .find(|row| row[..4] == hash.to_le_bytes())
            .with_context(|| format!("Missing {name}"))?;
        let word = |at| u32::from_le_bytes(row[at..at + 4].try_into().expect("fixed index row"));
        let archive = entry(&self.image, &format!("nfs/zzdata{}.bin", word(4)))?;
        let start = u64::from(word(8)) * 2048;
        let size = u64::from(word(16));
        ensure!(start + size <= archive.size, "{name} extends past its archive");
        Ok((self.image.read(archive)?, start, size))
    }

    pub fn verified(&self, name: &str, range: Option<(u64, usize)>, digest: &str) -> Result<Vec<u8>> {
        let (mut file, start, length) = self.file(name)?;
        let (offset, size) = range.unwrap_or((0, length as usize));
        ensure!(size <= 64 << 20 && offset + size as u64 <= length, "Unexpected size for {name}");
        file.seek(SeekFrom::Start(start + offset))?;
        let mut bytes = vec![0; size];
        file.read_exact(&mut bytes)?;
        ensure!(check(&bytes, digest), "The disc data for {name} is damaged or from a different edition.");
        Ok(bytes)
    }

    pub fn copy_movies(&self, stage: &Path, progress: &crate::job::Progress) -> Result<()> {
        use nfsmw_data::xbox_movies::FILMS;
        use std::{fs, io::Write};
        let target = stage.join("files/XBOX_MOVIES");
        fs::create_dir_all(&target)?;
        progress.set_total(FILMS.iter().map(|f| f.bytes).sum());
        let mut buffer = vec![0; 1 << 20];
        for film in FILMS {
            super::running(progress)?;
            let name = film.file();
            let source = entry(&self.image, &format!("movies/{name}"))?;
            ensure!(source.size == film.bytes, "Unexpected length for {name}");
            let mut input = self.image.read(source)?;
            let mut output = fs::File::create_new(target.join(&name))?;
            let mut digest = Sha256::new();
            loop {
                super::running(progress)?;
                let n = input.read(&mut buffer)?;
                if n == 0 {
                    break;
                }
                output.write_all(&buffer[..n])?;
                digest.update(&buffer[..n]);
                progress.add(n as u64);
            }
            ensure!(format!("{:x}", digest.finalize()) == film.sha256, "Damaged disc movie {name}");
        }
        Ok(())
    }
}
