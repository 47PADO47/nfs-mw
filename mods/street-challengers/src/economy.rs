//! Cash in the offer is net. The game writes only the signed outcome at settlement.
use super::rules::Driver;
use nfsmw_modding::abi::road::RoadState;
use serde::Deserialize;

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Schedule {
    pub race_cash: [u32; 15],
    pub heat: [f32; 3],
    pub heat_cap: [f32; 3],
    pub skill: [f32; 3],
    pub boost: [f32; 3],
    pub performance: [f32; 3],
    pub rematch_bonus: u32,
    pub rematch_skill: f32,
}

impl Schedule {
    pub fn valid(&self) -> bool {
        self.race_cash.iter().all(|v| (1..=1_000_000).contains(v))
            && self.heat.iter().all(|v| (0.0..=4.0).contains(v))
            && self.heat_cap.iter().all(|v| (1.0..=5.0).contains(v))
            && self.skill.iter().chain(&self.boost).chain(&self.performance).all(|v| (0.0..=1.5).contains(v))
            && self.rematch_bonus <= 100
            && (0.0..=0.5).contains(&self.rematch_skill)
    }
}

fn band(stage: u32) -> usize {
    match stage {
        11.. => 0,
        6..=10 => 1,
        _ => 2,
    }
}

impl Driver {
    pub fn eligible(&self, s: RoadState) -> bool {
        if s.career == 0 {
            return true;
        }
        let i = band(s.stage);
        s.balance > 0
            && (1..=15).contains(&s.stage)
            && (!self.hot || s.heat + self.schedule.heat[i] <= self.schedule.heat_cap[i])
    }

    pub fn quote(&mut self, s: RoadState, rematch: bool) {
        let config = &self.schedule;
        if s.career != 0 {
            let i = band(s.stage);
            self.skill = (self.skill * config.skill[i]).min(1.);
            self.base_boost = (self.base_boost * config.boost[i]).min(1.);
            self.performance = (self.performance * config.performance[i]).min(1.);
            let base = config.race_cash[(s.stage - 1) as usize];
            let full = (base * self.loss_percent / 100).max(1);
            self.stake = full.min(s.balance);
            let scaled = u64::from(base * self.win_percent / 100) * u64::from(self.stake) / u64::from(full);
            self.cash = (scaled as u32).max(1);
            if self.hot {
                self.heat = config.heat[i];
            }
        }
        if rematch {
            self.skill = (self.skill + config.rematch_skill).min(1.);
            self.base_boost = (self.base_boost + config.rematch_skill).min(1.);
            self.cash += self.cash * config.rematch_bonus / 100;
        }
    }
}
