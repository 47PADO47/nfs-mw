//! Cars available before an ordinary roadblock picks its layout. See ai-pursuit-roadblocks.md §2.2.
//! An entry stands for one idle car, even when several share a model. Only the placed cars leave the reserve.

use blackbox_roads::RandomSource;
use glam::Vec3;

use crate::scenes::world::ai::TrafficWorld;

#[derive(Default)]
pub(in crate::scenes::world::ai) struct Reserve(Vec<String>);

impl Reserve {
    pub(in crate::scenes::world::ai) fn retire(&mut self, name: &str) {
        self.0.push(name.to_owned());
    }

    pub(in crate::scenes::world::ai) fn activate(&mut self, name: &str) {
        if let Some(i) = self.0.iter().position(|n| n.eq_ignore_ascii_case(name)) {
            self.0.remove(i);
        }
    }
}

pub(super) struct Supply {
    pub(super) models: Vec<usize>,
    transfers: Vec<u32>,
}

impl Supply {
    /// Inactive cars precede transfers. Do not remove a patrol if the layout needs fewer cars.
    pub(super) fn use_slots(mut self, count: usize) -> (Vec<usize>, Vec<u32>) {
        let inactive = self.models.len() - self.transfers.len();
        self.models.truncate(count);
        self.transfers.truncate(count.saturating_sub(inactive));
        (self.models, self.transfers)
    }
}

/// One ticket per requested car. The heat row's spawn chance is a different decision.
fn fresh(choices: &[(usize, u32)], rng: &mut impl RandomSource) -> Option<usize> {
    let total = choices.iter().map(|&(_, count)| count as usize).sum();
    if total == 0 {
        return None;
    }
    let draw = rng.index(total);
    let mut end = 0;
    for &(model, count) in choices {
        end += count as usize;
        if draw < end {
            return Some(model);
        }
    }
    None
}

impl TrafficWorld {
    pub(super) fn roadblock_supply(&mut self, view: Vec3, asked: usize) -> Result<Supply, String> {
        let loaded = |name: &str| self.cop_models.iter().position(|m| m.model.name.eq_ignore_ascii_case(name));
        let mut choices: Vec<_> = self
            .pursuit
            .iter()
            .flat_map(|p| p.wave())
            .filter_map(|(name, count, _)| Some((loaded(name)?, count)))
            .collect();
        if choices.is_empty()
            && let Some(base) = loaded("copmidsize")
        {
            choices.push((base, 1));
        }
        let reserve = &mut self.roadblocks.reserve;
        let mut models: Vec<_> = reserve
            .0
            .iter()
            .filter_map(|name| loaded(name))
            .filter(|model| choices.iter().any(|(index, _)| index == model))
            .take(asked)
            .collect();
        let mut transfers = Vec::new();
        if models.len() < asked {
            // The first loading car blocks subsequent requests until the next manager pass.
            if let Some(index) = fresh(&choices, &mut self.rng.roadblock) {
                reserve.retire(&self.cop_models[index].model.name);
            }
            for candidate in self.steal_candidates(view, asked - models.len()) {
                if let Some(index) = loaded(&candidate.model) {
                    models.push(index);
                    transfers.push(candidate.key);
                }
            }
        }
        if models.len() + 1 < asked {
            return Err("waiting for roadblock cars".into());
        }
        Ok(Supply { models, transfers })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use blackbox_pursuit::roadblock::{NORMAL, SPIKES, cars_asked, pick};

    struct Roll(f32);

    impl RandomSource for Roll {
        fn next_f32(&mut self) -> f32 {
            self.0
        }
    }

    #[test]
    fn fresh_models_share_the_draw_by_requested_count() {
        let models = [(7, 8), (3, 0), (1, 2)];
        for i in 0..10 {
            let model = fresh(&models, &mut Roll((i as f32 + 0.5) / 10.0));
            assert_eq!(model, Some(if i < 8 { 7 } else { 1 }));
        }
        assert_eq!(fresh(&[(7, 0)], &mut Roll(0.0)), None);
        assert_eq!(fresh(&[(4, 1), (6, 3)], &mut Roll(0.25)), Some(6));
    }

    #[test]
    fn unused_transfers_stay_on_the_road() {
        let supply = || Supply { models: vec![0, 1, 2], transfers: vec![11, 12] };
        assert_eq!(supply().use_slots(1), (vec![0], vec![]));
        assert_eq!(supply().use_slots(2), (vec![0, 1], vec![11]));
        assert_eq!(supply().use_slots(3), (vec![0, 1, 2], vec![11, 12]));
    }

    #[test]
    fn the_fourth_car_can_change_a_plain_layout_at_the_same_width() {
        let width = 10.52;
        assert_eq!(cars_asked(width), 4);
        assert_eq!(pick(&NORMAL, width, 3).unwrap().cars, 2);
        assert_eq!(pick(&NORMAL, width, 4).unwrap().cars, 4);
        assert_eq!(pick(&SPIKES, width, 3).unwrap().cars, 1);
    }
}
