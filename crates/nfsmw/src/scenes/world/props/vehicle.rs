//! Vehicle and scenery contacts in the shared body pass.

use super::*;
use crate::scenes::world::impact_effects;

impl PropWorld {
    /// Object penetration admission runs only after finding an actual primitive contact.
    pub fn collide_vehicle_admitted(
        &mut self,
        vehicle: &mut Vehicle,
        sweep: Option<VehicleSweep<'_>>,
        impact: &mut Impact,
        car_id: u64,
        player: bool,
        mut admit: impl FnMut() -> bool,
    ) {
        let geometry = sweep.map(|s| s.frame);
        let bounds = contact::vehicle_bounds(vehicle.body(), sweep);
        let mut ids = std::mem::take(&mut self.candidate_scratch);
        self.candidates(&bounds, &mut ids);
        let mut pairs = Vec::new();
        if !self.active_scratch.is_empty() {
            ids.retain(|&id| self.activate_for_vehicle(id, vehicle.body(), sweep).is_some());
            let radius = geometry.map_or(vehicle.body().radius(), pairs::extent);
            pairs = self.ordered_pairs(Some((vehicle.position(), radius)), &ids);
            ids.clear();
        }
        let ordered = pairs.iter().map(|pair| pair.kind);
        for pair in ordered.chain(ids.iter().copied().map(pairs::Pair::Vehicle)) {
            let id = match pair {
                pairs::Pair::Props(a, b) => {
                    self.resolve_prop_pair(a, b);
                    continue;
                }
                pairs::Pair::Vehicle(id) => id,
            };
            let Some(p) = self.activate_for_vehicle(id, vehicle.body(), sweep) else { continue };
            let counts = [contact::shape_count(geometry), contact::shape_count(Some(p.geometry_frame()))];
            for i in 0..counts[0] {
                for j in 0..counts[1] {
                    let c = self.colliders.get_mut(&id).unwrap();
                    let Some(p) = c.body.as_mut() else { continue };
                    let Some(spec) = &c.shape.dynamics else { continue };
                    // Separation updates both prepared centres before the next primitive pair.
                    let first = contact::shape(vehicle.body(), geometry, i).unwrap();
                    let second = contact::shape(&p.rigid, Some(p.geometry_frame()), j).unwrap();
                    let Some(hit) = first.contact(&second) else { continue };
                    if !admit() {
                        continue;
                    }
                    vehicle.mark_object_contact();
                    let _surface = second.surface;
                    let velocity = vehicle.body().point_velocity(hit.point);
                    let was_attached = p.attached;
                    let closing = (velocity - p.rigid.point_velocity(hit.point)).length();
                    let mut damage = DamageHit::capture(
                        vehicle.body(),
                        hit.point,
                        hit.normal,
                        closing,
                        OtherBody {
                            no_car_effect: spec.no_car_effect,
                            smackable: Some((spec.mass, spec.immobile)),
                            ..Default::default()
                        },
                    );
                    let mut car = contact::material(vehicle.body(), hit.normal);
                    let vehicle_immobile = vehicle.body().spec().objects.immobile;
                    car.immobile = vehicle_immobile || (spec.no_car_effect && !p.attached && !spec.immobile);
                    vehicle.modify_object_hit(&mut car);
                    let prop = contact::parameters(&p.rigid, -hit.normal, spec, p.attached, vehicle_immobile);
                    let relative = vehicle.body().point_velocity(hit.point) - p.rigid.point_velocity(hit.point);
                    let rot = vehicle.body().rotation();
                    let sound = CarContact {
                        body_pair: Some([car_id, u64::from(id)]),
                        sound_profile: 0,
                        vehicle: None,
                        audio_zone: Some(nfsmw_data::sound::CollisionZone::from_local_normal(
                            rot.transpose() * hit.normal,
                        )),
                        detached: false,
                        source: ContactSource::Object,
                        identity: u64::from(id),
                        surface: second.surface,
                        point: hit.point,
                        normal: hit.normal,
                        velocity: relative,
                        delta_v: 0.0,
                        front: hit.normal.dot(rot.z_axis).abs() > hit.normal.dot(rot.x_axis).abs(),
                        bottom: false,
                    };
                    p.object_contact = true;
                    let response = contact::resolve(vehicle.body_mut(), &mut p.rigid, hit, car, prop, Separation::Mass);
                    let Some(response) = response else { continue };
                    p.lifetime.activate(spec);
                    lifetime::track_lifetime(&mut self.live_lifetimes, id);
                    let prop_immobile = response.immobile[1];
                    impact.drag_crash |= !response.immobile[0] && damage.totals_drag_car(vehicle.body());
                    damage.arm = vehicle.body().rotation().transpose() * (hit.point - vehicle.body().position);
                    damage.closing_speed = response.reaction.closing_speed.abs();
                    damage.shock_force = response.reaction.impulse;
                    damage.other.smackable = Some((spec.mass, spec.immobile || (p.attached && prop_immobile)));
                    impact.damage.push(damage.resolved(vehicle.body(), response.notification_delta_v[0], true));
                    if !prop_immobile {
                        impact.smacked.push((id, spec.cost_to_state));
                    }
                    p.attached &= prop_immobile;
                    p.moved |= !prop_immobile;
                    impact.effects.push(impact_effects::RawContact::new(
                        impact_effects::Kind::Object,
                        second.surface,
                        hit.point,
                        hit.normal,
                        relative,
                        response.notification_delta_v[0],
                        vehicle.body().linear_velocity,
                    ));
                    let mut raw = impact_effects::RawContact::new(
                        impact_effects::Kind::Object,
                        first.surface,
                        hit.point,
                        -hit.normal,
                        -relative,
                        response.notification_delta_v[1],
                        p.rigid.linear_velocity,
                    );
                    raw.own_surface = spec.base_surface;
                    raw.detached = was_attached && !p.attached;
                    raw.detached_normal = hit.normal;
                    effects::push(
                        &mut self.effect_contacts,
                        spec.sound_profile,
                        c.effect_owner,
                        &c.effect_lifetime,
                        raw,
                    );
                    let delta_v = response.notification_delta_v[0];
                    impact.sounds.push(CarContact { delta_v, ..sound });
                    if spec.sound_profile != 0 {
                        self.sound_contacts.push(CarContact {
                            sound_profile: spec.sound_profile,
                            vehicle: None,
                            audio_zone: Some(nfsmw_data::sound::CollisionZone::from_local_normal(
                                p.rigid.rotation().transpose() * -hit.normal,
                            )),
                            detached: was_attached && !p.attached,
                            surface: first.surface,
                            normal: -hit.normal,
                            velocity: -relative,
                            delta_v: response.notification_delta_v[1],
                            front: false,
                            ..sound
                        });
                    }
                    let kind = match prop_immobile {
                        true => ContactKind::PropRigid,
                        false => ContactKind::PropMovable,
                    };
                    impact.impulse = impact.impulse.max(delta_v * vehicle.body().mass());
                    impact.contacts.push(ContactPoint { point: hit.point, normal: hit.normal, kind });
                    if response.impulse_delta_v[0] > 0.0 {
                        vehicle.notify_object_collision(response.impulse_delta_v[0]);
                    }
                    let speed = response.reaction.closing_speed.abs();
                    let severity = response.notification_delta_v[1];
                    self.contact_event(id, was_attached, speed, severity, Some(player));
                }
            }
            self.regrid(id);
        }
        self.candidate_scratch = ids;
        if pairs.capacity() > 0 {
            self.pair_scratch = pairs;
        }
    }
}
