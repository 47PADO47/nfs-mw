//! Data packed as blocks that each have a wrapper of their own, as Carbon packs its streamed textures.

use crate::{Error, Result, unwrap};

/// The first word of every block.
pub const BLOCK_MAGIC: u32 = 0x5544_1122;
const HEADER_LEN: usize = 24;
const KIND: &str = "block";
/// More than any of these games' files, to refuse sizes that cannot be true.
const MOST: usize = 1 << 28;

struct Block<'a> {
    offset: usize,
    size: usize,
    wrapped: &'a [u8],
}

/// Joins the unpacked blocks. They may be in any order: each says where in the whole it belongs.
pub(crate) fn join(data: &[u8]) -> Result<Vec<u8>> {
    let blocks = read(data)?;
    let len = blocks.iter().map(|block| block.offset.saturating_add(block.size)).max().unwrap_or(0);
    if len > MOST {
        return Err(bad(format!("{len} bytes in all")));
    }
    let mut out = vec![0; len];
    for Block { offset, size, wrapped } in blocks {
        let bytes = unwrap(wrapped)?;
        // What is stored without a wrapper may be followed by padding.
        let bytes = bytes.get(..size).ok_or_else(|| bad(format!("{} bytes unpacked, not {size}", bytes.len())))?;
        out[offset..offset + size].copy_from_slice(bytes);
    }
    Ok(out)
}

fn read(mut data: &[u8]) -> Result<Vec<Block<'_>>> {
    let mut blocks = Vec::new();
    while let Some(header) = data.first_chunk::<HEADER_LEN>() {
        let word = |i: usize| u32::from_le_bytes([header[i], header[i + 1], header[i + 2], header[i + 3]]);
        if word(0) != BLOCK_MAGIC {
            break;
        }
        let packed = word(8) as usize;
        let wrapped = data.get(HEADER_LEN..packed).ok_or(Error::Truncated(KIND))?;
        // A block holds no blocks.
        if wrapped.starts_with(&BLOCK_MAGIC.to_le_bytes()) {
            return Err(bad("a block inside a block".into()));
        }
        blocks.push(Block { offset: word(12) as usize, size: word(4) as usize, wrapped });
        data = &data[packed..];
    }
    if blocks.is_empty() {
        return Err(Error::Truncated(KIND));
    }
    Ok(blocks)
}

fn bad(detail: String) -> Error {
    Error::BadHeader { kind: KIND, detail }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn block(offset: u32, bytes: &[u8]) -> Vec<u8> {
        let size = bytes.len() as u32;
        let stored = [*b"RAWW", [1, 0x10, 0, 0], size.to_le_bytes(), (size + 16).to_le_bytes()].concat();
        let words = [BLOCK_MAGIC, size, size + 40, offset, 0, 0].map(u32::to_le_bytes).concat();
        [&words, &stored, bytes].concat()
    }

    #[test]
    fn blocks_join_by_their_offsets() {
        let data = [block(3, b"def"), block(0, b"abc")].concat();
        assert_eq!(&*unwrap(&data).unwrap(), b"abcdef");
    }

    #[test]
    fn a_block_past_the_end_or_inside_another_is_an_error() {
        let whole = block(0, b"abc");
        assert_eq!(unwrap(&whole[..whole.len() - 1]), Err(Error::Truncated(KIND)));
        assert_eq!(unwrap(&whole[..10]), Err(Error::Truncated(KIND)));
        let mut inside = block(0, &[0; 24]);
        inside.splice(HEADER_LEN.., whole);
        let len = inside.len() as u32;
        inside[8..12].copy_from_slice(&len.to_le_bytes());
        assert!(matches!(unwrap(&inside), Err(Error::BadHeader { .. })));
    }

    #[test]
    fn sizes_that_cannot_be_true_are_refused() {
        assert!(matches!(unwrap(&block(u32::MAX - 3, b"abc")), Err(Error::BadHeader { .. })));
    }
}
