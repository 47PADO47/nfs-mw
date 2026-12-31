//! Fixed world volumes registered with the track grid. See docs/formats/collision.md.

use crate::bytes::{Reader, malformed};
use crate::{Result, Vec3};

/// An oriented box in physics coordinates. Its three axes are the columns of the rotation.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TrackBox {
    pub centre: Vec3,
    pub axes: [Vec3; 3],
    pub half: Vec3,
}

impl TrackBox {
    pub(crate) fn parse(bytes: &[u8]) -> Result<Vec<Self>> {
        let (records, rest) = bytes.as_chunks::<96>();
        if !rest.is_empty() {
            return Err(malformed("track boxes", "partial record"));
        }
        records.iter().rev().map(Self::decode).collect()
    }

    fn decode(bytes: &[u8; 96]) -> Result<Self> {
        let reader = Reader::new(bytes, "track box");
        let vector = |offset| -> Result<_> {
            let [x, y, z] = reader.vec3(offset)?;
            Ok(glam::Vec3::new(-y, z, x))
        };
        let axes = [-vector(32)?, vector(48)?, vector(16)?];
        let half = vector(80)?.abs();
        let base = vector(64)? - glam::Vec3::Y * half.y;
        let centre = base + axes[1] * half.y;
        if !centre.is_finite() || !half.is_finite() || axes.iter().any(|a| !a.is_finite()) {
            return Err(malformed("track boxes", "non-finite transform or dimensions"));
        }
        Ok(Self { centre: centre.to_array(), axes: axes.map(|a| a.to_array()), half: half.to_array() })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn track_boxes_change_basis_and_register_last_record_first() {
        let mut bytes = [0; 192];
        for (i, x) in [5.0_f32, 7.0].into_iter().enumerate() {
            for (offset, value) in
                [(16, 1.0), (36, 1.0), (56, 1.0), (64, x), (68, 8.0), (72, 9.0), (80, 1.0), (84, -2.0), (88, 0.5)]
            {
                let at = i * 96 + offset;
                bytes[at..at + 4].copy_from_slice(&value.to_le_bytes());
            }
        }
        let boxes = TrackBox::parse(&bytes).unwrap();
        assert_eq!(boxes[0].centre, [-8.0, 9.0, 7.0]);
        assert_eq!(boxes[1].centre, [-8.0, 9.0, 5.0]);
        assert_eq!(boxes[0].half, [2.0, 0.5, 1.0]);
        assert_eq!(boxes[0].axes, glam::Mat3::IDENTITY.to_cols_array_2d());
        assert!(TrackBox::parse(&bytes[..191]).is_err());
    }
}
