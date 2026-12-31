//! The collision grid (`CDat/CGrd` and `CDat/CGcn` in the `0x3B800` world map tree): a regular
//! xz grid whose cells list the instances and road segments that touch them.
//! Spec: `docs/formats/collision.md` ("The collision grid").

use blackbox_chunk::{Chunk, ids};

use crate::bytes::{Reader, malformed};
use crate::carp::{Carp, tag4};
use crate::math::Vec3;
use crate::{Error, Result};

const PACK_ALIGN: usize = 16;
const GRID_HEADER_LEN: usize = 0x24;
const NODE_HEADER_LEN: usize = 0x14;

/// A reference to an instance: the section of its pack and its index inside it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct InstanceRef(pub u32);

impl InstanceRef {
    pub fn new(section: u16, index: u16) -> Self {
        Self(u32::from(section) << 16 | u32::from(index))
    }

    pub fn section(self) -> u32 {
        self.0 >> 16
    }

    pub fn index(self) -> usize {
        (self.0 & 0xFFFF) as usize
    }
}

/// One non-empty grid cell.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct GridNode {
    /// `row * cols + col`.
    pub index: u16,
    pub instances: Vec<InstanceRef>,
    pub triggers: Vec<u32>,
    pub objects: Vec<u32>,
    /// Indices into the road network's segment table.
    pub road_segments: Vec<u32>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Grid {
    /// World position of the grid's minimum corner (only x and z matter).
    pub min: Vec3,
    /// Cell edge length in metres.
    pub edge: f32,
    pub rows: u32,
    pub cols: u32,
    nodes: Vec<Option<GridNode>>,
    /// Fixed world objects registered from the metadata, independent of streamed packs.
    pub track_boxes: Vec<crate::TrackBox>,
}

impl Grid {
    /// Parses the payload of a `0x3B800` chunk (as returned by `Chunk::aligned_payload(16)`).
    pub fn parse(payload: &[u8]) -> Result<Self> {
        let root = Carp::new(payload).root()?;
        let cdat = root.group(tag4(b"CDat"))?.ok_or(Error::Missing("CDat group"))?;
        let head = cdat.require(tag4(b"CGrd"), "CGrd record")?;
        if head.data.len() < GRID_HEADER_LEN {
            return Err(malformed("collision grid", format!("{} bytes of header", head.data.len())));
        }
        let h = Reader::new(head.data, "collision grid header");
        let (rows, cols) = (h.u32(0x18)?, h.u32(0x1C)?);
        let cells = rows
            .checked_mul(cols)
            .filter(|&n| n <= 1 << 20)
            .ok_or_else(|| malformed("collision grid", format!("{rows} x {cols} cells")))?;
        let mut grid = Self {
            min: h.vec3(0)?,
            edge: h.f32(0x10)?,
            rows,
            cols,
            track_boxes: Vec::new(),
            nodes: vec![None; cells as usize],
        };

        if let Some(rec) = cdat.record(tag4(b"CGcn"))? {
            let r = Reader::new(rec.data, "collision grid nodes");
            let mut at = 0;
            for _ in 0..rec.count {
                let index = r.u16(at + 4)?;
                let counts = r.slice(at + 8, 4)?;
                let offsets = [r.u16(at + 12)?, r.u16(at + 14)?, r.u16(at + 16)?, r.u16(at + 18)?];
                let total: usize = counts.iter().map(|&c| usize::from(c)).sum();
                let mut node = GridNode { index, ..GridNode::default() };
                for (kind, (&n, &off)) in counts.iter().zip(&offsets).enumerate() {
                    let values = (0..usize::from(n))
                        .map(|i| r.u32(at + NODE_HEADER_LEN + usize::from(off) + i * 4))
                        .collect::<Result<Vec<_>>>()?;
                    match kind {
                        0 => node.instances = values.into_iter().map(InstanceRef).collect(),
                        1 => node.triggers = values,
                        2 => node.objects = values,
                        _ => node.road_segments = values,
                    }
                }
                let slot = grid
                    .nodes
                    .get_mut(usize::from(index))
                    .ok_or_else(|| malformed("collision grid", format!("node {index} outside {rows} x {cols}")))?;
                *slot = Some(node);
                at += NODE_HEADER_LEN + total * 4;
            }
        }
        Ok(grid)
    }

    /// An empty grid for a world whose packs come and go (`docs/specs/second-world.md`): `rows` by `cols` cells of `edge`
    /// metres from `min` (x and z). Fill it with [`Grid::add`] and empty it of a pack with [`Grid::remove_section`].
    pub fn empty(min: [f32; 2], edge: f32, rows: u32, cols: u32) -> Self {
        let cells = (rows as usize * cols as usize).min(1 << 20);
        Self { min: [min[0], 0.0, min[1]], edge, rows, cols, track_boxes: Vec::new(), nodes: vec![None; cells] }
    }

    /// The same grid with whole cells added on every side until it covers the xz box `low`-`high`; what it lists stays where
    /// it is in the world. `None` when that takes more cells than an index can number.
    pub fn grown(&self, low: [f32; 2], high: [f32; 2]) -> Option<Self> {
        let before = |min: f32, low: f32| ((min - low) / self.edge).ceil().max(0.0) as u32;
        let after = |min: f32, cells: u32, high: f32| {
            ((high - (min + cells as f32 * self.edge)) / self.edge).ceil().max(0.0) as u32
        };
        let (left, down) = (before(self.min[0], low[0]), before(self.min[2], low[1]));
        let cols = left + self.cols + after(self.min[0], self.cols, high[0]);
        let rows = down + self.rows + after(self.min[2], self.rows, high[1]);
        if u64::from(rows) * u64::from(cols) > 1 << 16 {
            return None;
        }
        let min = [self.min[0] - left as f32 * self.edge, self.min[2] - down as f32 * self.edge];
        let mut grid = Self::empty(min, self.edge, rows, cols);
        grid.track_boxes.clone_from(&self.track_boxes);
        for node in self.nodes.iter().flatten() {
            let (row, col) = (u32::from(node.index) / self.cols, u32::from(node.index) % self.cols);
            let at = grid.node_index(row + down, col + left);
            grid.nodes[at] = Some(GridNode { index: at as u16, ..node.clone() });
        }
        Some(grid)
    }

    /// Lists `reference` in every cell the xz box `low`-`high` touches. A box outside the grid is listed in the cells nearest
    /// to it (the cells clamp, as a query's do).
    pub fn add(&mut self, reference: InstanceRef, low: [f32; 2], high: [f32; 2]) {
        let (r0, c0) = self.cell_of(low[0], low[1]);
        let (r1, c1) = self.cell_of(high[0], high[1]);
        for row in r0..=r1 {
            for col in c0..=c1 {
                let at = self.node_index(row, col);
                let Some(slot) = self.nodes.get_mut(at) else { continue };
                let node = slot.get_or_insert_with(|| GridNode { index: at as u16, ..GridNode::default() });
                if !node.instances.contains(&reference) {
                    node.instances.push(reference);
                }
            }
        }
    }

    /// Takes every reference to the instances of `section` out of the grid; a cell left empty is dropped.
    pub fn remove_section(&mut self, section: u32) {
        for slot in &mut self.nodes {
            let Some(node) = slot else { continue };
            node.instances.retain(|reference| reference.section() != section);
            if node.instances.is_empty()
                && node.triggers.is_empty()
                && node.objects.is_empty()
                && node.road_segments.is_empty()
            {
                *slot = None;
            }
        }
    }

    /// Parses a `0x3B800` chunk.
    pub fn from_chunk(chunk: &Chunk<'_>) -> Result<Self> {
        Self::parse(chunk.aligned_payload(PACK_ALIGN))
    }

    /// The grid in `data` (the world metadata file), if it has one.
    pub fn read(data: &[u8]) -> Result<Option<Self>> {
        let Some(chunk) = blackbox_chunk::find(data, ids::CARP_WGRID) else { return Ok(None) };
        let mut grid = Self::from_chunk(&chunk)?;
        for chunk in blackbox_chunk::find_all(data, ids::TRACK_OBB) {
            grid.track_boxes.extend(crate::TrackBox::parse(chunk.aligned_payload(PACK_ALIGN))?);
        }
        Ok(Some(grid))
    }

    pub fn node(&self, index: usize) -> Option<&GridNode> {
        self.nodes.get(index)?.as_ref()
    }

    /// Cell `(row, col)` of a world point, clamped to the grid.
    pub fn cell_of(&self, x: f32, z: f32) -> (u32, u32) {
        let clamp = |v: f32, n: u32| (v.floor().max(0.0) as u32).min(n.saturating_sub(1));
        let inv = 1.0 / self.edge;
        (clamp((z - self.min[2]) * inv, self.rows), clamp((x - self.min[0]) * inv, self.cols))
    }

    pub fn node_index(&self, row: u32, col: u32) -> usize {
        (row * self.cols + col) as usize
    }

    /// Non-empty cells whose square touches the xz projection of the segment `a`-`b`.
    pub fn nodes_along(&self, a: Vec3, b: Vec3) -> Vec<&GridNode> {
        let mut out = Vec::new();
        self.for_each_node_along(a, b, |node| out.push(node));
        out
    }

    /// Calls `visit` for each cell [`Self::nodes_along`] lists, in the same order, without collecting them.
    pub(crate) fn for_each_node_along<'a>(&'a self, a: Vec3, b: Vec3, mut visit: impl FnMut(&'a GridNode)) {
        let (r0, c0) = self.cell_of(a[0].min(b[0]), a[2].min(b[2]));
        let (r1, c1) = self.cell_of(a[0].max(b[0]), a[2].max(b[2]));
        for row in r0..=r1 {
            for col in c0..=c1 {
                let Some(node) = self.node(self.node_index(row, col)) else { continue };
                if self.segment_touches(a, b, row, col) {
                    visit(node);
                }
            }
        }
    }

    /// Distinct instance references in the cells along the segment.
    pub fn instances_along(&self, a: Vec3, b: Vec3) -> Vec<InstanceRef> {
        let mut refs = Vec::new();
        self.instances_along_into(a, b, &mut refs);
        refs
    }

    /// [`Self::instances_along`] written into `out` (cleared first). A buffer kept across casts stops
    /// allocating once it has grown to the largest candidate set.
    pub(crate) fn instances_along_into(&self, a: Vec3, b: Vec3, out: &mut Vec<InstanceRef>) {
        out.clear();
        self.for_each_node_along(a, b, |node| out.extend_from_slice(&node.instances));
        out.sort_unstable();
        out.dedup();
    }

    /// Slab test of the segment against the cell square (xz).
    pub(crate) fn segment_touches(&self, a: Vec3, b: Vec3, row: u32, col: u32) -> bool {
        let lo = [self.min[0] + col as f32 * self.edge, self.min[2] + row as f32 * self.edge];
        let hi = [lo[0] + self.edge, lo[1] + self.edge];
        let (mut t0, mut t1) = (0.0f32, 1.0f32);
        for (p, d, l, h) in [(a[0], b[0] - a[0], lo[0], hi[0]), (a[2], b[2] - a[2], lo[1], hi[1])] {
            if d.abs() < 1e-9 {
                if p < l || p > h {
                    return false;
                }
            } else {
                let (ta, tb) = ((l - p) / d, (h - p) / d);
                t0 = t0.max(ta.min(tb));
                t1 = t1.min(ta.max(tb));
                if t0 > t1 {
                    return false;
                }
            }
        }
        true
    }
}
