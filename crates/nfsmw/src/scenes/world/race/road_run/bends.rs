//! Cost of tight bends after a fast approach. Sample the rival's
//! driving line, which can differ from the main road shown by GPS.
use super::*;
use blackbox_roads::RoadNetwork;

pub(super) fn turns(net: &RoadNetwork, route: &Route) -> u32 {
    let mut count = 0;
    let mut next = 130;
    let mut headings = [Vec3::ZERO; 3];
    for (i, d) in (0..route.length as u32).step_by(10).enumerate() {
        let Some((_, forward)) = route.point_at(net, d as f32) else { continue };
        let before = std::mem::replace(&mut headings[i % 3], forward);
        if d < next || before.dot(forward) > 70f32.to_radians().cos() {
            continue;
        }
        let Some((a, _)) = route.point_at(net, (d - 130) as f32) else { continue };
        let Some((b, _)) = route.point_at(net, (d - 30) as f32) else { continue };
        if a.distance(b) >= 90. {
            count += 1;
            next = d + 60;
        }
    }
    count
}

#[cfg(test)]
impl WorldScene {
    pub(in crate::scenes::world) fn survey_road_turns(&mut self) {
        let heading = -0.5951278f32;
        let origin = Goal {
            position: Vec3::new(-538.78467, 89.6946, 1702.0825),
            forward: Vec3::new(-heading.sin(), 0., heading.cos()),
        };
        let mut order = RoadOrder::new(order::START);
        order.meters = 12900.;
        order.blocked = [[4268, 1], [3665, 3], [1228, 3]];
        order.avoid = [[4800., 930., 200.], [2755., 2195., 150.]];
        let (_, base) = self.road_course(&order, origin).unwrap();
        let net = self.traffic.as_ref().unwrap().road_graph().0;
        let mut starts = vec![origin];
        for d in (300..base.length as u32).step_by(500) {
            let (position, forward) = base.point_at(net, d as f32).unwrap();
            starts.extend([Goal { position, forward }, Goal { position, forward: -forward }]);
        }
        let mut counts = [0; 2];
        let mut totals = [0; 2];
        let mut samples = 0;
        let mut alternative = order;
        alternative.extra_avoid = [2044., 1582., 60.];
        alternative.turn_penalty = 3.;
        for (i, start) in starts.into_iter().enumerate() {
            let Some((_, old)) = self.road_course(&order, start) else { continue };
            let (_, new) = self.road_course(&alternative, start).unwrap();
            let net = self.traffic.as_ref().unwrap().road_graph().0;
            let bends = [turns(net, &old), turns(net, &new)];
            if i == 0 {
                assert!(old.steps.iter().any(|s| s.segment == 5981));
                assert!(!new.steps.iter().any(|s| s.segment == 5981));
                println!("fork: {:.1} to {:.1} m, bends {bends:?}", old.length, new.length);
            }
            samples += 1;
            for (counter, number) in totals.iter_mut().zip(bends) {
                *counter += number;
            }
            for (counter, number) in counts.iter_mut().zip(bends) {
                *counter += usize::from(number > 0);
            }
        }
        println!("sharp turns on {} of {samples} courses before and {} after, bends {totals:?}", counts[0], counts[1]);
        assert!(samples >= 20 && counts[1] <= counts[0]);
    }
}
