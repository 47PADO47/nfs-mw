//! Native prop pairs and their per-owner callbacks.

use super::*;

impl PropWorld {
    #[cfg(test)]
    pub(super) fn collide_props(&mut self, active: &[u32]) {
        self.active_scratch.clear();
        self.active_scratch.extend_from_slice(active);
        self.resolve_native_pairs();
    }

    pub(in crate::scenes::world) fn resolve_native_pairs(&mut self) {
        if self.active_scratch.is_empty() {
            return;
        }
        let pairs = self.ordered_pairs(None, &[]);
        for pair in &pairs {
            if let Pair::Props(a, b) = pair.kind {
                self.resolve_prop_pair(a, b);
            }
        }
        self.pair_scratch = pairs;
    }

    pub(super) fn resolve_prop_pair(&mut self, a: u32, b: u32) {
        let (Some(pa), Some(pb)) = (&self.colliders[&a].body, &self.colliders[&b].body) else { return };
        let counts = [contact::shape_count(Some(pa.geometry_frame())), contact::shape_count(Some(pb.geometry_frame()))];
        for i in 0..counts[0] {
            for j in 0..counts[1] {
                let [Some(ca), Some(cb)] = self.colliders.get_disjoint_mut([&a, &b]) else { continue };
                let (Some(pa), Some(pb)) = (&mut ca.body, &mut cb.body) else { continue };
                let (Some(sa), Some(sb)) = (&ca.shape.dynamics, &cb.shape.dynamics) else { continue };
                let first = contact::shape(&pa.rigid, Some(pa.geometry_frame()), i).unwrap();
                let second = contact::shape(&pb.rigid, Some(pb.geometry_frame()), j).unwrap();
                let Some(c) = first.contact(&second) else { continue };
                let attached = [pa.attached, pb.attached];
                let relative = pa.rigid.point_velocity(c.point) - pb.rigid.point_velocity(c.point);
                let ha = contact::parameters(&pa.rigid, c.normal, sa, pa.attached, sb.immobile || pb.attached);
                let hb = contact::parameters(&pb.rigid, -c.normal, sb, pb.attached, sa.immobile || pa.attached);
                pa.object_contact = true;
                pb.object_contact = true;
                let response = contact::resolve(&mut pa.rigid, &mut pb.rigid, c, ha, hb, Separation::NormalSpeed);
                let Some(response) = response else { continue };
                pa.lifetime.activate(sa);
                pb.lifetime.activate(sb);
                lifetime::track_lifetime(&mut self.live_lifetimes, a);
                lifetime::track_lifetime(&mut self.live_lifetimes, b);
                let [ia, ib] = response.immobile;
                pa.attached &= ia;
                pb.attached &= ib;
                for (source, owner, life, rigid, own, surface, normal, velocity, delta, detached) in [
                    (
                        sa.sound_profile,
                        ca.effect_owner,
                        &ca.effect_lifetime,
                        &pa.rigid,
                        first.surface,
                        second.surface,
                        c.normal,
                        relative,
                        response.notification_delta_v[0],
                        attached[0] && !pa.attached,
                    ),
                    (
                        sb.sound_profile,
                        cb.effect_owner,
                        &cb.effect_lifetime,
                        &pb.rigid,
                        second.surface,
                        first.surface,
                        -c.normal,
                        -relative,
                        response.notification_delta_v[1],
                        attached[1] && !pb.attached,
                    ),
                ] {
                    let mut raw = super::super::impact_effects::RawContact::new(
                        super::super::impact_effects::Kind::Object,
                        surface,
                        c.point,
                        normal,
                        velocity,
                        delta,
                        rigid.linear_velocity,
                    );
                    raw.own_surface = own;
                    raw.detached = detached;
                    raw.detached_normal = c.normal;
                    effects::push(&mut self.effect_contacts, source, owner, life, raw);
                }
                sounds::Pair {
                    owners: [(a, sa.sound_profile), (b, sb.sound_profile)],
                    surfaces: [second.surface, first.surface],
                    zones: [
                        nfsmw_data::sound::CollisionZone::from_local_normal(pa.rigid.rotation().transpose() * c.normal),
                        nfsmw_data::sound::CollisionZone::from_local_normal(
                            pb.rigid.rotation().transpose() * -c.normal,
                        ),
                    ],
                    contact: c,
                    velocity: relative,
                    detached: [attached[0] && !pa.attached, attached[1] && !pb.attached],
                }
                .emit(&mut self.sound_contacts, response.notification_delta_v);
                pa.moved |= !ia;
                pb.moved |= !ib;
                let closing = response.reaction.closing_speed.abs();
                self.contact_event(a, attached[0], closing, response.notification_delta_v[0], None);
                self.contact_event(b, attached[1], closing, response.notification_delta_v[1], None);
            }
        }
        self.regrid(a);
        self.regrid(b);
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Pair {
    Props(u32, u32),
    Vehicle(u32),
}

pub(super) struct OrderedPair {
    pub kind: Pair,
    first: f32,
    second: f32,
}

impl OrderedPair {
    fn new(a: f32, b: f32, kind: Pair) -> Self {
        Self { first: a.min(b), second: a.max(b), kind }
    }
}

pub(super) fn extent(frame: BodyGeometryFrame<'_>) -> f32 {
    frame
        .geometry
        .primitives
        .iter()
        .filter(|p| p.collides(blackbox_collision::bounds_flags::PRIM_VS_OBJECTS))
        .map(|p| {
            p.centre.length() + if p.shape == blackbox_collision::Shape::Sphere { p.half.x } else { p.half.length() }
        })
        .fold(0.0, f32::max)
}

fn interleaved(ends: &mut Vec<(f32, usize)>, spans: &[(Vec3, f32)], axis: usize) -> usize {
    ends.clear();
    for (i, &(p, r)) in spans.iter().enumerate() {
        ends.extend([(p[axis] - r, 2 * i), (p[axis] + r, 2 * i + 1)]);
    }
    ends.sort_unstable_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
    // A start immediately followed by an end may close an earlier interval.
    ends.windows(2).filter(|w| w[0].1 % 2 == 0 && w[1].1 != w[0].1 + 1).count()
}

impl PropWorld {
    /// Consume the tick's loose pairs once, interleaved with the first car's contacts.
    pub(super) fn ordered_pairs(&mut self, vehicle: Option<(Vec3, f32)>, ids: &[u32]) -> Vec<OrderedPair> {
        let mut pairs = std::mem::take(&mut self.pair_scratch);
        pairs.clear();
        let mut others = std::mem::take(&mut self.neighbour_scratch);
        let axis = if self.sweep_x { 0 } else { 2 };
        let mut spans = std::mem::take(&mut self.span_scratch);
        spans.clear();
        if let Some((pos, radius)) = vehicle {
            spans.push((pos, radius));
            for &id in ids {
                let Some(b) = &self.colliders[&id].body else { continue };
                let r = extent(b.geometry_frame());
                let p = b.rigid.position;
                pairs.push(OrderedPair::new(pos[axis] - radius, p[axis] - r, Pair::Vehicle(id)));
                if self.active_scratch.binary_search(&id).is_err() {
                    spans.push((p, r));
                }
            }
        }
        for &id in &self.active_scratch {
            let c = &self.colliders[&id];
            if !c.can_collide_with_objects() {
                continue;
            }
            let Some(b) = &c.body else { continue };
            let r = extent(b.geometry_frame());
            let p = b.rigid.position;
            spans.push((p, r));
            self.candidates(&c.physics_bounds(), &mut others);
            for &other in &others {
                if id == other {
                    continue;
                }
                let Some(q) = &self.colliders[&other].body else { continue };
                let a = p[axis] - r;
                let b = q.rigid.position[axis] - extent(q.geometry_frame());
                let kind =
                    if a < b || (a == b && id < other) { Pair::Props(id, other) } else { Pair::Props(other, id) };
                pairs.push(OrderedPair::new(a, b, kind));
            }
        }
        self.active_scratch.clear();
        if spans.len() > 1 {
            let ends = &mut self.endpoint_scratch;
            self.sweep_x = interleaved(ends, &spans, 0) < interleaved(ends, &spans, 2);
        }
        self.span_scratch = spans;
        self.neighbour_scratch = others;
        pairs.sort_unstable_by(|a, b| {
            a.first.total_cmp(&b.first).then(a.second.total_cmp(&b.second)).then(a.kind.cmp(&b.kind))
        });
        pairs.dedup_by_key(|pair| pair.kind);
        pairs
    }
}
