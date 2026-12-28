//! Images made here, so no disc is needed.

use std::io::{Read, Seek, SeekFrom};
use std::path::PathBuf;

use super::*;

const S: usize = SECTOR as usize;

fn record(name: &[u8], sector: u32, size: u32, flags: u8) -> Vec<u8> {
    let length = (33 + name.len()).next_multiple_of(2);
    let mut out = vec![0u8; length];
    out[0] = length as u8;
    out[2..6].copy_from_slice(&sector.to_le_bytes());
    out[10..14].copy_from_slice(&size.to_le_bytes());
    out[25] = flags;
    out[32] = name.len() as u8;
    out[33..33 + name.len()].copy_from_slice(name);
    out
}

fn wide(name: &str) -> Vec<u8> {
    name.encode_utf16().flat_map(u16::to_be_bytes).collect()
}

fn descriptor(kind: u8, root: u32) -> Vec<u8> {
    let mut out = vec![0u8; S];
    out[0] = kind;
    out[1..6].copy_from_slice(b"CD001");
    out[40..72].fill(b' ');
    out[40..47].copy_from_slice(b"MY_DISC");
    if kind == 2 {
        out[40..72].copy_from_slice(&wide("My disc         "));
        out[88..91].copy_from_slice(b"%/E");
    }
    out[156..190].copy_from_slice(&record(&[0], root, S as u32, 2));
    out
}

fn sector(records: &[Vec<u8>]) -> Vec<u8> {
    let mut out = records.concat();
    out.resize(S, 0);
    out
}

/// A disc with `DATA/A.BIN` ("hello") and `B.TXT`, and long names on the Joliet side when `joliet`.
fn disc(joliet: bool) -> Vec<u8> {
    let mut sectors = vec![vec![0u8; S]; 16];
    sectors.push(descriptor(1, 20));
    sectors.push(if joliet { descriptor(2, 22) } else { descriptor(255, 0) });
    sectors.push(descriptor(255, 0));
    sectors.push(vec![0; S]);
    let folder = |name: Vec<u8>, at| record(&name, at, S as u32, 2);
    let dots = [record(&[0], 20, S as u32, 2), record(&[1], 20, S as u32, 2)].concat();
    sectors.push(sector(&[dots.clone(), folder(b"DATA".to_vec(), 21), record(b"B.TXT;1", 24, 3, 0)]));
    sectors.push(sector(&[dots, record(b"A.BIN;1", 25, 5, 0)]));
    sectors.push(sector(&[folder(wide("Data files"), 23), record(&wide("Read me.txt;1"), 24, 3, 0)]));
    sectors.push(sector(&[record(&wide("A long name.bin;1"), 25, 5, 0)]));
    sectors.push(sector(&[b"abc".to_vec()]));
    sectors.push(sector(&[b"hello".to_vec()]));
    sectors.concat()
}

fn saved(name: &str, bytes: &[u8]) -> PathBuf {
    let path = std::env::temp_dir().join(format!("disc-image-{name}-{}.iso", std::process::id()));
    std::fs::write(&path, bytes).unwrap();
    path
}

fn paths(image: &Image) -> Vec<&str> {
    image.files().iter().map(|entry| entry.path.as_str()).collect()
}

#[test]
fn the_files_of_a_plain_disc_are_listed_and_read() {
    let path = saved("plain", &disc(false));
    let image = Image::open(&path).unwrap();
    assert_eq!(image.volume(), "MY_DISC");
    assert_eq!(paths(&image), ["B.TXT", "DATA/A.BIN"]);
    let mut file = image.read(&image.files()[1]).unwrap();
    let mut text = String::new();
    file.read_to_string(&mut text).unwrap();
    assert_eq!(text, "hello", "the file ends where the disc says, not at the end of the sector");
    file.seek(SeekFrom::End(-2)).unwrap();
    text.clear();
    file.read_to_string(&mut text).unwrap();
    assert_eq!(text, "lo");
    std::fs::remove_file(path).unwrap();
}

#[test]
fn the_long_names_are_used_when_the_disc_has_them() {
    let path = saved("joliet", &disc(true));
    let image = Image::open(&path).unwrap();
    assert_eq!(paths(&image), ["Data files/A long name.bin", "Read me.txt"]);
    assert_eq!(image.volume(), "My disc");
    std::fs::remove_file(path).unwrap();
}

#[test]
fn a_cut_short_image_and_other_files_are_refused() {
    let mut cut = disc(false);
    cut.truncate(25 * S);
    let path = saved("cut", &cut);
    assert!(matches!(Image::open(&path), Err(DiscError::Damaged(_))));
    std::fs::write(&path, b"just some text").unwrap();
    assert!(matches!(Image::open(&path), Err(DiscError::NotADisc)));
    let mut raw = vec![255u8; 4096];
    (raw[0], raw[11]) = (0, 0);
    std::fs::write(&path, raw).unwrap();
    assert!(matches!(Image::open(&path), Err(DiscError::RawSectors)));
    std::fs::remove_file(path).unwrap();
}

#[test]
fn a_folder_that_holds_itself_is_read_once_and_a_name_cannot_lead_out() {
    let mut bytes = disc(false);
    let table = sector(&[
        record(b"LOOP", 20, S as u32, 2),
        record(b"..\\EVIL.TXT;1", 24, 3, 0),
        record(b"C:EVIL;1", 24, 3, 0),
        record(b"OK.TXT;1", 24, 3, 0),
    ]);
    bytes[20 * S..21 * S].copy_from_slice(&table);
    let path = saved("loop", &bytes);
    assert_eq!(paths(&Image::open(&path).unwrap()), ["OK.TXT"]);
    std::fs::remove_file(path).unwrap();
}
