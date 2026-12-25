//! The crest of the mountain over the exit's tunnel. Carbon's ends there in loose peaks with the sky between them, which its
//! canyon road never shows; the exit and the road back to it do. This stands close behind them and fills the gaps. It shows
//! its south side only: from Rockport the mountain is that game's own.

use super::mesh::Mesh;
use super::model::NORMAL_MAPPED;

/// The crest from west to east, just behind the peaks and a little higher.
const CREST: [[f32; 3]; 15] = [
    [-1040.0, 2490.0, 735.0],
    [-990.0, 2522.0, 722.0],
    [-926.0, 2550.0, 638.0],
    [-852.0, 2572.0, 628.0],
    [-798.0, 2563.0, 614.0],
    [-745.0, 2476.0, 603.0],
    [-714.0, 2445.0, 592.0],
    [-680.0, 2420.0, 548.0],
    [-617.0, 2401.0, 512.0],
    [-565.0, 2405.0, 503.0],
    [-507.0, 2409.0, 505.0],
    [-440.0, 2426.0, 518.0],
    [-400.0, 2413.0, 506.0],
    [-358.0, 2391.0, 494.0],
    [-335.0, 2367.0, 478.0],
];
/// The middle of it and how far it reaches from there.
pub const MIDDLE: [f32; 2] = [-690.0, 2470.0];
pub const RADIUS: f32 = 400.0;
/// How far down it goes behind the peaks, and how far its foot stands out to the south.
const DOWN: f32 = 95.0;
const OUT: f32 = 14.0;
const ROWS: usize = 4;
/// The parts a stretch of the crest is cut into, and how much its height differs between them.
const PARTS: usize = 6;
const WAVES: [[f32; 2]; 2] = [[53.0, 4.0], [21.0, 2.0]];
const SCRUB: [&str; 2] = ["TRN_SCRUBBRUSH_DESERT_01_D", "TRN_SCRUBBRUSH_DESERT_01_N"];
const LIT: [u8; 4] = [46, 47, 48, 255];
const REPEAT: f32 = 70.0;

pub fn build() -> Mesh {
    let mut mesh = Mesh::new("CARBON_EXIT_CREST".into(), [MIDDLE[0], MIDDLE[1], 560.0]);
    let columns: Vec<_> = (0..=(CREST.len() - 1) * PARTS).map(column).collect();
    let uv = |[x, _, z]: [f32; 3]| [x / REPEAT, -z / REPEAT];
    for pair in columns.windows(2) {
        for row in 1..=ROWS {
            let corners = [pair[0][row], pair[1][row], pair[0][row - 1], pair[1][row - 1]];
            mesh.quad(corners, corners.map(uv), LIT);
        }
    }
    mesh.material(NORMAL_MAPPED, SCRUB);
    mesh
}

/// The places from the crest down, at the `i`th of the places along it.
fn column(i: usize) -> [[f32; 3]; ROWS + 1] {
    let at = (i / PARTS).min(CREST.len() - 2);
    let t = (i - at * PARTS) as f32 / PARTS as f32;
    let [x, y, top] = std::array::from_fn(|n| CREST[at][n] + (CREST[at + 1][n] - CREST[at][n]) * t);
    let waves: f32 = WAVES.iter().map(|[long, high]| (x / long * std::f32::consts::TAU).sin() * high).sum();
    std::array::from_fn(|row| {
        let down = row as f32 / ROWS as f32;
        [x, y - OUT * down, top + waves - DOWN * down]
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_faces_south() {
        let (solid, _) = build().finish();
        assert!(solid.vertices.iter().all(|v| v.normal[1] < 0.0));
    }
}
