//! Local-light test slice. These are enhanced lights, not recovered original physical lamp parameters.
use super::{WorldScene, car_lights::Kind};
#[cfg(test)]
mod inventory;
#[cfg(test)]
mod lantern_review;
#[cfg(test)]
mod night_review;
#[cfg(test)]
mod optics_review;
#[cfg(test)]
mod tests;
use blackbox_gfx::{InstanceKey, LocalLight, RenderBackend};
use glam::Vec3;
use std::collections::HashMap;

pub(super) mod carbon;
mod catalog;
pub(super) mod city;
mod exhaust;
mod fixtures;
mod lamp_state;
pub(super) mod lantern;
mod light_bars;
mod mounted;
mod profile;
pub(super) mod roadside;
#[cfg(test)]
mod roadside_tests;
mod rooms;
pub(super) mod searchlight;
mod selection;
pub(super) mod shop_signs;
mod spill_shadows;
mod storefront;
mod street_fronts;
pub(super) mod swatch;
mod taillights;
mod traffic_tail;
pub(super) use fixtures::{Fixture, FixturePlace};
#[cfg(test)]
pub(super) use lamp_state::LampState;
pub(super) use light_bars::siren_colour;
pub(super) use selection::StreetGlow;
use selection::{Candidate, Switches};
pub(super) use storefront::Fronts;
pub(super) use street_fronts::{FrontPlace, Signal};

/// Glass emission power by owning placement.
pub(super) type Emission = HashMap<InstanceKey, f32, foldhash::fast::FixedState>;

/// One vehicle's lamps in the frame used for its body and flares.
pub(super) struct VehicleLamps<'a> {
    pub key: u32,
    pub lamps: &'a super::car_lights::CarLights,
    pub transform: glam::Mat4,
    pub state: super::car_lights::LampState,
}

/// The light scan's per-frame lists, kept between frames so a warmed-up frame allocates nothing.
#[derive(Default)]
pub(super) struct Scratch {
    lights: Vec<LocalLight>,
    tail: Vec<LocalLight>,
    /// Signals, signs and shop windows.
    city: Vec<LocalLight>,
    near_fronts: Vec<(f32, InstanceKey, LocalLight)>,
    runs: blackbox_gfx::LightRuns,
    traffic: Vec<LocalLight>,
    bars: Vec<LocalLight>,
    candidates: Vec<Candidate>,
    owners: Vec<InstanceKey>,
    drawn: Vec<(InstanceKey, blackbox_gfx::MeshHandle)>,
    /// The flash of a photo that was taken (`photo_flash.rs`). It comes before every other light.
    pub(super) flash: Option<LocalLight>,
}

/// A low beam follows the vehicle pitch. The enhanced cycle aims it slightly below the lamp axis.
pub(super) fn headlight(
    transform: glam::Mat4,
    lamp: &super::car_lights::Lamp,
    strength: f32,
    optics: Option<crate::garage::vehicle_lighting::Optics>,
) -> LocalLight {
    let axis = transform.transform_vector3(lamp.direction).normalize_or_zero();
    let up = transform.transform_vector3(Vec3::Z).normalize_or_zero();
    let mut direction = axis;
    let mut upper = up;
    let mut range = 45.0;
    let mut outer_cos = 0.80;
    let mut inner_cos = 0.94;
    let mut colour = Vec3::new(1.0, 0.96, 0.86) * 1.3;
    if let Some(p) = optics {
        direction = (axis - 0.035 * up).normalize_or_zero();
        // Centre the 0.10..0.30 plane fade just below horizontal, with a soft 2.3-degree edge.
        upper = up * 5.0 + axis * 0.26;
        range = p.reach;
        outer_cos = p.spread.to_radians().cos();
        inner_cos = (p.spread * 0.43).to_radians().cos();
        colour = Vec3::from_array(p.tint()) * p.brightness;
    }
    LocalLight {
        position: (transform.transform_point3(lamp.at) + axis * 0.16).to_array(),
        direction: direction.to_array(),
        upper_plane: Some(blackbox_gfx::BeamCutoff {
            normal: upper.to_array(),
            asymmetric_projector: optics.is_some_and(|p| p.projector == Some(true)),
            long_throw: false,
        }),
        casts_shadow: true,
        shadow_exclude: None,
        range,
        outer_cos,
        inner_cos,
        color: (colour * strength).to_array(),
    }
}

/// Start with the installed lamp position and the garage optics. Only the player's
/// pair gets the extra throw and user adjustment. Apply both in the car's frame.
fn player_beam(
    transform: glam::Mat4,
    lamp: &super::car_lights::Lamp,
    level: f32,
    optics: Option<crate::garage::vehicle_lighting::Optics>,
    options: &blackbox_gfx::RenderExperiments,
) -> LocalLight {
    let mut beam = headlight(transform, lamp, level * options.local_headlight_strength, optics);
    let axis = transform.transform_vector3(lamp.direction).normalize_or_zero();
    let up = transform.transform_vector3(Vec3::Z).normalize_or_zero();
    let lift = options.local_player_beam_lift.to_radians();
    beam.range *= options.local_player_beam_reach;
    beam.direction = (axis + up * (lift - 0.035).tan()).normalize_or_zero().to_array();
    if let Some(plane) = &mut beam.upper_plane {
        // The shader's fade spans 0.10..0.30. Widen it to about 3.6 degrees
        // around the original 0.69-degree dip, then raise both edges together.
        plane.normal = (up * 3.2 + axis * (0.20 + 3.2 * (0.012 - lift).tan())).to_array();
        plane.long_throw = true;
    }
    beam
}

impl WorldScene {
    pub(super) fn player_light_kit(&self, renderer: &mut dyn RenderBackend) {
        let Some(kit) = crate::garage::light_kit::active() else { return };
        let parts = &self.garage.applied.parts;
        let Some(drive) =
            self.players.lead().filter(|d| d.car_name == self.garage.applied.car && !parts.slots.is_empty())
        else {
            return;
        };
        let Some(mount) = drive.light_mount() else { return };
        let dark = self.street_night(&self.lighting_options(renderer)).max(self.city_weather.tunnel_blend());
        kit.submit(renderer, parts, &mount, self.clock, dark);
    }

    pub(super) fn update_local_lights(&mut self, renderer: &mut dyn RenderBackend) {
        let options = self.lighting_options(renderer);
        self.street_glows.clear();
        self.fixture_emission.clear();
        let mut scratch = std::mem::take(&mut self.local_scratch);
        let Scratch { lights, tail, traffic, bars, candidates, owners, drawn, city, near_fronts, .. } = &mut scratch;
        lights.clear();
        tail.clear();
        traffic.clear();
        bars.clear();
        candidates.clear();
        city.clear();
        near_fronts.clear();
        if options.local_headlights
            && let Some(drive) = self.players.lead()
        {
            let (lamps, _, transform, state) = drive.lamp_source();
            let optics = match options.full_day_night {
                true => Some(state.optics),
                false => self.garage.lighting.custom(&drive.car_name),
            };
            if state.beam_level() > 0.0 && options.local_headlight_strength > 0.0 {
                for lamp in lamps.lamps().iter().filter(|l| l.kind == Kind::Head && l.flags & state.broken == 0).take(2)
                {
                    lights.push(player_beam(transform, lamp, state.beam_level(), optics, &options));
                }
            }
        }
        if options.local_tail_lights
            && let Some(drive) = self.players.lead()
        {
            let (lamps, _, transform, state) = drive.lamp_source();
            taillights::emit(&lamps, transform, state, tail);
        }
        let traffic_strength = match options.full_day_night {
            true => self.sun.cycle().map_or_else(|| super::full_cycle::at(self.day.hour()).night, |c| c.night),
            false => 1.0,
        };
        lights.extend(self.searchlight_beam(&options, traffic_strength));
        if options.local_traffic_headlights
            && options.local_traffic_headlight_strength > 0.0
            && let Some(cars) = &self.traffic
        {
            let camera = self.gameplay_lens(renderer.aspect_ratio()).position;
            let available_cars = selection::remaining_slots(options.local_light_limit, lights.len() + tail.len()) / 2;
            cars.local_headlights(
                camera,
                options.local_traffic_headlight_strength,
                options.local_traffic_limit.min(available_cars as u32),
                traffic,
            );
            let priority = traffic.len().min(4);
            lights.extend(traffic.drain(..priority));
        }
        // Light bars and the searchlight fade with night as traffic beams do.
        if options.local_emergency_lights
            && traffic_strength > 0.0
            && let Some(cars) = &self.traffic
        {
            let camera = self.gameplay_lens(renderer.aspect_ratio()).position;
            let used = lights.len() + tail.len() + traffic.len();
            let remaining = selection::remaining_slots(options.local_light_limit, used);
            let strength = options.local_emergency_strength * traffic_strength;
            light_bars::emit_nearest(cars.light_bars(), camera, strength, remaining, bars);
        }
        if options.moving_spill_shadows && (!bars.is_empty() || !tail.is_empty()) {
            let camera = self.gameplay_lens(renderer.aspect_ratio()).position;
            spill_shadows::prioritize(
                lights,
                tail,
                bars,
                camera,
                options.local_shadow_distance,
                options.local_shadow_count,
            );
        }
        let street_night = self.street_night(&options);
        let switches = Switches {
            lamps: options.local_lamps,
            street: options.local_street_lights && street_night > 0.0 && options.local_street_strength > 0.0,
            street_night,
            street_strength: options.local_street_strength,
            street_range: options.local_street_range,
            lamp_strength: options.local_light_strength,
            street_glow: options.local_street_glow,
        };
        if options.local_city_lights && switches.street {
            let camera = self.gameplay_lens(renderer.aspect_ratio()).position;
            let strength = street_night * options.local_city_strength;
            let signals = self.traffic.iter().flat_map(|cars| cars.signals(camera, self.residency.props())).collect();
            street_fronts::signals(signals, camera, strength, city);
            self.scan_fronts(camera, street_night, near_fronts);
            street_fronts::choose(near_fronts, options.local_light_limit, strength, city);
        }
        if switches.any() {
            let camera = self.gameplay_lens(renderer.aspect_ratio()).position;
            let varied = options.street_optics && options.local_street_variety;
            let distance = selection::glow_distance(options.local_light_distance);
            self.scan_fixtures(camera, &switches, distance, varied, candidates);
            if options.street_optics {
                for fixture in candidates.iter_mut().filter(|c| c.street) {
                    if fixture.glow.style != city::Style::Road {
                        continue;
                    }
                    // Broader pools overlap as the car passes between fixtures. Varied lamps have a clearer pool each.
                    let (gain, outer, inner) = if varied { (1.45, 0.30, 0.79) } else { (1.16, 0.22, 0.69) };
                    let colour = fixture.glow.state.colour * gain;
                    fixture.light.color = (Vec3::from_array(fixture.light.color) * colour).to_array();
                    fixture.light.outer_cos = outer;
                    fixture.light.inner_cos = inner;
                }
            }
            selection::sort(candidates);
            // The main view of the last frame says which LOD each lantern shows.
            selection::resolve_drawn_glass(candidates, &self.visible, owners, drawn);
            selection::push_glows(candidates, &switches, &mut self.street_glows);
            let used = lights.len() + traffic.len() + bars.len() + tail.len() + city.len();
            let remaining = selection::remaining_slots(options.local_light_limit, used);
            selection::push_lights(candidates, options.local_light_distance, remaining, lights);
        }
        // Additional traffic beams still illuminate but do not take nearby tunnel shadow slots.
        lights.append(traffic);
        lights.append(bars);
        let remaining = selection::remaining_slots(options.local_light_limit, lights.len() + city.len());
        lights.extend(tail.drain(..).take(remaining));
        // Only spend slots left after all beams, police, street lamps and the player's rear lights.
        let spare = selection::remaining_slots(options.local_light_limit, lights.len() + city.len());
        let first_tail = lights.len();
        if options.local_tail_lights
            && (options.full_day_night || options.experimental_night)
            && traffic_strength > 0.0
            && spare >= 2
            && let Some(cars) = &self.traffic
        {
            let lens = self.gameplay_lens(renderer.aspect_ratio());
            traffic_tail::emit(cars.rear_lamps(), lens, traffic_strength, spare, lights);
        }
        let first_front = lights.len();
        lights.append(city);
        scratch.runs =
            blackbox_gfx::LightRuns { tails: first_tail..first_front, surface_only: first_front..lights.len() };
        // Submit once the frame has its actual player exhaust volumes (effects/world.rs).
        self.local_scratch = scratch;
    }

    /// The helicopter's searchlight this frame. `night` is 0 by day.
    fn searchlight_beam(&mut self, options: &blackbox_gfx::RenderExperiments, night: f32) -> Option<LocalLight> {
        let dark = options.full_day_night || options.experimental_night;
        let strength = match options.heli_searchlight && dark {
            true => options.heli_searchlight_strength * night,
            false => 0.0,
        };
        let car = self.players.lead().map(|drive| drive.pose().position);
        let sight = car.zip(self.traffic.as_ref()).and_then(|(car, traffic)| traffic.searchlight_sight(car));
        let covered =
            |at| strength > 0.0 && self.car_environment.covered(self.residency.collision(), at + Vec3::Z * 0.5);
        self.searchlight.cover(self.searchlight.aim().is_some_and(covered));
        self.searchlight.update(sight, self.clock, strength)
    }

    /// The lights of the signs and shop windows around `camera`, recording the emission of the signs.
    fn scan_fronts(&mut self, camera: Vec3, night: f32, out: &mut Vec<(f32, InstanceKey, LocalLight)>) {
        let props = self.residency.props();
        for (placed, front) in self.residency.front_placements() {
            let prop = placed.prop_id != super::visibility::NOT_A_PROP;
            if !self.scenery_groups.admits(placed.group) || (prop && !props.fixture_powered(placed.prop_id)) {
                continue;
            }
            if let Some(power) = front.panel {
                self.fixture_emission.entry(placed.key).or_insert(power * night);
            }
            front.push(camera, out, placed.key);
        }
    }

    /// The admitted fixtures of the drawn tiles within `distance` of `camera`, recording street glass emission.
    fn scan_fixtures(
        &mut self,
        camera: Vec3,
        switches: &Switches,
        distance: f32,
        varied: bool,
        out: &mut Vec<Candidate>,
    ) {
        let props = self.residency.props();
        let cross_on = roadside::cross_on(&self.residency.shared.anims, self.clock);
        for (placed, place) in self.residency.fixture_placements() {
            if !self.scenery_groups.admits(placed.group) {
                continue;
            }
            let Some((transform, _)) = super::visibility::current_pose(placed, props) else { continue };
            let up = transform.transform_vector3(Vec3::Z);
            for (index, fixture) in place.fixtures.iter().enumerate() {
                if !selection::admits(fixture, switches, || props.fixture_powered(placed.prop_id), up) {
                    continue;
                }
                if !roadside::lit(fixture, transform, &self.environment_lights.blink, cross_on) {
                    continue;
                }
                let lods = placed.lods.iter().enumerate().filter(|(_, mesh)| mesh.is_some());
                let all = lods.fold(0u8, |mask, (slot, _)| mask | 1 << slot);
                let glass = place.glass_lods != 0 && place.glass_lods & all == all;
                let mut candidate = selection::candidate(fixture, transform, placed.key, index, camera, switches);
                if varied && fixture.street {
                    candidate.vary(self.clock);
                }
                if fixture.street {
                    let power = switches.emission() * fixture.style.emission() * candidate.glow.state.level;
                    self.fixture_emission.insert(placed.key, power);
                }
                if fixture.style == city::Style::Sign {
                    continue;
                }
                roadside::shape(fixture.style, &mut candidate.light);
                candidate.glass = glass;
                if !glass && place.glass_lods != 0 {
                    for (slot, mesh) in placed.lods.iter().enumerate() {
                        candidate.glass_meshes[slot] = mesh.filter(|_| place.glass_lods & (1 << slot) != 0);
                    }
                }
                // Visible bulbs remain useful beyond the surface-light and shadow budgets.
                if candidate.distance < distance {
                    out.push(candidate);
                }
            }
        }
    }
}

/// Apply current fixture power to the actual drawn mesh, including reflection views and selected LODs. Instances
/// of unpowered owners keep the emission their source gave them.
pub(super) fn set_instance_emission<S: std::hash::BuildHasher>(
    instances: &mut [blackbox_gfx::Instance],
    power: &HashMap<InstanceKey, f32, S>,
) {
    if power.is_empty() {
        return;
    }
    for instance in instances {
        if instance.owner_key == InstanceKey::TRANSIENT {
            continue;
        }
        if let Some(&power) = power.get(&instance.owner_key) {
            instance.emission = power;
        }
    }
}

/// Lens dimensions in metres keep the fixtures of a street the same colour as the camera moves.
pub(super) fn street_tint(x: Vec3, y: Vec3) -> Vec3 {
    let span = x.length().max(y.length());
    if span < 0.01 {
        return Vec3::new(1.34, 0.83, 0.41);
    }
    let cool = ((span - 0.24) / 0.18).clamp(0.0, 1.0);
    Vec3::new(1.28, 0.92, 0.62).lerp(Vec3::new(0.79, 1.05, 1.49), cool)
}

impl WorldScene {
    pub(super) fn street_night(&self, options: &blackbox_gfx::RenderExperiments) -> f32 {
        match options.full_day_night {
            true => self.sun.cycle().map_or_else(|| super::full_cycle::at(self.day.hour()).night, |c| c.night),
            false => f32::from(u8::from(options.experimental_night)),
        }
    }
}

#[cfg(test)]
mod emission_tests {
    use super::*;
    use blackbox_gfx::{Instance, MeshHandle};

    #[test]
    fn emission_only_touches_powered_owners() {
        let mesh = MeshHandle::from_raw(1);
        let lit = InstanceKey::new(1, 1);
        let mut other = Instance::keyed(mesh, glam::Mat4::IDENTITY, InstanceKey::new(1, 2));
        other.emission = 0.25;
        let mut instances =
            [Instance::keyed(mesh, glam::Mat4::IDENTITY, lit), other, Instance::new(mesh, glam::Mat4::IDENTITY)];
        set_instance_emission(&mut instances, &Emission::default());
        assert_eq!(instances.map(|i| i.emission), [0.0, 0.25, 0.0]);
        let mut power = Emission::default();
        power.insert(lit, 2.0);
        power.insert(InstanceKey::TRANSIENT, 9.0);
        set_instance_emission(&mut instances, &power);
        assert_eq!(instances.map(|i| i.emission), [2.0, 0.25, 0.0], "other sources and transient instances are kept");
    }
}
