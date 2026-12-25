//! Rockport's own steel rail, which goes on along the exit from where the highway's is cut off for it, and the barrels in
//! front of the wall between the two roads. Both are models of Rockport's shared sets, placed here.

use blackbox_scenery::build::Placement;
use glam::Vec3;

use super::exit;
use super::mesh::FLAGS;
use super::road::Road;

const RAIL: &str = "XW_GuardrailA_1b_DM_00";
/// The box of a piece of the rail. It runs along x; its beam looks to -y, the road, and its posts stand behind it.
const RAIL_BOX: [[f32; 3]; 2] = [[0.0, -0.06, -0.05], [LENGTH, 0.16, 0.79]];
const LENGTH: f32 = 8.0;
/// How long a piece is set out to be, as Rockport stretches them, and how far its beam stands outside the edge of the
/// deck.
const PIECE: f32 = 11.0;
const BESIDE: f32 = 0.3;

const BARREL: &str = "XS_OrangeBumper_1b_00";
const BARREL_BOX: [[f32; 3]; 2] = [[-0.52, -0.52, -0.04], [0.52, 0.52, 1.49]];
/// How far before the wall each barrel stands, and how far from the left edge of the deck towards its middle.
const BARRELS: [[f32; 2]; 2] = [[1.7, -0.1], [3.1, 0.4]];
/// Half the width of a barrel.
const ROUND: f32 = 0.45;

/// All of them.
pub(super) fn build() -> Vec<Placement> {
    let barrels = barrels().into_iter().map(|[a, b]| {
        let foot = (Vec3::from_array(a) + Vec3::from_array(b)) / 2.0;
        placed(BARREL, BARREL_BOX, foot, [Vec3::X, Vec3::Y, Vec3::Z])
    });
    rails(exit()).into_iter().chain(barrels).collect()
}

fn rails(road: &Road) -> Vec<Placement> {
    let range = &road.rail;
    let count = ((range.end - range.start) / PIECE).round().max(1.0);
    let place = |i: f32| {
        let along = range.start + (range.end - range.start) * i / count;
        Vec3::from_array(road.line.at(along).beside(road.half_width(along) + BESIDE, 0.0))
    };
    (0..count as usize)
        .map(|i| {
            // A piece runs back along the road from its far end, as the highway's own do.
            let (from, to) = (place(i as f32), place(i as f32 + 1.0));
            let back = (from - to) / LENGTH;
            placed(RAIL, RAIL_BOX, to, [back, Vec3::Z.cross(back).normalize_or_zero(), Vec3::Z])
        })
        .collect()
}

/// The feet of the barrels: the left and the right end of each, across the road.
pub(super) fn barrels() -> [[[f32; 3]; 2]; 2] {
    let road = exit();
    BARRELS.map(|[before, inside]| {
        let along = road.walls[0].range.start - before;
        let right = inside - road.half_width(along);
        [right - ROUND, right + ROUND].map(|right| road.line.at(along).beside(right, 0.0))
    })
}

fn placed(name: &str, [low, high]: [[f32; 3]; 2], position: Vec3, rows: [Vec3; 3]) -> Placement {
    // The game lists a model under its name in capitals.
    let hash = blackbox_hash::bstring_hash(&name.to_ascii_uppercase());
    let reach = Vec3::from_array(low).abs().max(Vec3::from_array(high).abs());
    Placement {
        name: name.into(),
        solids: [hash, hash, hash, 0],
        local_min: low,
        local_max: high,
        radius: (reach * Vec3::new(rows[0].length(), 1.0, 1.0)).length(),
        position: position.to_array(),
        rows: rows.map(|row| row.to_array()),
        exclude_flags: FLAGS,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_piece_of_the_rail_goes_on_where_the_last_one_ends() {
        let road = exit();
        let pieces = rails(road);
        let start = |piece: &Placement| Vec3::from_array(piece.position) + Vec3::from_array(piece.rows[0]) * LENGTH;
        for pair in pieces.windows(2) {
            assert!(start(&pair[1]).distance(Vec3::from_array(pair[0].position)) < 0.02);
        }
        let first = road.line.at(road.rail.start).beside(road.half_width(road.rail.start) + BESIDE, 0.0);
        assert!(start(&pieces[0]).distance(Vec3::from_array(first)) < 0.02);
    }

    #[test]
    fn the_beam_looks_to_the_road() {
        let road = exit();
        for piece in rails(road) {
            let to_road = Vec3::from_array(road.line.at(road.rail.start + 20.0).position) - Vec3::from(piece.position);
            assert!(Vec3::from_array(piece.rows[1]).dot(to_road) < 0.0, "{piece:?}");
        }
    }
}
