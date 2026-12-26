//! Joining the road network of a second map to the first: cut it to the part that is wanted, move it, append it.

use std::collections::HashMap;

use glam::Vec3;

use crate::error::malformed;
use crate::{Result, RoadNetwork, RoadSegment};

impl RoadNetwork {
    /// The network of the nodes `keep` accepts (by position) and the segments between them, moved by `offset`. The profiles
    /// and roads stay as they are.
    pub fn part(&self, keep: impl Fn(Vec3) -> bool, offset: Vec3) -> Self {
        let mut node_at = HashMap::new();
        let mut nodes = Vec::new();
        for (old, node) in self.nodes.iter().enumerate().filter(|(_, node)| keep(node.position)) {
            node_at.insert(old as u16, nodes.len() as u16);
            nodes.push(node.clone());
        }
        let ends = |s: &RoadSegment| Some([*node_at.get(&s.nodes[0])?, *node_at.get(&s.nodes[1])?]);
        let mut segment_at = HashMap::new();
        let mut segments = Vec::new();
        for (old, segment) in self.segments.iter().enumerate() {
            let Some(nodes) = ends(segment) else { continue };
            segment_at.insert(old as u16, segments.len() as u16);
            segments.push(RoadSegment { nodes, ..segment.clone() });
        }
        for node in &mut nodes {
            node.position += offset;
            node.segments = node.segments.iter().filter_map(|s| segment_at.get(s).copied()).collect();
        }
        Self { nodes, segments, profiles: self.profiles.clone(), roads: self.roads.clone() }
    }

    /// Adds `other` after this network's own tables, whose indices stay. Fails when a table would outgrow its 16-bit
    /// indices.
    pub fn append(&mut self, other: Self) -> Result<()> {
        let room = |have: usize, more: usize, what: &'static str| match have + more <= i16::MAX as usize {
            true => Ok(have as u16),
            false => Err(malformed(what, format!("{} entries do not fit 16-bit indices", have + more))),
        };
        let nodes = room(self.nodes.len(), other.nodes.len(), "joined road nodes")?;
        let segments = room(self.segments.len(), other.segments.len(), "joined road segments")?;
        let profiles = room(self.profiles.len(), other.profiles.len(), "joined road profiles")?;
        let roads = room(self.roads.len(), other.roads.len(), "joined roads")?;
        self.profiles.extend(other.profiles);
        self.roads.extend(other.roads);
        self.nodes.extend(other.nodes.into_iter().map(|mut node| {
            node.profile += profiles;
            node.segments.iter_mut().for_each(|s| *s += segments);
            node
        }));
        self.segments.extend(other.segments.into_iter().map(|mut segment| {
            segment.nodes = segment.nodes.map(|n| n + nodes);
            segment.road = segment.road.map(|r| r + roads);
            segment
        }));
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use glam::Vec3;

    use crate::{Road, RoadNetwork, RoadNode, RoadProfile, RoadSegment};

    /// Three nodes in a row along x, two segments.
    fn row() -> RoadNetwork {
        let node = |x: f32, segments: Vec<u16>| RoadNode { position: Vec3::new(x, 0.0, 0.0), profile: 0, segments };
        let segment = |a: u16, b: u16| RoadSegment {
            packed_xz: None,
            nodes: [a, b],
            length: 10.0,
            road: Some(0),
            flags: 0,
            start_handle: Vec3::X,
            end_handle: Vec3::X,
        };
        RoadNetwork {
            nodes: vec![node(0.0, vec![0]), node(10.0, vec![0, 1]), node(20.0, vec![1])],
            segments: vec![segment(0, 1), segment(1, 2)],
            profiles: vec![RoadProfile { middle: 0, zones: Vec::new() }],
            roads: vec![Road { scale: 1.0, speech_id: 0 }],
        }
    }

    #[test]
    fn a_part_renumbers_what_it_keeps() {
        let part = row().part(|p| p.x > 5.0, Vec3::new(100.0, 0.0, 0.0));
        assert_eq!(part.nodes.iter().map(|n| n.position.x).collect::<Vec<_>>(), [110.0, 120.0]);
        assert_eq!(part.segments.len(), 1);
        assert_eq!(part.segments[0].nodes, [0, 1]);
        assert_eq!((part.nodes[0].segments.as_slice(), part.nodes[1].segments.as_slice()), (&[0][..], &[0][..]));
    }

    #[test]
    fn an_appended_network_keeps_the_first_ones_indices() {
        let mut net = row();
        net.append(row()).unwrap();
        assert_eq!(net.nodes[..3], row().nodes[..]);
        assert_eq!(net.segments[2].nodes, [3, 4]);
        assert_eq!(net.segments[2].road, Some(1));
        assert_eq!(net.nodes[4].segments, [2, 3]);
        assert_eq!(net.nodes[4].profile, 1);
    }
}
