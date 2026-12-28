//! Reading one `TextureInfo` + platform record pair into a [`Texture`].

use crate::layout::PackLayout;
use crate::reader::TextureShape;
use crate::{AlphaUsage, PixelFormat, Texture, mip_level_size};

/// A `TextureInfo` record viewed through a version's layout.
#[derive(Clone, Copy)]
pub(crate) struct InfoRecord<'a> {
    pub raw: &'a [u8],
    pub layout: &'static PackLayout,
}

impl InfoRecord<'_> {
    fn u32(&self, o: usize) -> u32 {
        u32::from_le_bytes(self.raw[o..o + 4].try_into().unwrap())
    }

    fn u16(&self, o: usize) -> u16 {
        u16::from_le_bytes([self.raw[o], self.raw[o + 1]])
    }

    pub fn name(&self) -> String {
        let field = &self.layout.info.name;
        let n = &self.raw[field.start..field.end.min(self.raw.len())];
        let len = n.iter().position(|&b| b == 0).unwrap_or(n.len());
        String::from_utf8_lossy(&n[..len]).into_owned()
    }

    pub fn name_hash(&self) -> u32 {
        self.u32(self.layout.info.name_hash)
    }

    pub fn image_placement(&self) -> usize {
        self.u32(self.layout.info.image_placement) as usize
    }

    pub fn palette_placement(&self) -> usize {
        self.u32(self.layout.info.palette_placement) as usize
    }

    pub fn image_size(&self) -> usize {
        self.u32(self.layout.info.image_size) as usize
    }

    pub fn palette_size(&self) -> usize {
        self.u32(self.layout.info.palette_size) as usize
    }

    /// What the texture is: this record and its platform record, with as many levels as `len` bytes of pixels hold.
    pub fn shape<'n>(&self, name: &'n str, plat: &[u8], len: usize) -> TextureShape<'n> {
        let l = &self.layout.info;
        let fo = self.layout.plat_format;
        let format = PixelFormat::from_d3d(u32::from_le_bytes(plat[fo..fo + 4].try_into().unwrap()));
        let width = u32::from(self.u16(l.width));
        let height = u32::from(self.u16(l.height));
        let declared_mips = u32::from(self.raw[l.mip_levels]).max(1);
        // Never trust the mip count past the data we actually have.
        let mut mip_levels = 0;
        let mut used = 0;
        while mip_levels < declared_mips {
            let size = mip_level_size(format, width, height, mip_levels);
            if size == 0 || used + size > len {
                break;
            }
            used += size;
            mip_levels += 1;
        }
        TextureShape { name, name_hash: self.name_hash(), format, width, height, mip_levels: mip_levels.max(1) }
    }

    /// Build the texture from this record, its platform record and its pixels.
    pub fn build(&self, plat: &[u8], data: Vec<u8>, palette: Vec<u8>) -> Texture {
        let name = self.name();
        self.build_from(&self.shape(&name, plat, data.len()), 0, data, palette)
    }

    /// Build the texture from this record, its shape and its pixels from level `first` on.
    pub fn build_from(&self, shape: &TextureShape<'_>, first: u32, data: Vec<u8>, palette: Vec<u8>) -> Texture {
        let l = &self.layout.info;
        let side = |full: u32| if first == 0 { full } else { (full >> first).max(1) };
        Texture {
            name: shape.name.to_owned(),
            name_hash: shape.name_hash,
            width: side(shape.width),
            height: side(shape.height),
            mip_levels: shape.mip_levels - first,
            format: shape.format,
            compression_type: self.raw[l.compression_type],
            alpha_usage: AlphaUsage::from(self.raw[l.alpha_usage]),
            alpha_sorting: self.raw[l.alpha_sorting] != 0,
            alpha_blend: self.raw[l.alpha_blend],
            flags: self.raw[l.flags],
            tilable_uv: self.raw[l.tilable_uv],
            data,
            palette,
        }
    }
}
