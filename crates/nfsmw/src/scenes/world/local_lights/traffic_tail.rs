//! Short red pools from the nearest rear lamps in view. Keep the first excluded car as a moving fade boundary.
use super::{VehicleLamps, taillights};
use crate::viewer::camera::Lens;
use blackbox_gfx::LocalLight;
use glam::Vec3;

const CARS: usize = 3;
const RANGE: f32 = 65.0;

fn smooth(value: f32) -> f32 {
    let t = value.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

pub(super) fn emit<'a>(
    cars: impl Iterator<Item = VehicleLamps<'a>>,
    lens: Lens,
    night: f32,
    spare: usize,
    out: &mut Vec<LocalLight>,
) {
    let limit = CARS.min(spare / 2);
    if limit == 0 || night <= 0.0 {
        return;
    }
    let view = lens.view_proj();
    let mut nearest = [(RANGE, u32::MAX, [None; 2]); CARS + 1];
    for car in cars {
        let level = car.state.beam_level();
        if level <= 0.0 {
            continue;
        }
        let centre = car.transform.w_axis.truncate();
        let delta = centre - lens.position;
        let clip = view * centre.extend(1.0);
        if clip.w <= 0.0 || delta.length_squared() >= RANGE * RANGE {
            continue;
        }
        let lamps = car.lamps.flare_lamps(car.state.adaptive);
        let strength = match car.state.brake > 0.0 {
            true => 0.325,
            false => 0.15,
        };
        // Lens normals can point outwards or upwards. Keep the two pools aligned with the bumper
        // and centred on the physical lamp positions, including a truck's higher mounts.
        let axis = -car.transform.x_axis.truncate().normalize_or_zero();
        let mut pair = taillights::pair(lamps, car.transform, car.state.broken, strength * level, Some(axis));
        let Some(first) = pair.next() else { continue };
        // Ease the score towards the range limit at the screen edges and as a car turns away.
        // This keeps a departing car from abruptly releasing the next one in the queue.
        let edge = clip.x.abs().max(clip.y.abs()) / clip.w;
        let rear = Vec3::from_array(first.direction).dot(-delta.normalize_or_zero());
        let visible = smooth((1.25 - edge) / 0.45) * smooth((rear + 0.1) / 0.6);
        if visible <= 0.0 {
            continue;
        }
        let score = RANGE - visible * (RANGE - delta.length());
        let Some(index) = nearest.iter().position(|&(d, key, _)| (score, car.key) < (d, key)) else { continue };
        nearest[index..].rotate_right(1);
        nearest[index] = (score, car.key, [Some(first), pair.next()]);
    }
    let boundary = nearest[limit].0;
    for (rank, (score, _, lights)) in nearest.into_iter().take(limit).enumerate() {
        let headroom = smooth((spare - rank * 2 - 1) as f32 / 4.0);
        let fade = night * headroom * smooth((boundary - score) / 12.0);
        if fade > 0.0 {
            out.extend(lights.into_iter().flatten().map(|mut light| {
                light.color = light.color.map(|channel| channel * fade);
                light
            }));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scenes::world::car_lights::{CarLights, Kind, Lamp, LampState};
    use glam::Mat4;

    fn lamps() -> CarLights {
        let tail = |y, flags| Lamp { at: Vec3::Y * y, direction: Vec3::NEG_X, flags, kind: Kind::Tail };
        CarLights::new(vec![tail(0.7, 8), tail(-0.7, 16)])
    }

    fn spill(positions: &[Vec3], state: LampState, night: f32, spare: usize) -> Vec<LocalLight> {
        let lamps = lamps();
        let cars = positions.iter().enumerate().map(|(key, &at)| VehicleLamps {
            key: key as u32,
            lamps: &lamps,
            transform: Mat4::from_translation(at),
            state,
        });
        let mut lights = Vec::new();
        emit(cars, Lens::look_at(Vec3::ZERO, Vec3::X, 60., 0.1, 1.6), night, spare, &mut lights);
        lights
    }

    #[test]
    fn high_lenses_keep_their_height_and_project_along_the_bumper_axis() {
        let lamps = CarLights::new(vec![Lamp {
            at: Vec3::new(-2.2, 0.9, 1.25),
            direction: Vec3::Y,
            flags: 8,
            kind: Kind::Tail,
        }]);
        let state = LampState { headlights: true, brake: 1.0, ..Default::default() };
        let transform = Mat4::from_translation(Vec3::X * 12.0);
        let car = VehicleLamps { key: 1, lamps: &lamps, transform, state };
        let mut lights = Vec::new();
        emit([car].into_iter(), Lens::look_at(Vec3::ZERO, Vec3::X, 60., 0.1, 1.6), 1.0, 12, &mut lights);
        assert_eq!(lights.len(), 1);
        assert_eq!(lights[0].position, [9.8, 0.9, 1.25]);
        assert_eq!(lights[0].direction, Vec3::NEG_X.to_array());
        assert!(lights[0].color[0] > lights[0].color[2]);
    }

    #[test]
    fn rear_spill_follows_brakes_running_lamps_and_damage() {
        let on = LampState { headlights: true, ..Default::default() };
        let braking = LampState { brake: 1.0, ..on };
        let at = [Vec3::X * 15.0];
        let rear = |state| spill(&at, state, 1.0, 12);
        assert_eq!(rear(on).len(), 2);
        let running = rear(on)[0].color;
        let stop = rear(braking)[0].color;
        assert_eq!(running[0], 0.15);
        assert!(stop[0] > 2.0 * running[0] && stop[0] < 2.3 * running[0]);
        assert!(stop[0] > stop[1] && stop[1] > stop[2] && stop[2] > 0.0);
        assert_eq!(rear(LampState { broken: 8, ..braking }).len(), 1);
        assert!(rear(LampState { broken: 24, ..braking }).is_empty());
        assert!(rear(LampState { dark: true, ..braking }).is_empty());
        assert!(rear(LampState { headlights: false, ..braking }).is_empty());
        assert!(spill(&at, braking, 0.0, 12).is_empty());
        assert!(spill(&[Vec3::NEG_X, Vec3::new(4., 20., 0.), Vec3::X * RANGE], braking, 1., 12).is_empty());
    }

    #[test]
    fn range_and_count_limits_fade_without_spending_reserved_slots() {
        let on = LampState { headlights: true, ..Default::default() };
        let road = |distances: &[f32], spare| {
            let positions: Vec<_> = distances.iter().map(|&x| x * Vec3::X).collect();
            spill(&positions, on, 1., spare)
        };
        let packed = [32., 12., 22., 37., 55.];
        assert!(road(&packed, 1).is_empty());
        assert_eq!(road(&packed, 3).len(), 2);
        let selected = road(&packed, 12);
        assert_eq!(selected.len(), 6);
        assert!(selected.iter().all(|l| !l.casts_shadow && l.position[0] < 33.0));
        assert!(selected[4].color[0] < selected[0].color[0]);
        assert!(road(&[63.], 12)[0].color[0] < selected[4].color[0]);
        assert!(road(&[12., 22., 32., 32.01], 12)[4].color[0] < 0.001);
    }
}
