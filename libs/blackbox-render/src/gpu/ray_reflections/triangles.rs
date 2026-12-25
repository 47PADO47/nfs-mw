//! The triangles of a mesh as they wait in memory for the arena: `u16` corners where they fit, and the hit flags once
//! per run of triangles that share them.
//!
//! Most meshes of a world are never near enough for a ray, so this copy is far larger than what the arena holds.

pub(super) struct Triangles {
    corners: Corners,
    /// How many triangles in a row have the same flags, and those flags.
    runs: Box<[(u32, u32)]>,
}

enum Corners {
    Short(Box<[[u16; 3]]>),
    Long(Box<[[u32; 3]]>),
}

impl Triangles {
    /// Keep `triangles`: three corners below `vertices`, and flags.
    pub fn new(triangles: &[[u32; 4]], vertices: usize) -> Self {
        let runs = triangles.chunk_by(|a, b| a[3] == b[3]).map(|run| (run.len() as u32, run[0][3])).collect();
        let corners = match vertices <= 1 << 16 {
            true => Corners::Short(triangles.iter().map(|&[a, b, c, _]| [a as u16, b as u16, c as u16]).collect()),
            false => Corners::Long(triangles.iter().map(|&[a, b, c, _]| [a, b, c]).collect()),
        };
        Self { corners, runs }
    }

    pub fn len(&self) -> usize {
        match &self.corners {
            Corners::Short(corners) => corners.len(),
            Corners::Long(corners) => corners.len(),
        }
    }

    pub fn corners(&self) -> impl Iterator<Item = [u32; 3]> + '_ {
        (0..self.len()).map(|at| match &self.corners {
            Corners::Short(corners) => corners[at].map(u32::from),
            Corners::Long(corners) => corners[at],
        })
    }

    /// The flags of every triangle, in the order of [`Self::corners`].
    pub fn flags(&self) -> impl Iterator<Item = u32> + '_ {
        self.runs.iter().flat_map(|&(count, flags)| std::iter::repeat_n(flags, count as usize))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn back(kept: &Triangles) -> Vec<[u32; 4]> {
        kept.corners().zip(kept.flags()).map(|([a, b, c], flags)| [a, b, c, flags]).collect()
    }

    #[test]
    fn triangles_come_back_as_they_were() {
        let triangles = [[0, 1, 65_535, 7], [2, 1, 0, 7], [3, 4, 5, 9], [5, 4, 3, 7]];
        let kept = Triangles::new(&triangles, 1 << 16);
        assert!(matches!(kept.corners, Corners::Short(_)));
        assert_eq!((kept.len(), kept.runs.len()), (4, 3));
        assert_eq!(back(&kept), triangles);
    }

    #[test]
    fn a_corner_past_sixteen_bits_keeps_its_vertex() {
        let triangles = [[0, 1, 65_536, 7]];
        assert_eq!(back(&Triangles::new(&triangles, (1 << 16) + 1)), triangles);
    }
}
