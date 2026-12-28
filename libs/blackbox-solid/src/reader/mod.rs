//! Walking `GeometryPack`s and reading each `SolidPack`.

mod mesh;
mod skin;
mod solid;

use blackbox_chunk::{Chunk, ids};

use crate::layout::SolidLayout;
use crate::{Error, Result, Solid};

pub use solid::read_solid;

/// Every solid in every `GeometryPack` of `data`, then every solid that stands on its own at the top level of the file.
///
/// Some community-built cars (the install's `CORVETTE`, `COBALTSS`, `TT`, `BMWM3`) keep only the mesh tables in their
/// `GeometryPack` and store each `SolidPack` after it, as a sibling. Fails on the first solid that does not parse; see
/// [`read_solids_lossy`] to keep the rest.
pub fn read_solids(data: &[u8]) -> Result<Vec<Solid>> {
    read_solids_filtered(data, |_| true)
}

/// Like [`read_solids`], but reject models by their header name hash before decoding mesh data.
/// Chunk structure and solid headers are still validated. Rejected mesh data is not parsed.
pub fn read_solids_filtered(data: &[u8], keep: impl Fn(u32) -> bool) -> Result<Vec<Solid>> {
    let (solids, mut failed) = read_filtered(data, None, &keep)?;
    match failed.is_empty() {
        true => Ok(solids),
        false => Err(failed.swap_remove(0)),
    }
}

/// Like [`read_solids`], but a solid that does not parse is left out and its error returned beside the solids that did.
/// Add-on cars can carry a few broken solids (the install's `CORVETTE` has 8 aftermarket hoods with a vertex buffer that
/// fits no vertex count); the rest of the car is still good. A file whose chunks cannot be walked is still an error.
pub fn read_solids_lossy(data: &[u8]) -> Result<(Vec<Solid>, Vec<Error>)> {
    read_filtered(data, None, &|_| true)
}

/// Every solid of `data`, which is known to be in `layout`: for a game whose solids carry another game's version byte
/// ([`crate::layout::CARBON`]).
pub fn read_solids_as(data: &[u8], layout: &'static SolidLayout) -> Result<Vec<Solid>> {
    let (solids, mut failed) = read_filtered(data, Some(layout), &|_| true)?;
    match failed.is_empty() {
        true => Ok(solids),
        false => Err(failed.swap_remove(0)),
    }
}

fn read_filtered(
    data: &[u8],
    layout: Option<&'static SolidLayout>,
    keep: &impl Fn(u32) -> bool,
) -> Result<(Vec<Solid>, Vec<Error>)> {
    let mut found = Found { layout, ..Found::default() };
    for pack in blackbox_chunk::find_all(data, ids::GEOMETRY_PACK) {
        for child in pack.children() {
            read_member(child?, &mut found, keep)?;
        }
    }
    for top in blackbox_chunk::chunks(data) {
        read_member(top?, &mut found, keep)?;
    }
    Ok((found.solids, found.failed))
}

#[derive(Default)]
struct Found {
    /// The layout of every solid, when the caller gave one.
    layout: Option<&'static SolidLayout>,
    solids: Vec<Solid>,
    failed: Vec<Error>,
}

impl Found {
    fn read(&mut self, pack: Chunk<'_>, keep: &impl Fn(u32) -> bool) {
        match solid::name_hash(pack).map(keep) {
            Ok(true) => self.push(solid::read_solid_as(pack, self.layout)),
            Ok(false) => (),
            Err(error) => self.failed.push(error),
        }
    }

    fn push(&mut self, solid: Result<Solid>) {
        match solid {
            Ok(solid) => self.solids.push(solid),
            Err(e) => self.failed.push(e),
        }
    }
}

/// A `SolidPack`, or a bare JDLZ blob that holds some, when `member` is one of them.
fn read_member(member: Chunk<'_>, out: &mut Found, keep: &impl Fn(u32) -> bool) -> Result<()> {
    if member.id == ids::SOLID_PACK {
        out.read(member, keep);
        return Ok(());
    }
    if member.is_bare_jdlz() {
        // A compressed SolidPack (community-built add-on cars). Offsets inside are blob-relative.
        let inflated = ea_compress::jdlz_decompress(member.payload)?;
        for inner in blackbox_chunk::chunks(&inflated) {
            let inner = inner?;
            if inner.id == ids::SOLID_PACK {
                out.read(inner, keep);
            }
        }
    }
    Ok(())
}
