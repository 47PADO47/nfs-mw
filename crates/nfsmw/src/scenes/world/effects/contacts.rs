//! Project a loaded tire patch onto the same resident faces the vehicle ground query uses.

use blackbox_collision::{CollisionWorld, GROUP_EXCLUSION, RayOptions, SURFACE_NO_GROUND};
use blackbox_vehicle::WheelState;
use glam::Vec3;

use super::super::space;

#[derive(Clone, Copy, Debug)]
pub struct Contact {
    pub point: Vec3,
    pub normal: Vec3,
    pub forward: Vec3,
    pub section: u32,
    pub skid: f32,
    pub smoke: f32,
    /// Displayed tread width; the physics-only fallback keeps the original visual width.
    pub width: f32,
    /// The road under the tyre is loose (grass, sand, dirt, mud, gravel, golf turf), not paved: a skid mark variant draws
    /// another picture ([`is_loose_surface`]).
    pub loose: bool,
    /// How much of the tyre's slide is sideways, 0 (spinning or locking along the road) to 1 (sliding sideways) ([`slide_of`]).
    pub slide: f32,
}

/// The `simsurface` names of the loose roads; every other surface is paved for the marks.
const LOOSE: [&str; 8] = ["grass", "golf_fairway", "golf_rough", "golf_green", "sand", "dirt", "mud", "gravel"];

/// Whether the `simsurface` hash `surface` is a loose road.
pub fn is_loose_surface(surface: u32) -> bool {
    static HASHES: std::sync::OnceLock<[u32; 8]> = std::sync::OnceLock::new();
    HASHES.get_or_init(|| LOOSE.map(blackbox_attrib::vlt_hash)).contains(&surface)
}

/// The sideways share of a tyre's slide: its lateral slip speed against its longitudinal one (m/s, either sign).
fn slide_of(lateral_speed: f32, slip_speed: f32) -> f32 {
    let (lateral, along) = (lateral_speed.abs(), slip_speed.abs());
    match (lateral.is_finite(), along.is_finite()) {
        (true, true) => lateral / (lateral + along + 0.5),
        _ => 0.0,
    }
}

/// The slide speed, in metres a second, from which a tyre lays all of its smoke.
const HOT_SLIDE: f32 = 3.0;

impl Contact {
    /// Takes over the slide of the tyre. One that is only dragged along at a crawl, as the held front wheels of a
    /// standing burnout are, does not get hot enough to smoke.
    pub fn set_slide(&mut self, lateral_speed: f32, slip_speed: f32) {
        self.slide = slide_of(lateral_speed, slip_speed);
        let speed = lateral_speed.hypot(slip_speed);
        if speed.is_finite() {
            self.smoke *= (speed / HOT_SLIDE).min(1.0);
        }
    }
}

/// `forward` is the steered wheel direction in physics space.
pub fn project(wheel: WheelState, forward: Vec3, collision: &CollisionWorld) -> Option<Contact> {
    if !wheel.on_ground || !wheel.position.is_finite() {
        return None;
    }
    let options = RayOptions {
        barriers: false,
        exclude: u32::from(SURFACE_NO_GROUND) | u32::from(GROUP_EXCLUSION),
        ..RayOptions::default()
    };
    let from = wheel.position + Vec3::Y * 0.35;
    let to = wheel.position - Vec3::Y * 0.35;
    let hit = collision.ray_cast(from.to_array(), to.to_array(), &options)?;
    let normal = space::to_render(hit.normal).normalize_or_zero();
    let forward = space::to_render(forward.to_array());
    let forward = (forward - normal * forward.dot(normal)).normalize_or_zero();
    if normal.length_squared() < 0.9 || forward.length_squared() < 0.9 {
        return None;
    }
    Some(Contact {
        point: space::to_render(hit.point),
        normal,
        forward,
        section: hit.section,
        skid: wheel.skid.clamp(0.0, 1.0),
        smoke: wheel.smoke.clamp(0.0, 1.0),
        width: 0.24,
        loose: false,
        slide: 0.0,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_tyre_dragged_at_a_crawl_does_not_smoke_but_a_spinning_or_sliding_one_does() {
        let smoke = |lateral: f32, slip: f32| {
            let mut contact = Contact {
                point: Vec3::ZERO,
                normal: Vec3::Z,
                forward: Vec3::X,
                section: 0,
                skid: 1.0,
                smoke: 1.0,
                width: 0.24,
                loose: false,
                slide: 0.0,
            };
            contact.set_slide(lateral, slip);
            contact.smoke
        };
        assert!(smoke(0.05, -0.3) < 0.15, "a held front wheel");
        assert_eq!(smoke(0.0, 14.0), 1.0, "a burnout");
        assert_eq!(smoke(-6.0, 0.5), 1.0, "a drift");
        assert_eq!(smoke(f32::NAN, 1.0), 1.0, "an unknown slide changes nothing");
    }
}
