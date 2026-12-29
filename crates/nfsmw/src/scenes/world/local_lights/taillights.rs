//! Short, unshadowed tail-light spill. This is an artistic enhancement.
use super::super::car_lights::{CarLights, Kind, Lamp, LampState};
use blackbox_gfx::LocalLight;
use glam::{Mat4, Vec3};

/// Append the rear spill of the lit tail lamps to `out`.
pub(super) fn emit(lamps: &CarLights, transform: Mat4, state: LampState, out: &mut Vec<LocalLight>) {
    let strength = match (state.dark, state.brake > 0.0) {
        (true, _) => 0.0,
        (_, true) => 0.65,
        _ => 0.15 * state.beam_level(),
    };
    if strength <= 0.0 {
        return;
    }
    out.extend(pair(lamps.lamps(), transform, state.broken, strength, None));
}

pub(super) fn pair(
    lamps: &[Lamp],
    transform: Mat4,
    broken: u32,
    strength: f32,
    bumper_axis: Option<Vec3>,
) -> impl Iterator<Item = LocalLight> + '_ {
    lamps.iter().filter(move |l| l.kind == Kind::Tail && l.flags & broken == 0).take(2).map(move |lamp| {
        let rear = transform.transform_vector3(lamp.direction).normalize_or_zero();
        let up = transform.transform_vector3(Vec3::Z).normalize_or_zero();
        let at = transform.transform_point3(lamp.at);
        let (position, direction, colour) = match bumper_axis {
            Some(axis) => (at, axis, Vec3::new(1.0, 0.045, 0.008)),
            None => (at + rear * 0.15, (rear - up * 0.35).normalize_or_zero(), Vec3::new(1.0, 0.025, 0.012)),
        };
        LocalLight {
            position: position.to_array(),
            direction: direction.to_array(),
            casts_shadow: false,
            shadow_exclude: None,
            upper_plane: None,
            range: 5.0,
            outer_cos: 0.15,
            inner_cos: 0.72,
            color: (colour * strength).to_array(),
        }
    })
}
#[cfg(test)]
mod tests {
    use super::*;
    fn emit(lamps: &CarLights, transform: Mat4, state: LampState) -> Vec<LocalLight> {
        let mut out = Vec::new();
        super::emit(lamps, transform, state, &mut out);
        out
    }
    #[test]
    fn running_braking_damage_and_engine_control_rear_spill() {
        let lamps = CarLights::new(vec![
            Lamp { at: Vec3::ZERO, direction: Vec3::NEG_X, kind: Kind::Tail, flags: 8 },
            Lamp { at: Vec3::Y, direction: Vec3::NEG_X, kind: Kind::Tail, flags: 16 },
        ]);
        assert!(emit(&lamps, Mat4::IDENTITY, LampState::default()).is_empty());
        let running = LampState { headlights: true, ..Default::default() };
        let on = emit(&lamps, Mat4::IDENTITY, running);
        assert_eq!(on.len(), 2);
        assert!(on.iter().all(|l| !l.casts_shadow && l.direction[2] < 0.0));
        let braking = emit(&lamps, Mat4::IDENTITY, LampState { brake: 1.0, ..running });
        assert!(braking[0].color[0] > on[0].color[0]);
        assert_eq!(emit(&lamps, Mat4::IDENTITY, LampState { broken: 8, ..running }).len(), 1);
        assert!(emit(&lamps, Mat4::IDENTITY, LampState { dark: true, brake: 1.0, ..running }).is_empty());
    }
}
