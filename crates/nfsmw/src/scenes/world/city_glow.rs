//! Where the light of the cities shows on the night sky. Enhancement: the original's night has none.
use glam::Vec2;

/// A lit part of the map: its middle, how far its lamps reach, and how many there are, 1 for a city centre. They follow
/// the density of the street lamps on the map.
struct Dome(Vec2, f32, f32);

const DOMES: [Dome; 8] = [
    // Rockport: the centre, the harbour side, the campus and the north-east.
    Dome(Vec2::new(1000.0, 50.0), 900.0, 1.0),
    Dome(Vec2::new(4500.0, 250.0), 700.0, 0.6),
    Dome(Vec2::new(400.0, 2900.0), 900.0, 0.55),
    Dome(Vec2::new(3300.0, 3100.0), 800.0, 0.5),
    // Palmont, west of it.
    Dome(Vec2::new(-7000.0, 700.0), 1500.0, 1.0),
    Dome(Vec2::new(-5300.0, 700.0), 900.0, 0.8),
    Dome(Vec2::new(-5500.0, 2600.0), 1200.0, 0.8),
    Dome(Vec2::new(-5900.0, -900.0), 900.0, 0.6),
];
/// What is left in the countryside.
const COUNTRY: f32 = 0.10;
/// The distance over which the light of a far city sinks below the horizon.
const FAR: f32 = 2500.0;

/// The glow at `camera` for [`blackbox_gfx::SkyState::city_glow`].
pub(super) fn at(camera: Vec2, strength: f32) -> [f32; 4] {
    let (mut above, mut aside) = (COUNTRY, Vec2::ZERO);
    for Dome(middle, reach, lamps) in DOMES {
        let to = middle - camera;
        let near = (to / reach).length_squared();
        above += lamps * (-0.7 * near).exp();
        aside += to.normalize_or_zero() * lamps * (1.0 - (-near).exp()) * (-to.length() / FAR).exp();
    }
    let aside = aside.clamp_length_max(1.0) * strength;
    [aside.x, aside.y, above.min(1.0) * strength, 0.0]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_glow_is_overhead_in_town_and_aside_out_of_town() {
        let town = at(Vec2::new(1000.0, 50.0), 1.0);
        assert!(town[2] > 0.95);
        let country = at(Vec2::new(-1900.0, 300.0), 1.0);
        assert!(country[2] < 0.2, "{country:?}");
        let beside = at(Vec2::new(1000.0, -2200.0), 1.0);
        assert!(beside[1] > 0.2 && beside[2] < 0.2, "the city lies to the north: {beside:?}");
        assert_eq!(at(Vec2::ZERO, 0.0).map(f32::abs), [0.0; 4]);
    }

    #[test]
    fn it_changes_slowly_on_the_way() {
        let along: Vec<_> = (0..900).map(|i| at(Vec2::new(-8000.0 + i as f32 * 15.0, 400.0), 1.0)).collect();
        for pair in along.windows(2) {
            assert!(pair[0].iter().zip(&pair[1]).all(|(a, b)| (a - b).abs() < 0.03), "{pair:?}");
        }
    }
}
