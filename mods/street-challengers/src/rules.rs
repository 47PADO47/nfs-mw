use nfsmw_modding::abi::road::RoadState;
use serde::Deserialize;

#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Approach {
    Cruise,
    Flash,
    Pass,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Driver {
    pub name: String,
    pub car: String,
    pub label: String,
    pub approach: Approach,
    pub skill: f32,
    pub performance: f32,
    pub style: u32,
    #[serde(skip)]
    pub avoid: [[f32; 3]; 2],
    #[serde(skip)]
    pub blocked: [[u16; 2]; 3],
    #[serde(skip)]
    pub extra_avoid: [f32; 3],
    #[serde(skip)]
    pub turn_penalty: f32,
    #[serde(default = "career_strength")]
    pub catch_up: f32,
    #[serde(default = "career_strength")]
    pub ease_off: f32,
    #[serde(default)]
    pub base_boost: f32,
    pub seconds_to_accept: f32,
    pub meters: u32,
    #[serde(default)]
    pub outrun_gap: u32,
    #[serde(default)]
    pub hot: bool,
    #[serde(default)]
    pub rare: bool,
    pub win_percent: u32,
    pub loss_percent: u32,
    #[serde(skip)]
    pub cash: u32,
    #[serde(skip)]
    pub stake: u32,
    #[serde(skip)]
    pub heat: f32,
    #[serde(skip)]
    pub schedule: super::economy::Schedule,
}

#[derive(Deserialize)]
pub struct Roster {
    pub difficulty: f32,
    pub schedule: super::economy::Schedule,
    #[serde(default)]
    pub avoid: [[f32; 3]; 2],
    #[serde(default)]
    pub blocked: [[u16; 2]; 3],
    pub extra_avoid: [f32; 3],
    pub turn_penalty: f32,
    pub driver: Vec<Driver>,
}

impl Roster {
    pub fn drivers(mut self) -> Option<Vec<Driver>> {
        if !self.schedule.valid()
            || !(0.1..=1.5).contains(&self.difficulty)
            || self.driver.is_empty()
            || !self.driver.iter().all(Driver::valid)
        {
            return None;
        }
        if !(0.0..=10.).contains(&self.turn_penalty)
            || !self
                .avoid
                .iter()
                .chain([&self.extra_avoid])
                .all(|[x, y, r]| x.is_finite() && y.is_finite() && (0.0..=2000.).contains(r))
        {
            return None;
        }
        if self.blocked.iter().any(|&[_, mask]| mask > 3) {
            return None;
        }
        for driver in &mut self.driver {
            driver.schedule = self.schedule.clone();
            driver.avoid = self.avoid;
            driver.blocked = self.blocked;
            driver.extra_avoid = self.extra_avoid;
            driver.turn_penalty = self.turn_penalty;
            driver.base_boost = (driver.base_boost * self.difficulty).min(1.);
            driver.skill = (driver.skill * self.difficulty).min(1.);
        }
        Some(self.driver)
    }
}

fn career_strength() -> f32 {
    1.
}

impl Driver {
    pub fn assistance(&self, time: f32, lead: f32) -> [f32; 2] {
        let scale = if self.outrun_gap == 0 {
            1.
        } else {
            // Let the two cars break contact. Neither direction is helped after the opening minute.
            (1. - (time / 60.).max(lead.abs() * 4. / self.outrun_gap as f32)).clamp(0., 1.)
        };
        [self.catch_up * scale, self.ease_off * scale]
    }

    pub fn valid(&self) -> bool {
        !self.name.is_empty()
            && self.name.len() <= 18
            && !self.label.is_empty()
            && self.label.len() <= 24
            && !self.car.is_empty()
            && self.car.len() <= 64
            && self.car.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
            && (0.0..=1.0).contains(&self.skill)
            && (0.0..=1.0).contains(&self.performance)
            && (0.0..=1.0).contains(&self.catch_up)
            && (0.0..=1.0).contains(&self.ease_off)
            && (0.0..=1.0).contains(&self.base_boost)
            && (1..=500).contains(&self.win_percent)
            && (1..=200).contains(&self.loss_percent)
            && (1..=8).contains(&self.style)
            && (5.0..=45.0).contains(&self.seconds_to_accept)
            && (1000..=16000).contains(&self.meters)
            && self.outrun_gap < self.meters / 2
    }

    pub fn offset(&self) -> f32 {
        match self.approach {
            Approach::Cruise => 92.,
            Approach::Flash => -48.,
            Approach::Pass => -64.,
        }
    }

    /// Close from either side. Match the player's speed at the desired longitudinal offset.
    pub fn pace(&self, speed: f32, ahead: f32, offered: f32) -> f32 {
        let target = match self.approach {
            Approach::Cruise if offered == 0. && ahead > 0. => return (speed * 0.68).clamp(10., 23.),
            Approach::Flash if offered < 5. => -11.,
            Approach::Pass => 7.,
            _ => 2.,
        };
        (speed + ((target - ahead) * 0.43).clamp(-12., 19.)).clamp(1.5, 85.)
    }

    pub fn lights(&self, t: f32) -> u32 {
        if matches!(self.approach, Approach::Cruise) || t > 1.2 {
            return 0;
        }
        match (t * 5.) as u32 {
            1 | 3 | 5 => 2,
            _ => 1,
        }
    }

    pub fn kind(&self) -> String {
        match self.outrun_gap {
            0 => "Sprint".into(),
            gap => format!("Outrun {gap} m"),
        }
    }
}

pub const OUTRUN_LIMIT: f32 = 210.;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ResultLine {
    Win,
    Loss,
    Draw,
}

/// Only progress along the road counts. Cutting across a bend is fine on rejoining.
/// An outrun is a race for a lead, never awarded for touching the GPS destination.
pub fn score(gap: u32, s: &RoadState, seconds: f32, away: f32) -> Option<ResultLine> {
    use ResultLine::*;
    if gap == 0 && s.crossed != 0 {
        return Some(match s.crossed {
            1 => Win,
            _ => Loss,
        });
    }
    // Missing a route marker is not a finish. A prolonged departure
    // cancels the offer without awarding either driver the stakes.
    if away >= 60. {
        return Some(Draw);
    }
    if gap == 0 {
        return (seconds > 420.).then_some(Draw);
    }
    let lead = s.progress[0] - s.progress[1];
    if s.wrong_level & 1 == 0 && s.deviation[0] < 35. && lead >= gap as f32 {
        return Some(Win);
    }
    if s.wrong_level & 2 == 0 && lead <= -(gap as f32) {
        return Some(Loss);
    }
    (seconds >= OUTRUN_LIMIT || s.crossed != 0).then_some(Draw)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn included_roster_has_both_modes_and_valid_terms() {
        let r: Roster = toml::from_str(include_str!("../presets/racers.toml")).unwrap();
        assert_eq!(r.driver.len(), 7);
        assert!(r.driver.iter().all(Driver::valid));
        assert!(r.driver.iter().any(|d| d.outrun_gap > 0 && d.hot));
        assert!(r.driver.iter().any(|d| !d.hot && d.outrun_gap == 0));
    }
    #[test]
    fn a_shortcut_must_rejoin_and_outrun_has_no_finish_win() {
        use ResultLine::*;
        let mut s = RoadState { progress: [745., 120.], deviation: [50., 0.], ..Default::default() };
        assert_eq!(score(625, &s, 20., 2.), None);
        s.deviation[0] = 0.;
        assert_eq!(score(625, &s, 22., 0.), Some(Win));
        s.progress.swap(0, 1);
        assert_eq!(score(625, &s, 22., 0.), Some(Loss));
        s.progress = [420., 400.];
        s.crossed = 1;
        assert_eq!(score(625, &s, 25., 0.), Some(Draw));
        assert_eq!(score(0, &s, 25., 0.), Some(Win));
        s.crossed = 0;
        assert_eq!(score(0, &s, 30., 9.), None);
        assert_eq!(score(0, &s, 85., 60.), Some(Draw));
    }
}
