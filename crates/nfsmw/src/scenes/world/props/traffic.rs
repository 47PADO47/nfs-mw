//! Scenery registered with the traffic navigator. See docs/specs/ai-traffic-obstacles.md.

use super::PropWorld;
use blackbox_roads::{Body, DEFAULT_AVOID_RADIUS};
use glam::{Vec2, Vec3};

impl PropWorld {
    /// Append to the vehicle snapshot, keeping vehicle indices and the parallel radius list aligned.
    pub fn append_traffic_obstacles(&self, bodies: &mut Vec<(Body, bool)>, radii: &mut Vec<f32>) {
        let mut obstacles: Vec<_> = self
            .colliders
            .iter()
            .filter_map(|(&id, c)| {
                if !c.collidable || !c.shape.dynamics.as_ref()?.ai_avoidable || self.hidden(id) {
                    return None;
                }
                let body = c.body.as_ref()?;
                (!body.lifetime.sinking).then_some((id, body))
            })
            .collect();
        obstacles.sort_unstable_by_key(|&(id, _)| id);
        let horizontal = |v: Vec3| Vec2::new(v.x, v.z);
        for (_, prop) in obstacles {
            let rigid = &prop.rigid;
            let half = rigid.dimension();
            let rotation = rigid.rotation();
            let radius = match prop.moved {
                true => rigid.radius(),
                false => horizontal(rotation * half).length(),
            };
            if radius <= 0.0 {
                continue;
            }
            let body = Body {
                position: rigid.position,
                velocity: rigid.linear_velocity,
                forward: horizontal(rotation.z_axis).normalize_or_zero(),
                half_width: half.x,
                half_length: half.z,
            };
            radii.resize(bodies.len(), DEFAULT_AVOID_RADIUS);
            bodies.push((body, false));
            radii.push(radius);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;

    #[test]
    fn traffic_sees_placed_supports_independently_of_the_camera() {
        let mut placed = [1, 2].map(|id| super::super::tests::placement(id, Vec3::Z * id as f32, 100.0, false, 0.0));
        for (i, p) in placed.iter_mut().enumerate() {
            let shape = Arc::make_mut(p.prop.as_mut().unwrap());
            let spec = Arc::make_mut(shape.dynamics.as_mut().unwrap());
            spec.camera_avoidable = i == 0;
            spec.ai_avoidable = i == 1;
        }
        let mut props = PropWorld::default();
        props.add_tile(0, &mut placed);
        let id = placed[1].prop_id;
        let mut bodies = Vec::new();
        let mut radii = Vec::new();
        props.append_traffic_obstacles(&mut bodies, &mut radii);
        assert_eq!(bodies.len(), 1);
        assert_eq!(bodies[0].0.position, props.colliders[&id].body.as_ref().unwrap().rigid.position);
        assert!((radii[0] - 0.5_f32.sqrt()).abs() < 1e-5);
        radii.clear();
        props.append_traffic_obstacles(&mut bodies, &mut radii);
        assert_eq!(radii[0], DEFAULT_AVOID_RADIUS);
        assert_eq!(radii.len(), 2);
        props.knock(id);
        props.append_traffic_obstacles(&mut bodies, &mut radii);
        assert_eq!(bodies.len(), 2);
    }
}
