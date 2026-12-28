//! Partial reads address only pinned DEFLATE payloads. Validate decoded sizes
//! and SHA-256 independently. Never extract a name supplied by the archive.
use super::{Entry, Pack};
use crate::{
    job::Progress,
    sources::net::{Fetch, Github},
    updater::package::{copy, hash},
};
use anyhow::{Context, Result, ensure};
use flate2::read::DeflateDecoder;
use std::{
    fs::{self, File},
    io::Read,
    path::Path,
};
use zip::ZipArchive;

trait Source {
    fn range(&self, pack: &Pack, file: &Entry) -> Result<Option<Box<dyn Read>>>;
    fn full(&self, pack: &Pack) -> Result<Box<dyn Read>>;
}
impl Source for Github {
    fn range(&self, pack: &Pack, file: &Entry) -> Result<Option<Box<dyn Read>>> {
        self.range(&pack.url, file.offset, file.compressed, pack.size)
    }
    fn full(&self, pack: &Pack) -> Result<Box<dyn Read>> {
        self.open(&pack.url, true)
    }
}

struct Meter<'a, R>(R, &'a Progress);
impl<R: Read> Read for Meter<'_, R> {
    fn read(&mut self, buffer: &mut [u8]) -> std::io::Result<usize> {
        if self.1.stopped() {
            return Err(std::io::Error::other("Cancelled"));
        }
        let n = self.0.read(buffer)?;
        self.1.add(n as u64);
        Ok(n)
    }
}

fn save(dir: &Path, file: &Entry, input: impl Read, p: &Progress) -> Result<()> {
    let path = dir.join(&file.name);
    let mut out = File::create_new(&path)?;
    let mut stream = input.take(file.size + 1);
    let mut buf = [0; 65536];
    use std::io::Write;
    loop {
        ensure!(!p.stopped(), "Cancelled");
        let n = stream.read(&mut buf)?;
        if n == 0 {
            break;
        }
        out.write_all(&buf[..n])?;
    }
    drop(out);
    ensure!(file.valid(dir), "Downloaded file did not match the release.");
    Ok(())
}

fn partial(pack: &Pack, dir: &Path, p: &Progress, source: &dyn Source, terms: bool) -> Result<()> {
    let selected = || pack.files.iter().filter(|e| !terms || e.name.ends_with(".txt"));
    p.set_total(selected().map(|e| e.compressed).sum());
    for entry in selected() {
        ensure!(!p.stopped(), "Cancelled");
        let input = source.range(pack, entry)?.context("No range support")?;
        let mut decoder = DeflateDecoder::new(Meter(input.take(entry.compressed), p));
        save(dir, entry, &mut decoder, p)?;
        ensure!(decoder.total_in() == entry.compressed, "Incomplete range.");
    }
    Ok(())
}

fn download(pack: &Pack, dir: &Path, p: &Progress, source: &dyn Source) -> Result<()> {
    if partial(pack, dir, p, source, false).is_ok() {
        return Ok(());
    }
    ensure!(!p.stopped(), "Cancelled");
    // Discard partial files, never combine a failed response with the fallback.
    for file in &pack.files {
        let path = dir.join(&file.name);
        if path.exists() {
            fs::remove_file(path)?;
        }
    }
    p.set_total(pack.size);
    let mut tmp = tempfile::NamedTempFile::new_in(dir)?;
    copy(source.full(pack)?, tmp.as_file_mut(), pack.size, p)?;
    ensure!(hash(tmp.path())? == pack.sha256, "The archive checksum did not match.");
    p.set_total(0);
    let mut zip = ZipArchive::new(tmp.reopen()?)?;
    for entry in &pack.files {
        let input = zip.by_name(&entry.path)?;
        ensure!(
            input.is_file() && !input.encrypted() && !input.is_symlink() && input.size() == entry.size,
            "Invalid archive file"
        );
        save(dir, entry, input, p)?;
    }
    drop(zip);
    tmp.close()?;
    Ok(())
}

pub(super) fn fetch(pack: &Pack, dir: &Path, p: &Progress) -> Result<()> {
    download(pack, dir, p, &Github::new())
}

pub(super) fn terms(pack: &Pack, p: &Progress) -> Result<String> {
    // Reading terms before accepting must never request the full SDK.
    let temp = tempfile::tempdir()?;
    partial(pack, temp.path(), p, &Github::new(), true)?;
    let mut text = String::new();
    for file in pack.files.iter().filter(|e| e.name.ends_with(".txt")) {
        let bytes = fs::read(temp.path().join(&file.name))?;
        text.push_str(&format!("{}\n\n", file.name));
        text.push_str(&decode_text(&bytes));
        text.push_str("\n\n");
    }
    Ok(text)
}

// Some vendor notices contain Windows punctuation mixed with UTF-8.
fn decode_text(bytes: &[u8]) -> String {
    let mut text = String::new();
    for part in bytes.utf8_chunks() {
        text.push_str(part.valid());
        for &byte in part.invalid() {
            text.push(match byte {
                0x91 | 0x92 => '\'',
                0x93 | 0x94 => '"',
                0x96 | 0x97 => '-',
                other => char::from(other),
            });
        }
    }
    text.replace("\r\n", "\n")
}

#[cfg(test)]
mod tests;
