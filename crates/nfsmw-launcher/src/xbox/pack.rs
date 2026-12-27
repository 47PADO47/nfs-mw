//! Replace selected streaming records while keeping the PC material and the rest of the pack.

use anyhow::{Context, Result, ensure};
use blackbox_chunk::{Chunk, ids};
use rayon::prelude::*;
use std::collections::BTreeMap;

use super::{Part, pixels, usa};
use crate::job::Progress;

const TRAILER: usize = 124 + 32;
const MAX_RECORD: usize = 8 << 20;

struct Record<'a> {
    key: u32,
    bytes: &'a [u8],
    size: usize,
}

fn word(bytes: &[u8], at: usize) -> u32 {
    u32::from_le_bytes(bytes[at..at + 4].try_into().expect("fixed record field"))
}

fn put(bytes: &mut [u8], at: usize, value: usize) {
    bytes[at..at + 4].copy_from_slice(&(value as u32).to_le_bytes());
}

struct Pack<'a> {
    root: Chunk<'a>,
    table: Chunk<'a>,
    records: Vec<Record<'a>>,
}

impl<'a> Pack<'a> {
    fn parse(data: &'a [u8]) -> Result<Self> {
        let root = blackbox_chunk::chunks(data).next().context("Empty pack")??;
        ensure!(root.id == ids::TEXTURE_PACK && root.end() == data.len(), "Expected one texture pack");
        let info = root.child(ids::TEXTURE_PACK_INFO).context("Missing texture info")?;
        let header = info.child(ids::TEXTURE_PACK_INFO_HEADER).context("Missing texture header")?;
        ensure!(header.payload.starts_with(&5u32.to_le_bytes()), "Expected a version 5 pack");
        let table = info.child(ids::TEXTURE_PACK_INFO_ENTRIES).context("Expected streamed texture records")?;
        let (rows, tail) = table.payload.as_chunks::<24>();
        ensure!(tail.is_empty() && (1..=512).contains(&rows.len()), "Unexpected texture table size");
        let mut records = Vec::with_capacity(rows.len());
        let mut keys = std::collections::HashSet::new();
        for row in rows {
            let key = word(row, 0);
            let start = word(row, 4) as usize;
            let len = word(row, 8) as usize;
            let size = word(row, 12) as usize;
            let bytes =
                data.get(start..start.checked_add(len).context("Texture overflow")?).context("Truncated texture")?;
            ensure!(
                keys.insert(key) && bytes.len() >= 16 && (TRAILER..=MAX_RECORD).contains(&size),
                "Bad texture entry"
            );
            records.push(Record { key, bytes, size });
        }
        Ok(Self { root, table, records })
    }
}

fn unpack(record: &Record<'_>) -> Result<(Vec<u8>, [u8; TRAILER])> {
    let bytes = record.bytes;
    ensure!(
        matches!(&bytes[..4], b"JDLZ" | b"HUFF" | b"RAWW") && word(bytes, 8) as usize == record.size,
        "Invalid texture compression header"
    );
    let mut raw = ea_compress::unwrap(bytes)?.into_owned();
    ensure!(raw.len() == record.size, "Wrong decoded size");
    let trailer = *raw.last_chunk::<TRAILER>().context("No material")?;
    ensure!(word(&trailer, 36) == record.key, "Texture identity mismatch");
    raw.truncate(raw.len() - TRAILER);
    Ok((raw, trailer))
}

fn convert(old: &Record<'_>, new: &Record<'_>) -> Result<(Vec<u8>, usize)> {
    let (_, mut material) = unpack(old)?;
    let (source, layout) = unpack(new)?;
    let mut pixels = pixels::argb(source, &layout)?;
    material[56..79].copy_from_slice(&layout[56..79]);
    put(&mut material, 56, pixels.len());
    put(&mut material, 60, 0);
    put(&mut material, 144, 21);
    pixels.extend(material);
    let blob = blackbox_tpk::compress_record(&pixels);
    ensure!(ea_compress::jdlz_decompress(&blob)? == pixels, "Texture did not round-trip");
    Ok((blob, pixels.len()))
}

pub fn rebuild(pc: &[u8], xbox: &[u8], part: Part, progress: &Progress) -> Result<Vec<u8>> {
    let old = Pack::parse(pc).context("Use an unmodified PC texture pack")?;
    let new = Pack::parse(xbox)?;
    let data = old.root.child(ids::TEXTURE_PACK_DATA).context("Missing texture data")?;
    let array = data.child(ids::TEXTURE_PACK_DATA_ARRAY).context("Missing PC texture array")?;
    ensure!(array.end() == pc.len() && old.table.end() <= array.offset, "Unexpected PC pack layout");
    let by_key: BTreeMap<_, _> = new.records.iter().map(|r| (r.key, r)).collect();
    let selected = |key| part == Part::Vinyls || usa::SKY.contains(&key);
    let count = old.records.iter().filter(|r| selected(r.key)).count();
    let expected = match part {
        Part::Vinyls => by_key.len(),
        Part::World => usa::SKY.len(),
        Part::Movies => anyhow::bail!("Movies have no texture pack"),
    };
    ensure!(count == expected, "The PC textures differ. Choose an unmodified copy of the PC game.");
    let records = old
        .records
        .par_iter()
        .map(|r| -> Result<_> {
            super::running(progress)?;
            if !selected(r.key) {
                return Ok((r.bytes.to_vec(), r.size));
            }
            let source = by_key.get(&r.key).context("The PC and Xbox texture IDs differ")?;
            let result = convert(r, source).with_context(|| format!("Texture {:08X}", r.key))?;
            progress.add(1);
            Ok(result)
        })
        .collect::<Result<Vec<_>>>()?;
    let mut out = pc[..array.payload_offset()].to_vec();
    for (i, (bytes, size)) in records.into_iter().enumerate() {
        let start = out.len().next_multiple_of(128);
        let row = old.table.payload_offset() + i * 24;
        put(&mut out, row + 4, start);
        put(&mut out, row + 8, bytes.len());
        put(&mut out, row + 12, size);
        out.resize(start, 0);
        out.extend(bytes);
    }
    let end = out.len().next_multiple_of(2048);
    out.resize(end, 0);
    for chunk in [array, data, old.root] {
        put(&mut out, chunk.offset + 4, end - chunk.payload_offset());
    }
    let check = Pack::parse(&out)?;
    ensure!(check.records.iter().zip(&old.records).all(|(a, b)| a.key == b.key), "Rebuilt texture table differs");
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use blackbox_tpk::{PixelFormat, TextureSource, read_texture_packs, write_tpk};

    #[test]
    fn xbox_record_round_trip_preserves_pc_identity_and_material() -> Result<()> {
        let mut source = TextureSource::new("stripe", 4, 4, PixelFormat::Argb8888, 1, vec![0; 64]);
        source.alpha_sorting = true;
        source.alpha_blend = 7;
        let key = source.hash();
        let pc = write_tpk("car", &[source])?;
        let old = Pack::parse(&pc)?;
        let (_, mut meta) = unpack(&old.records[0])?;
        put(&mut meta, 68, 0x0400_0400);
        put(&mut meta, 144, 0x1828_0086);
        put(&mut meta, 56, 4 * 1024 * 1024);
        put(&mut meta, 64, 4 * 1024 * 1024);
        meta[85] = 0;
        let mut raw = [1, 2, 3, 4].repeat(1024 * 1024);
        raw.extend(meta);
        let mut xbox = pc.clone();
        let blob = blackbox_tpk::compress_record(&raw);
        let pos = old.table.payload_offset();
        let start = word(&pc, pos + 4) as usize;
        xbox.truncate(start);
        xbox.extend(&blob);
        put(&mut xbox, pos + 8, blob.len());
        put(&mut xbox, pos + 12, raw.len());
        let data = old.root.child(ids::TEXTURE_PACK_DATA).unwrap();
        let array = data.child(ids::TEXTURE_PACK_DATA_ARRAY).unwrap();
        for chunk in [array, data, old.root] {
            let len = xbox.len() - chunk.payload_offset();
            put(&mut xbox, chunk.offset + 4, len);
        }
        let rebuilt = rebuild(&pc, &xbox, Part::Vinyls, &Progress::default())?;
        let packs = read_texture_packs(&rebuilt)?;
        let result = &packs[0].textures[0];
        assert_eq!((result.name_hash, result.width, result.height), (key, 1024, 1024));
        assert!(result.alpha_sorting);
        assert_eq!(result.alpha_blend, 7);
        assert_eq!(result.format, PixelFormat::Argb8888);
        assert_eq!(result.data, [4, 3, 2, 1].repeat(1024 * 1024));
        put(&mut xbox, pos + 4, usize::MAX);
        assert!(Pack::parse(&xbox).is_err());
        Ok(())
    }
}
