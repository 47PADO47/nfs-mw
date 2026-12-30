//! Which recognized fixtures emit this frame: pure selection rules, kept apart from the scene scan.
use super::city::Style;
use super::fixtures::Fixture;
use super::lamp_state::LampState;
use super::profile::{EMITTER, FADE_METRES, GLOW_BUDGET, GLOW_DISTANCE, UPRIGHT_COS};
use blackbox_gfx::{Instance, InstanceKey, LocalLight, MeshHandle};
use glam::{Mat4, Vec3};

/// Placement of a catalogued lamp and its reflection-visible lens.
#[derive(Clone, Debug)]
pub(in crate::scenes::world) struct StreetGlow {
    pub style: Style,
    pub at: Vec3,
    pub intensity: f32,
    pub x: Vec3,
    pub y: Vec3,
    pub glass: bool,
    pub lens: Option<(Mat4, std::sync::Arc<[Vec3]>)>,
    /// The colour of the bulb, and how bright this one is.
    pub state: LampState,
}

/// The frame's fixture switches, after day-night and strength are applied.
#[derive(Clone, Debug)]
pub(super) struct Switches {
    /// Tunnel and other non-street fixtures.
    pub lamps: bool,
    /// Street fixtures: the switch is on, it is night and the strength is non-zero.
    pub street: bool,
    pub street_night: f32,
    pub street_strength: f32,
    pub street_range: f32,
    pub lamp_strength: f32,
    pub street_glow: f32,
}

impl Switches {
    pub fn any(&self) -> bool {
        self.lamps || self.street
    }

    /// Glass emission of a powered street fixture.
    pub fn emission(&self) -> f32 {
        self.street_night * self.street_glow * self.street_strength.min(1.0)
    }
}

/// One fixture that may emit this frame.
#[derive(Clone, Debug)]
pub(super) struct Candidate {
    pub distance: f32,
    /// Stable identity for distance ties: the placement and the fixture within it.
    pub owner: InstanceKey,
    pub index: usize,
    pub street: bool,
    pub light: LocalLight,
    /// Physical lens independent of the spotlight offset.
    pub glow: StreetGlow,
    /// The drawn model's own glass emits.
    pub glass: bool,
    /// The placement's LOD meshes with emissive glass when only some LODs have it: `glass` then depends on which
    /// one the main view draws ([`resolve_drawn_glass`]).
    pub glass_meshes: [Option<MeshHandle>; 4],
}

/// Whether `fixture` may emit: its family is switched on, and a street fixture is powered and still upright.
/// `powered` is only asked for street fixtures.
pub(super) fn admits(fixture: &Fixture, switches: &Switches, powered: impl FnOnce() -> bool, up: Vec3) -> bool {
    if !fixture.street {
        return switches.lamps;
    }
    let upright = fixture.fixed || up.normalize_or_zero().dot(Vec3::Z) >= UPRIGHT_COS;
    switches.street && upright && powered()
}

/// The light and bulb of `fixture` placed by `transform`, seen from `camera`.
pub(super) fn candidate(
    fixture: &Fixture,
    transform: Mat4,
    owner: InstanceKey,
    index: usize,
    camera: Vec3,
    switches: &Switches,
) -> Candidate {
    let position = transform.transform_point3(fixture.position);
    let (range, strength) = match fixture.street {
        true => (switches.street_range, switches.street_night * switches.street_strength),
        false => (EMITTER.fixture_range, switches.lamp_strength),
    };
    let lantern = fixture.lantern_half_height > 0.0;
    let city = !matches!(fixture.style, Style::Road | Style::Tube);
    let (max_range, gain) = fixture.style.pool();
    let tint = match (city, lantern) {
        (true, _) => fixture.style.tint(),
        (_, true) => Vec3::splat(0.82),
        _ => Vec3::ONE,
    };
    // A lantern's lens group is its whole head: without emissive glass only the camera-facing glow stands in.
    let (lens_x, lens_y) = match lantern {
        true => (Vec3::ZERO, Vec3::ZERO),
        false => (
            transform.transform_vector3(Vec3::X * fixture.lens_half.x),
            transform.transform_vector3(Vec3::Y * fixture.lens_half.y),
        ),
    };

    Candidate {
        distance: position.distance(camera),
        owner,
        index,
        street: fixture.street,
        light: LocalLight {
            position: position.to_array(),
            direction: transform.transform_vector3(fixture.direction).normalize_or_zero().to_array(),
            casts_shadow: !matches!(fixture.style, Style::Neon | Style::Theater | Style::Shelter),
            shadow_exclude: (lantern || city).then_some(owner),
            upper_plane: None,
            range: range.min(max_range),
            outer_cos: EMITTER.outer_cos,
            inner_cos: EMITTER.inner_cos,
            color: (Vec3::from_array(EMITTER.color) * EMITTER.intensity * strength * gain * tint).to_array(),
        },
        glow: StreetGlow {
            style: fixture.style,
            at: transform.transform_point3(fixture.glow_position),
            intensity: 0.0,
            x: lens_x,
            y: lens_y,
            glass: false,
            lens: fixture.lens.as_ref().map(|vertices| (transform, vertices.clone())),
            state: LampState { colour: bulb_colour(fixture.style, lens_x, lens_y), level: 1.0 },
        },
        glass: fixture.glass,
        glass_meshes: [None; 4],
    }
}

/// The colour of a bulb whose lens spans `x` and `y`.
pub(super) fn bulb_colour(style: Style, x: Vec3, y: Vec3) -> Vec3 {
    match style {
        Style::Road => super::street_tint(x, y),
        _ => style.tint(),
    }
}

impl Candidate {
    /// Gives a street lamp its own bulb: warm or cool with the street, and now and then a weak or failing one.
    pub(super) fn vary(&mut self, clock: f32) {
        let own = self.glow.state.colour;
        let main = ((self.glow.x.length().max(self.glow.y.length()) - 0.24) / 0.18).clamp(0.0, 1.0);
        self.glow.state = LampState::of(self.glow.style, own, main, self.glow.at, clock);
        // The surface light of a road lamp gets its colour later.
        let hue = if self.glow.style == Style::Road { Vec3::ONE } else { self.glow.state.colour / own };
        self.light.color = (Vec3::from_array(self.light.color) * hue * self.glow.state.level).to_array();
    }
}

/// Settle `glass` for the candidates whose LODs differ, from the meshes the main view `drawn` for their owner last
/// frame. An owner not drawn there has no visible glass. `owners` and `seen` are reusable scratch lists.
pub(super) fn resolve_drawn_glass(
    candidates: &mut [Candidate],
    drawn: &[Instance],
    owners: &mut Vec<InstanceKey>,
    seen: &mut Vec<(InstanceKey, MeshHandle)>,
) {
    owners.clear();
    seen.clear();
    let mixed = |c: &Candidate| c.glass_meshes.iter().any(Option::is_some);
    owners.extend(candidates.iter().filter(|c| mixed(c)).map(|c| c.owner));
    if owners.is_empty() {
        return;
    }
    owners.sort_unstable();
    owners.dedup();
    let listed = drawn.iter().filter(|i| owners.binary_search(&i.owner_key).is_ok());
    seen.extend(listed.map(|i| (i.owner_key, i.mesh)));
    seen.sort_unstable_by_key(|&(owner, _)| owner);
    for candidate in candidates.iter_mut().filter(|c| mixed(c)) {
        let start = seen.partition_point(|&(owner, _)| owner < candidate.owner);
        let meshes = seen[start..].iter().take_while(|&&(owner, _)| owner == candidate.owner);
        candidate.glass = meshes.into_iter().any(|(_, mesh)| candidate.glass_meshes.contains(&Some(*mesh)));
    }
}

/// Bulbs remain visible beyond the surface-light distance, up to this.
pub(super) fn glow_distance(light_distance: f32) -> f32 {
    light_distance.max(GLOW_DISTANCE)
}

/// Nearest first, then by stable identity.
pub(super) fn sort(candidates: &mut [Candidate]) {
    candidates
        .sort_by(|a, b| a.distance.total_cmp(&b.distance).then(a.owner.cmp(&b.owner)).then(a.index.cmp(&b.index)));
}

/// A smooth 0..1 fade over [`FADE_METRES`] inside `boundary`.
pub(super) fn fade(boundary: f32, distance: f32) -> f32 {
    let t = ((boundary - distance) / FADE_METRES).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Visible bulbs of the sorted street candidates, within their own budget so a missing light or shadow slot does
/// not switch an otherwise visible lamp off. They fade towards the budget or distance boundary.
pub(super) fn push_glows(sorted: &[Candidate], switches: &Switches, out: &mut Vec<StreetGlow>) {
    let mut street = sorted.iter().filter(|c| c.street && c.glow.style.visible_bulb());
    let boundary = street.clone().nth(GLOW_BUDGET).map_or(GLOW_DISTANCE, |c| c.distance.min(GLOW_DISTANCE));
    for candidate in street.by_ref().take(GLOW_BUDGET) {
        let intensity = switches.street_night * fade(boundary, candidate.distance) * switches.street_strength.min(1.0);
        let intensity = intensity * candidate.glow.state.level;
        out.push(StreetGlow { intensity, glass: candidate.glass, ..candidate.glow.clone() });
    }
    // Tunnel glass follows the separate fixture switch, even in daylight.
    let left = GLOW_BUDGET.saturating_sub(out.len());
    for tube in sorted.iter().filter(|c| !c.street && c.glow.lens.is_some() && c.distance < 120.0).take(left) {
        let intensity = switches.lamp_strength.min(1.0) * fade(120.0, tube.distance);
        out.push(StreetGlow { intensity, ..tube.glow.clone() });
    }
}

/// Surface-light slots left under `limit` after `used` lights.
pub(super) fn remaining_slots(limit: u32, used: usize) -> usize {
    (limit as usize).saturating_sub(used)
}

/// The nearest sorted candidates within `distance` that fit `remaining` slots, faded towards the boundary.
pub(super) fn push_lights(sorted: &[Candidate], distance: f32, remaining: usize, out: &mut Vec<LocalLight>) {
    let mut near = sorted.iter().take_while(|candidate| candidate.distance < distance);
    let boundary = near.clone().nth(remaining).map_or(distance, |c| c.distance);
    for candidate in near.by_ref().take(remaining) {
        let mut light = candidate.light;
        light.color = (Vec3::from_array(light.color) * fade(boundary, candidate.distance)).to_array();
        out.push(light);
    }
}

#[cfg(test)]
#[path = "selection_tests.rs"]
mod tests;
