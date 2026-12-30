//! Upload world effects against the active camera, independent of UI/HUD rendering.

use blackbox_gfx::{EffectLayer, RenderBackend};

use super::super::{View, WorldScene};
use super::body_rain::WaterLight;
use super::rain::RainView;
use super::windblown::LeafLight;
use super::{entry_marks, entry_rings};

pub(in crate::scenes::world) fn fog_shelters(
    zones: &blackbox_roads::TrackZones,
    camera: glam::Vec3,
    range: f32,
) -> Vec<blackbox_gfx::FogShelter> {
    let point = camera.truncate();
    let mut nearby: Vec<_> = zones
        .zones
        .iter()
        .filter(|zone| [3, 4, 5, 7].contains(&zone.kind) && (3..=16).contains(&zone.polygon.len()))
        .filter_map(|zone| {
            let distance = point.distance(point.clamp(zone.bbox_min, zone.bbox_max));
            (distance < range).then_some((distance, zone))
        })
        .collect();
    nearby.sort_by(|a, b| a.0.total_cmp(&b.0));
    nearby
        .into_iter()
        .take(24)
        .map(|(_, zone)| blackbox_gfx::FogShelter {
            bounds: [zone.bbox_min.x, zone.bbox_min.y, zone.bbox_max.x, zone.bbox_max.y],
            ceiling: zone.elevation,
            polygon: zone.polygon.iter().map(|point| point.to_array()).collect(),
        })
        .collect()
}

impl WorldScene {
    pub(in crate::scenes::world) fn upload_effects(&mut self, renderer: &mut dyn RenderBackend) {
        let _trace = blackbox_trace::scope("World: effects / uploads");
        let lens = self.gameplay_lens(self.physics_aspect);
        let (position, forward, fov) = (lens.position, lens.forward, lens.fov_y_degrees);
        let icons = self.activity_icons(position);
        let icon_placements = entry_marks::placements(&icons);
        let mut interests = vec![(position, forward)];
        if let Some(guest) = self.guest_lens(self.physics_aspect) {
            interests.push((guest.position, guest.forward));
        }
        let actors: Vec<_> = self
            .players
            .iter()
            .filter(|player| !player.parked)
            .map(|player| player.drive.world_effect_interest())
            .collect();
        self.ambient_fx.maintain(
            renderer,
            &self.dir,
            self.physics.database(),
            self.residency.emitter_placements().chain(icon_placements.iter().map(|(key, placement)| (*key, placement))),
            &interests,
            &actors,
        );
        let options = self.lighting_options(renderer);
        let night = self.street_night(&options);
        let rain = self.rain.visible_intensity();
        let weather = rain.max(self.atmosphere.intensity() * 0.5).max(self.city_weather.fog() * 0.35);
        let flare_view = super::super::car_light_flares::FlareView {
            glare: if options.vehicle_glare { night * (1.0 + 0.45 * weather) } else { 0.0 },
            camera: position,
            forward,
            fov_degrees: fov,
            height: renderer.surface_size()[1],
        };
        let sequence = super::super::impact_effects::SequenceView {
            camera: position,
            forward,
            motion: glam::Vec3::ZERO,
            tuning: self.impact_fx.enhanced.then(|| {
                let mut tuning = self.tuning.spark_tuning;
                if !self.vehicle_effects[0] {
                    tuning.impact = 0;
                }
                tuning
            }),
        };
        self.object_fx.spark_tuning = sequence.tuning;
        self.object_fx.maintain(renderer, &self.dir, self.physics.database());
        self.car_damage_fx.maintain(renderer, &self.dir);
        self.impact_fx.maintain(renderer, &self.dir);
        self.rain_splash.maintain(renderer, &self.dir);
        let cutscene = self.cutscene_playing();
        let environment = self.environment_effects(renderer);
        let mut street_glows = Vec::with_capacity(self.street_glows.len() * 18);
        let mut street_lenses = Vec::with_capacity(self.street_glows.len() * 30);
        let glow_strength = options.local_street_glow;
        // Lamps and beams show further into fog than into rain.
        let fog = self.city_weather.fog();
        let haze = weather.max(fog);
        let night_optics = if options.street_optics && options.local_street_lights { night } else { 0.0 };
        // The volume already scales density with weather. Keep the F8 gain independent of lamp glare.
        let fog_strength = options.local_light_fog * (1.0 + 1.5 * fog);
        let drops = rain > 0.0
            && options.enhanced_wet_surfaces
            && self.tuning.weather.rain_style == crate::settings::RainStyle::Enhanced;
        let shelters = match (fog_strength > 0.0 && weather > 0.0) || drops {
            true => fog_shelters(
                &self.camera_environment.regions,
                position,
                renderer.render_experiments().local_light_fog_distance,
            ),
            false => Vec::new(),
        };
        // Rain gives varied lamps a soft ball of light too.
        let damp = if options.local_street_variety { fog.max(0.4 * weather * night_optics) } else { fog };
        let mut lamp_flares = Vec::new();
        for lamp in &self.street_glows {
            if night_optics > 0.0 && glow_strength > 0.0 && lamp.intensity > 0.0 && lamp.style.optics() {
                lamp_flares.push(blackbox_gfx::effects::FlareSource {
                    position: lamp.at,
                    colour: lamp.state.colour,
                    gain: lamp.intensity * glow_strength * (1.0 + 0.5 * weather),
                });
            }
            super::street_lamps::append(
                &mut street_glows,
                &mut street_lenses,
                lamp,
                flare_view,
                glow_strength,
                options.street_optics.then_some(haze),
            );
            super::street_lamps::halo(&mut street_glows, lamp, flare_view, glow_strength * damp);
        }
        if let Some(lens) = self.searchlight.lens() {
            super::searchlight::append(&mut street_glows, &mut lamp_flares, lens, flare_view, weather);
        }
        let mut water_light =
            WaterLight::new(self.fog_colour(), night, &self.street_glows[..self.street_glows.len().min(12)]);
        let flash = self.storm.ambient() * 0.7;
        water_light.ambient += flash;
        water_light.haze += flash;
        let leaf_light = LeafLight {
            to_sun: self.sun.visible(),
            sun: (1.0 - self.visible_overcast()).max(0.0) * (self.sun.preset_height() / 0.12).clamp(0.0, 1.0),
            night,
            lamps: &self.street_glows[..self.street_glows.len().min(12)],
        };
        let mut leaves = Vec::new();
        self.windblown_effects(&leaf_light, &mut leaves);
        let wind = if options.enhanced_wet_surfaces { self.rain.wind() } else { glam::Vec3::ZERO };
        let rain = self.rain_effects(&RainView {
            camera: position,
            night: night_optics * glow_strength.min(1.0),
            enhanced: options.enhanced_wet_surfaces.then_some(&water_light),
        });
        let rider_visibility = self.bike_rider_visibility();
        let show_route = !self.extra.hide_ui && !self.split_on() && self.drive_camera_shown();
        let mut rings = Vec::new();
        if self.tuning.enhanced_event_rings {
            entry_rings::rings(&icons, &self.residency.shared.marker_shapes, position, self.clock, &mut rings);
        }
        let Some(drive) = self.players.lead_mut() else {
            let mut layer = EffectLayer { light_fog: [fog_strength, haze], night_optics, ..EffectLayer::default() };
            layer.fog_shelters = shelters;
            layer.flares = lamp_flares;
            layer.marker_rings = rings;
            layer.glows.extend_from_slice(&street_glows);
            layer.light_lenses.extend_from_slice(&street_lenses);
            layer.textured.extend(environment);
            self.ambient_fx.textured(position, forward, &mut layer.textured);
            self.object_fx.draw(sequence, &mut layer);
            self.car_damage_fx.textured(position, forward, &mut layer.textured);
            self.impact_fx.textured(forward, &mut layer.textured);
            self.impact_fx.wall.draw(position, forward, glam::Vec3::ZERO, &mut layer);
            self.storm.draw(position, &mut layer.streaks);
            if let Some(traffic) = &self.traffic {
                traffic.car_flares(flare_view, &mut layer);
                traffic.cop_particles(position, forward, &mut layer.textured);
                traffic.rain_particles(
                    position,
                    forward,
                    &self.residency.shared.materials,
                    self.smoke_quality,
                    &mut layer,
                );
                traffic.lamp_glows(position, forward, self.residency.props(), &mut layer.glows);
            }
            rain.append(&mut layer);
            layer.particles.append(&mut leaves);
            self.rain_splash.geometry(forward, wind, &mut layer);
            self.local_scratch.submit(renderer, &[], self.impact_fx.wall.spill(position));
            renderer.set_effects(&layer);
            self.rain_splash.reclaim(&mut layer);
            return;
        };
        let enhanced = self.tuning.enhanced_exhaust && renderer.info().renderer == "blackbox";
        drive.flames.set_enhanced(enhanced);
        drive.maintain_flames(renderer, &self.dir, self.physics.database());
        drive.maintain_tire_smoke(renderer, &self.dir);
        drive.maintain_rider(renderer, &self.dir);
        let arrested = self.traffic.as_ref().is_some_and(|traffic| traffic.arrest_active());
        drive.set_rider_hidden(arrested);
        drive.set_rider_visibility(rider_visibility);
        drive.effects.set_tint(self.tuning.smoke_tint);
        let mut appearance = self.garage.applied.exhaust.clone();
        appearance.set_style(self.tuning.exhaust_style);
        if let Some(traffic) = self.traffic.as_mut() {
            let (db, look) = (self.physics.database(), enhanced.then_some(&appearance));
            traffic.maintain_car_flames(renderer, &self.dir, db, self.exhaust_flames, look, position);
        }
        drive.flames.set_appearance(&appearance);
        drive.flames.set_preview(self.garage_open && !self.garage.shop && self.garage.exhaust_preview);
        drive.flames.set_backfire(
            self.tuning.backfire_style,
            self.garage.backfire_preview.take(),
            self.garage_open && !self.garage.shop,
        );
        let rendered_pose = drive.render_pose().transform();
        drive.flames.set_render_pose(rendered_pose);
        self.explosions.load(renderer, &self.dir, self.physics.database());
        self.heli_wash.load(renderer, &self.dir, self.physics.database());
        self.finish_flares.maintain(renderer, &self.dir, self.physics.database());
        drive.effects.retain_sections(|s| self.residency.collision().pack(s).is_some());
        let (pose, bounds) = drive.spark_body();
        drive.vehicle_effects.set_body(pose, bounds);
        let (lamps, flares, lamp_frame, lamp_state) = drive.lamp_source();
        let car_visible = self.view == View::Chase
            && crate::viewer::camera::original::renders_car(
                self.camera_mode,
                drive.camera_looking_back(self.camera_mode),
            );
        let trails_visible = drive.tail_trails.preview_active() || car_visible;
        if !trails_visible {
            drive.tail_trails.clear();
        }
        let motion = match self.view {
            View::Chase => rendered_pose.x_axis.truncate().normalize_or_zero() * drive.speed(),
            _ => glam::Vec3::ZERO,
        };
        let braking = drive.visible_brake() > 0.1;
        let car = drive.position();
        let lamps_near = &self.street_glows[..self.street_glows.len().min(12)];
        let smoke_light = super::smoke_body::SmokeLight { night, lamps: lamps_near };
        let fitted = &self.garage.applied;
        let lamps_below = match drive.car_name == fitted.car {
            true => drive.draw_light_kit(&fitted.parts, self.clock, position),
            false => None,
        };
        let layer = drive.effects.build(position, forward, &smoke_light);
        if let Some(lamps) = lamps_below {
            layer.surfaces.extend(lamps.surfaces);
            layer.streaks.extend(lamps.streaks);
            layer.glows.extend(lamps.glows);
        }
        if show_route && let Some(traffic) = self.traffic.as_ref() {
            let sun = self.sun.visible() * (1.0 - night) * (1.0 - 2.0 * weather).max(0.0);
            self.guide.draw_trail(car, traffic, self.residency.collision(), sun, &mut layer.surfaces);
        }
        layer.light_fog = [fog_strength, haze];
        layer.night_optics = night_optics;
        layer.fog_shelters = shelters;
        layer.flares = lamp_flares;
        layer.marker_rings = rings;
        layer.glows.extend_from_slice(&street_glows);
        layer.light_lenses.extend_from_slice(&street_lenses);
        layer.textured.extend(environment);
        // A cutscene shows the trail only when it is asked for: the world stands still under it, so a trail from the
        // drive before it would hang in the air.
        let show_trails = self.view == View::Chase && (!cutscene || self.tuning.xenon_effects.nis_contrails);
        drive.vehicle_effects.geometry(position, forward, show_trails, &mut layer.streaks);
        drive.vehicle_effects.spray(position, forward, &mut layer.particles);
        if car_visible {
            let rain = &drive.vehicle_effects.body_rain;
            water_light.draw(rain, rendered_pose, braking, position, &mut layer.particles);
        }
        drive.vehicle_effects.glows(position, forward, &mut layer.glows);
        flares.draw(&lamps, lamp_frame, lamp_state, flare_view, &mut layer.textured);
        let style = self.tuning.tail_trail_style;
        if trails_visible && style.enabled {
            match style.enhanced {
                true => flares.draw_smooth_trails(
                    &lamps,
                    &drive.tail_trails,
                    lamp_frame,
                    lamp_state,
                    flare_view,
                    style,
                    bounds,
                    layer,
                ),
                false => flares.draw_trails(
                    &lamps,
                    &drive.tail_trails,
                    lamp_frame,
                    lamp_state,
                    flare_view,
                    &mut layer.textured,
                ),
            }
        }
        rain.append(layer);
        layer.particles.append(&mut leaves);
        if let Some(traffic) = &self.traffic {
            traffic.spike_geometry(&mut layer.streaks);
            traffic.car_flares(flare_view, layer);
            traffic.cop_particles(position, forward, &mut layer.textured);
            traffic.rain_particles(position, forward, &self.residency.shared.materials, self.smoke_quality, layer);
            traffic.lamp_glows(position, forward, self.residency.props(), &mut layer.glows);
        }
        self.cop_health.emit(
            renderer,
            self.tuning.cop_health_bars && !self.extra.hide_ui && !self.extra.testing.police_off,
            &mut layer.textured,
        );
        drive.vehicle_effects.textured(forward, &self.residency.shared.materials, self.smoke_quality, layer);
        drive.flames.geometry_in_world(position, forward, self.residency.collision(), layer);
        let mut lit = 0..layer.flames.len();
        if let Some(traffic) = self.traffic.as_mut() {
            let nearest = traffic.car_flame_geometry(position, forward, self.residency.collision(), layer);
            if lit.is_empty() {
                lit = nearest;
            }
        }
        self.local_scratch.submit(renderer, &layer.flames[lit], self.impact_fx.wall.spill(position));
        self.explosions.textured(position, forward, &mut layer.textured);
        self.heli_wash.textured(position, forward, &mut layer.textured);
        self.finish_flares.textured(position, forward, &mut layer.textured);
        self.ambient_fx.textured(position, forward, &mut layer.textured);
        self.object_fx.draw(super::super::impact_effects::SequenceView { motion, ..sequence }, layer);
        self.car_damage_fx.textured(position, forward, &mut layer.textured);
        self.impact_fx.textured(forward, &mut layer.textured);
        self.impact_fx.wall.draw(position, forward, motion, layer);
        self.storm.draw(position, &mut layer.streaks);
        self.rain_splash.geometry(forward, wind, layer);
        renderer.set_effects(layer);
        self.rain_splash.reclaim(layer);
        drive.flames.reclaim(layer);
        if let Some(traffic) = self.traffic.as_mut() {
            traffic.reclaim_car_flames(layer);
        }
        drive.effects.reclaim_built();
    }
}

#[cfg(test)]
mod fog_shelter_tests {
    use super::*;

    #[test]
    #[ignore = "requires installed world"]
    fn reported_tunnel_has_a_usable_shelter_region() {
        let dir = game_install::GameDir::open(std::env::var_os("NFSMW_GAME_DIR").expect("game install")).unwrap();
        let index = nfsmw_data::world::WorldIndex::open(&dir, "L2RA").unwrap();
        let zones = index.track_zones.expect("world has track zones");
        let camera = glam::Vec3::new(337.0, 1896.0, 211.5);
        let selected = fog_shelters(&zones, camera, 460.0);
        let original = zones
            .zones
            .iter()
            .find(|zone| {
                [3, 4, 5, 7].contains(&zone.kind) && zone.elevation > camera.z && zone.contains(camera.truncate())
            })
            .expect("reported tunnel must have a covered track zone");
        assert!(
            selected.iter().any(|shelter| {
                shelter.ceiling == original.elevation && shelter.polygon.len() == original.polygon.len()
            }),
            "the reported tunnel zone must reach the fog renderer"
        );
    }
}
