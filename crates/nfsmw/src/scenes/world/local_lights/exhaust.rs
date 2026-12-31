//! Light from the current player jets, including F6 previews. Only spend free
//! slots after the regular light scan. Never retain a flash between submissions.
use super::Scratch;
use blackbox_gfx::{Fireball, FlameVolume, LightRuns, LocalLight, RenderBackend};
use glam::Vec3;

impl Scratch {
    pub(in crate::scenes::world) fn submit(
        &mut self,
        renderer: &mut dyn RenderBackend,
        jets: &[FlameVolume],
        contact: Option<[LocalLight; 2]>,
    ) {
        let count = self.lights.len();
        let spare = super::selection::remaining_slots(renderer.render_experiments().local_light_limit, count);
        if spare > 0
            && let Some(first) = jets.iter().find_map(source)
        {
            let other = (spare > 1).then(|| opposite(jets, first.0)).flatten();
            let sources = [Some(first), other];
            self.lights.extend(sources.into_iter().flatten().map(|(light, _)| light).take(spare));
            // Prioritize both road reflections before spending spare slots
            // on the small specular glints on the lip and lower bumper.
            let room = spare - (self.lights.len() - count);
            self.lights.extend(sources.into_iter().flatten().take(room).map(|(light, jet)| glint(light, jet)));
        }
        let room = spare - (self.lights.len() - count);
        self.lights.extend(contact.into_iter().flatten().take(room));
        if let Some(flash) = self.flash {
            self.lights.insert(0, flash);
        }
        let shift = usize::from(self.flash.is_some());
        let moved = |run: &std::ops::Range<usize>| run.start + shift..run.end + shift;
        let runs = LightRuns { tails: moved(&self.runs.tails), surface_only: moved(&self.runs.surface_only) };
        renderer.set_local_light_runs(&self.lights, runs);
        if self.flash.is_some() {
            self.lights.remove(0);
        }
        self.lights.truncate(count);
    }
}

// Quad tips are usually ordered in pairs. Avoid lighting just one side of the car.
fn opposite(jets: &[FlameVolume], first: LocalLight) -> Option<(LocalLight, &FlameVolume)> {
    let origin = Vec3::from_array(first.position);
    let distance = |light: &LocalLight| origin.distance_squared(Vec3::from_array(light.position));
    jets.iter()
        .filter_map(source)
        .filter(|(light, _)| distance(light) > 0.15 * 0.15)
        .max_by(|a, b| distance(&a.0).total_cmp(&distance(&b.0)))
}

fn source(jet: &FlameVolume) -> Option<(LocalLight, &FlameVolume)> {
    spill(jet).map(|light| (light, jet))
}

/// The second light of a source, on the car itself.
fn glint(light: LocalLight, jet: &FlameVolume) -> LocalLight {
    match &jet.appearance.fireball {
        Some(ball) => bodywork(light, ball),
        None => collar(light),
    }
}

/// A fireball is large enough to light the whole panel around its pipe.
fn bodywork(light: LocalLight, ball: &Fireball) -> LocalLight {
    let back = -ball.control.normalize_or_zero();
    LocalLight { direction: (back + Vec3::Z * 0.35).normalize_or(Vec3::Z).to_array(), range: 1.9, ..light }
}

/// The road under a fireball, and everything else its light reaches there.
fn fireball(jet: &FlameVolume, ball: &Fireball) -> Option<LocalLight> {
    let a = &jet.appearance;
    let burning = ball.front.min(1.0) * (1.0 - ball.back.max(0.0)).max(0.0);
    let size = (ball.radius * ball.length() / 0.17).min(1.6);
    let power = jet.intensity * a.density.min(1.5) * size * burning * ball.glow;
    if power < 0.02 {
        return None;
    }
    let root = glam::Vec4::from_array(a.root_color).truncate();
    let tail = glam::Vec4::from_array(a.tail_color).truncate();
    Some(LocalLight {
        position: (ball.nozzle + ball.along(0.42) + Vec3::Z * 0.42).to_array(),
        direction: (Vec3::NEG_Z + 0.25 * ball.tip.normalize_or_zero()).normalize().to_array(),
        casts_shadow: false,
        shadow_exclude: None,
        upper_plane: None,
        range: 2.6,
        outer_cos: 0.06,
        inner_cos: 0.80,
        color: (root.lerp(tail, 0.62) * (0.52 * power).min(1.6)).to_array(),
    })
}

fn collar(light: LocalLight) -> LocalLight {
    // Project the cone onto the road plane. Keep this much shorter
    // reflection source near the mouth even on a steeply tilted pipe.
    let toward_pipe = Vec3::from_array(light.direction).with_z(0.0).normalize_or_zero();
    LocalLight {
        position: (Vec3::from_array(light.position) + toward_pipe * 0.07).to_array(),
        direction: (toward_pipe + Vec3::Z * 0.22).normalize_or_zero().to_array(),
        range: 0.46,
        outer_cos: 0.15,
        inner_cos: 0.75,
        color: (Vec3::from_array(light.color) * Vec3::new(0.33, 0.42, 0.56)).to_array(),
        ..light
    }
}

fn spill(jet: &FlameVolume) -> Option<LocalLight> {
    let a = &jet.appearance;
    if let Some(ball) = &a.fireball {
        return fireball(jet, ball);
    }
    // A jet against a wall already produces a surface-clipped patch.
    if a.billow.is_some() || a.contact_plane != glam::Vec4::ZERO {
        return None;
    }
    let axis = jet.to_world.y_axis.truncate();
    let length = axis.length();
    let power = jet.intensity * a.density.min(1.5) * length.min(1.0);
    if power < 0.02 {
        return None;
    }
    let root = glam::Vec4::from_array(a.root_color).truncate();
    let tail = glam::Vec4::from_array(a.tail_color).truncate();
    let (colour, gain) = match jet.blue {
        true => (root.lerp(tail, 0.28), 0.32),
        false => (root.lerp(tail, 0.76), 2.6),
    };
    let direction = (Vec3::NEG_Z - 0.45 * axis.normalize_or_zero()).normalize();
    Some(LocalLight {
        position: jet.to_world.transform_point3(Vec3::NEG_Y * 0.21).to_array(),
        direction: direction.to_array(),
        casts_shadow: false,
        shadow_exclude: None,
        upper_plane: None,
        range: 0.68 + 0.61 * length.min(1.0),
        outer_cos: 0.09,
        inner_cos: 0.72,
        color: (colour * (gain * power).min(1.65)).to_array(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use blackbox_gfx::{FlameAppearance, TextureHandle};
    use glam::{Mat4, Vec4};

    #[test]
    fn spill_tracks_colour_and_pressure_and_leaves_contact_to_the_surface_patch() {
        let mut jet = FlameVolume {
            texture: TextureHandle::from_raw(1),
            to_world: Mat4::IDENTITY,
            time: 0.0,
            seed: 0.0,
            blue: true,
            intensity: 1.0,
            appearance: FlameAppearance {
                root_color: [0.0, 0.0, 1.0, 1.0],
                tail_color: [1.0, 0.0, 0.0, 1.0],
                ..Default::default()
            },
        };
        let light = spill(&jet).unwrap();
        assert!(light.valid() && !light.casts_shadow);
        let glint = collar(light);
        assert!(glint.valid() && !glint.casts_shadow && glint.range < light.range);
        assert!(glint.direction[1] < -0.8 && glint.position[1] < light.position[1]);
        assert!(light.color[2] > light.color[0]);
        assert_eq!(light.color[1], 0.0);
        let mut neighbour = jet.clone();
        neighbour.to_world = Mat4::from_translation(Vec3::X * 0.09);
        assert!(opposite(&[neighbour.clone()], light).is_none());
        let mut far = jet.clone();
        far.to_world = Mat4::from_translation(Vec3::X * 1.2);
        let mut cloud = jet.clone();
        cloud.to_world = Mat4::from_translation(Vec3::X * 2.0);
        cloud.appearance.billow = Some(blackbox_gfx::FlameBillow { origin: Vec3::ZERO, phase: 0.4 });
        let jets = [neighbour, far, cloud];
        let (second, _) = opposite(&jets, light).unwrap();
        assert_eq!(second.position[0], 1.2);
        jet.intensity = 0.25;
        assert!(spill(&jet).unwrap().color[2] < light.color[2]);
        jet.blue = false;
        let pop = spill(&jet).unwrap();
        assert!(pop.color[0] > pop.color[2]);
        jet.appearance.contact_plane = Vec4::Z;
        assert!(spill(&jet).is_none());
        jet.appearance.contact_plane = Vec4::ZERO;
        jet.intensity = 0.0;
        assert!(spill(&jet).is_none());
    }

    #[test]
    fn a_fireball_lights_the_road_and_the_panel_around_its_pipe() {
        let ball = Fireball {
            nozzle: Vec3::Z * 0.3,
            control: Vec3::NEG_X * 0.45,
            tip: Vec3::NEG_X * 0.9,
            rise: 0.2,
            tips: [1.0, 0.4, 0.1],
            nozzle_radius: 0.04,
            radius: 0.19,
            front: 1.5,
            back: -1.0,
            core: 1.0,
            glow: 1.0,
            erratic: 1.0,
        };
        let mut jet = FlameVolume {
            texture: TextureHandle::from_raw(1),
            to_world: ball.bounds(),
            time: 0.0,
            seed: 0.0,
            blue: true,
            intensity: 1.0,
            appearance: FlameAppearance {
                root_color: [0.3, 0.5, 1.0, 1.0],
                tail_color: [1.0, 0.3, 0.7, 1.0],
                contact_plane: Vec4::Z,
                fireball: Some(ball),
                ..Default::default()
            },
        };
        let road = spill(&jet).expect("touching the road does not put its light out");
        assert!(road.valid() && road.direction[2] < -0.9);
        let panel = glint(road, &jet);
        assert!(panel.valid() && panel.direction[0] > 0.8, "towards the car");
        jet.appearance.fireball = Some(Fireball { back: 1.1, ..ball });
        assert!(spill(&jet).is_none(), "the light goes out with the gas");
    }
}
