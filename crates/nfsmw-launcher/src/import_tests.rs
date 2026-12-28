//! Discs made here, with empty files of the names the game needs.

use std::io::Cursor;

use zip::ZipWriter;
use zip::write::SimpleFileOptions;

use super::*;

const S: usize = 2048;

fn record(name: &str, sector: usize, size: usize, folder: bool) -> Vec<u8> {
    let name = if name.is_empty() { vec![0] } else { name.as_bytes().to_vec() };
    let mut out = vec![0u8; (33 + name.len()).next_multiple_of(2)];
    out[0] = out.len() as u8;
    out[2..6].copy_from_slice(&(sector as u32).to_le_bytes());
    out[10..14].copy_from_slice(&(size as u32).to_le_bytes());
    out[25] = u8::from(folder) * 2;
    out[32] = name.len() as u8;
    out[33..33 + name.len()].copy_from_slice(&name);
    out
}

/// An image with the files at its top level.
fn disc(volume: &str, files: &[(&str, Vec<u8>)]) -> Vec<u8> {
    let mut head = vec![0u8; S];
    head[0] = 1;
    head[1..6].copy_from_slice(b"CD001");
    head[40..72].fill(b' ');
    head[40..40 + volume.len()].copy_from_slice(volume.as_bytes());
    head[156..190].copy_from_slice(&record("", 18, S, true));
    let mut end = vec![0u8; S];
    (end[0], end[1], end[2], end[3], end[4], end[5]) = (255, b'C', b'D', b'0', b'0', b'1');
    let (mut table, mut data) = (Vec::new(), Vec::new());
    for (name, bytes) in files {
        table.extend(record(name, 19 + data.len() / S, bytes.len(), false));
        data.extend_from_slice(bytes);
        data.resize(data.len().next_multiple_of(S), 0);
    }
    table.resize(S, 0);
    [vec![0u8; 16 * S], head, end, table, data].concat()
}

fn archive(files: &[&str]) -> Vec<u8> {
    let mut zip = ZipWriter::new(Cursor::new(Vec::new()));
    for file in files {
        zip.start_file(*file, SimpleFileOptions::default()).unwrap();
        zip.write_all(file.as_bytes()).unwrap();
    }
    zip.finish().unwrap().into_inner()
}

struct Folder(PathBuf);

impl Folder {
    fn new(name: &str) -> Self {
        let dir = std::env::temp_dir().join(format!("nfsmw-launcher-import-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        Self(dir)
    }

    fn save(&self, name: &str, bytes: &[u8]) -> PathBuf {
        let path = self.0.join(name);
        std::fs::write(&path, bytes).unwrap();
        path
    }

    fn left(&self) -> Vec<PathBuf> {
        crate::game_files::subfolders(&self.0)
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

#[test]
fn a_game_in_the_archives_of_two_discs_is_copied_together() {
    let folder = Folder::new("two");
    let (first, second) = SPEC.required_files.split_at(3);
    let one = folder.save("1.iso", &disc("MW_1", &[("AUTORUN.EXE", b"x".to_vec()), ("ONE.ZIP", archive(first))]));
    let two = folder.save("2.iso", &disc("MW_2", &[("TWO.ZIP", archive(second))]));
    let progress = Progress::default();
    let alone = run(std::slice::from_ref(&one), &folder.0, &progress).unwrap_err();
    assert!(alone.to_string().contains("more discs"), "{alone:#}");
    let game = run(&[one.clone(), two], &folder.0, &progress).unwrap();
    assert!(crate::game_files::assess_picked(&game).is_ready());
    assert_eq!(std::fs::read(game.join("CARS/TEXTURES.BIN")).unwrap(), b"CARS/TEXTURES.BIN");
    assert!(!game.join("AUTORUN.EXE").exists(), "only the game itself is copied");
    assert_eq!(progress.part(), Some(1.0));
    let again = run(&[one], &folder.0, &Progress::default()).unwrap_err();
    assert!(again.to_string().contains("already there"), "a folder that exists is never written to");
}

#[test]
fn a_stopped_copy_and_a_bad_name_leave_nothing_behind() {
    let folder = Folder::new("stop");
    let image = folder.save("1.iso", &disc("MW", &[("A.ZIP", archive(SPEC.required_files))]));
    let progress = Progress::default();
    progress.stop();
    assert!(run(&[image], &folder.0, &progress).is_err());
    let mut names = SPEC.required_files.to_vec();
    names.push("../outside.txt");
    let image = folder.save("2.iso", &disc("MW", &[("A.ZIP", archive(&names))]));
    assert!(run(&[image], &folder.0, &Progress::default()).is_err());
    assert_eq!(folder.left(), Vec::<PathBuf>::new());
}

#[test]
fn a_console_disc_and_a_disc_without_the_game_are_named() {
    let folder = Folder::new("other");
    let xbox = folder.save("x.iso", &disc("XBOX360", &[("A.TXT", b"x".to_vec())]));
    let error = run(&[xbox], &folder.0, &Progress::default()).unwrap_err().to_string();
    assert!(error.contains("Xbox") && error.contains("PC version"), "{error}");
    let other = folder.save("o.iso", &disc("OTHER", &[("SETUP.CAB", b"x".to_vec())]));
    let error = run(&[other], &folder.0, &Progress::default()).unwrap_err().to_string();
    assert!(error.contains("install the game from the disc first"), "{error}");
}
