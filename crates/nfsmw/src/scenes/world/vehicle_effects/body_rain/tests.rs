use super::surface::Point;
use super::*;

fn car() -> Surface {
    let cells =
        (0..80).flat_map(|x| (0..36).map(move |y| Vec3::new(x as f32 * 0.05 - 2.0, y as f32 * 0.05 - 0.9, 1.0)));
    let top = cells.map(|at| Point { at, normal: Vec3::Z }).collect();
    Surface { top, edges: vec![Vec3::new(-2.0, 0.0, 1.0)] }
}

fn run(rain: &mut BodyRain, on: RainOnCar, seconds: f32) {
    for _ in 0..(seconds * 60.0) as usize {
        rain.age(1.0 / 60.0);
        rain.emit(&car(), on, 1.0 / 60.0);
    }
}

const POURING: RainOnCar = RainOnCar { rain: 1.0, speed: 0.0, open: [1.0; 3] };

#[test]
fn heavier_rain_makes_more_splashes_and_a_dry_sky_none() {
    let count = |amount: f32| {
        let mut rain = BodyRain::default();
        run(&mut rain, RainOnCar { rain: amount, ..POURING }, 1.0);
        rain.splashes.len()
    };
    assert_eq!(count(0.0), 0);
    assert!((25..130).contains(&count(0.25)), "{}", count(0.25));
    assert!((180..=MAX_SPLASHES).contains(&count(1.0)), "{}", count(1.0));
}

#[test]
fn a_bridge_over_the_front_keeps_only_the_front_dry() {
    let mut rain = BodyRain::default();
    run(&mut rain, RainOnCar { open: [1.0, 0.0, 0.0], ..POURING }, 1.0);
    assert!(!rain.splashes.is_empty());
    assert!(rain.splashes.iter().all(|splash| splash.at.x < 0.0));
    run(&mut rain, RainOnCar { open: [0.0; 3], ..POURING }, 0.5);
    assert!(rain.splashes.is_empty() && rain.veils.is_empty());
}

#[test]
fn water_leaves_the_rear_edge_only_at_speed_and_goes_back() {
    let edge = |rain: &BodyRain| rain.veils.iter().filter(|veil| veil.from.x == -2.0 && veil.from.z == 1.0).count();
    let mut rain = BodyRain::default();
    run(&mut rain, POURING, 1.0);
    assert_eq!(edge(&rain), 0);
    run(&mut rain, RainOnCar { speed: 40.0, ..POURING }, 1.0);
    assert!(edge(&rain) > 10, "{}", edge(&rain));
    assert!(rain.veils.len() <= MAX_VEILS);
}

#[test]
fn speed_moves_the_rain_from_the_rear_window_to_the_front() {
    let front = Vec3::new(0.5, 0.0, 0.8).normalize();
    let rear = Vec3::new(-0.5, 0.0, 0.8).normalize();
    assert_eq!(catch(front, 0.0), catch(rear, 0.0));
    assert!(catch(front, 30.0) > 2.0 && catch(rear, 30.0) == 0.0);
    assert_eq!(catch(Vec3::Z, 60.0), 1.0);
}

#[test]
fn quads_carry_the_seed_bands_of_the_shader() {
    let mut rain = BodyRain::default();
    run(&mut rain, RainOnCar { speed: 30.0, ..POURING }, 0.5);
    let mut out = Vec::new();
    rain.draw(Mat4::IDENTITY, Vec3::new(-6.0, 0.0, 2.0), |_, _| Vec3::ONE, &mut out);
    assert_eq!(out.len(), 6 * (rain.splashes.len() + rain.veils.len()));
    assert!(out.iter().all(|vertex| vertex.detail[1] <= -SPLASH_SEED && (0.0..=1.0).contains(&vertex.detail[0])));
}
