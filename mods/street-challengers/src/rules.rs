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
    #[serde(default)]
    pub meters: u32,
    #[serde(default)]
    pub outrun: bool,
    #[serde(default)]
    pub hot: bool,
    #[serde(default)]
    pub rare: bool,
    pub cash: u32,
}

#[derive(Deserialize)]
pub struct Roster {
    pub driver: Vec<Driver>,
}

impl Driver {
    pub fn valid(&self) -> bool {
        !self.name.is_empty()
            && self.name.len() <= 18
            && !self.label.is_empty()
            && self.label.len() <= 24
            && !self.car.is_empty()
            && self.car.len() <= 64
            && self.car.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
            && (0.0..=1.0).contains(&self.skill)
            && (self.outrun || (600..=5000).contains(&self.meters))
    }

    pub fn offset(&self) -> f32 {
        match self.approach {
            Approach::Cruise => 92.,
            Approach::Flash => -48.,
            Approach::Pass => -64.,
        }
    }

    pub fn pace(&self, speed: f32, gap: f32, offered: f32) -> f32 {
        let pace = match self.approach {
            Approach::Cruise => (speed * 0.68).clamp(10., 23.),
            Approach::Flash => speed + ((gap - 12.) * 0.4).clamp(-5., 14.),
            Approach::Pass if offered < 2. => speed + 12.,
            Approach::Pass => speed + 1.,
        };
        pace.clamp(6., 62.)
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

    pub fn kind(&self) -> &'static str {
        match self.outrun {
            true => "Outrun 300 m",
            false => "Sprint",
        }
    }

    pub fn route(&self) -> f32 {
        match self.outrun {
            true => 3600.,
            false => self.meters as f32,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ResultLine {
    Win,
    Loss,
    Draw,
}

/// Only progress along the road counts. Cutting across a bend is fine on rejoining.
/// An outrun is a race for a lead, never awarded for touching the GPS destination.
pub fn score(outrun: bool, s: &RoadState, seconds: f32, away: f32) -> Option<ResultLine> {
    use ResultLine::*;
    if !outrun && s.crossed != 0 {
        return Some(match s.crossed {
            1 => Win,
            _ => Loss,
        });
    }
    if away > 8. {
        return Some(Loss);
    }
    if !outrun {
        return (seconds > 180.).then_some(Draw);
    }
    let lead = s.progress[0] - s.progress[1];
    if s.deviation[0] < 35. && lead >= 300. {
        return Some(Win);
    }
    if lead <= -300. {
        return Some(Loss);
    }
    (seconds >= 60. || s.crossed != 0).then_some(Draw)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn included_roster_has_both_modes_and_valid_terms() {
        let r: Roster = toml::from_str(include_str!("../presets/racers.toml")).unwrap();
        assert_eq!(r.driver.len(), 7);
        assert!(r.driver.iter().all(Driver::valid));
        assert!(r.driver.iter().any(|d| d.outrun && d.hot));
        assert!(r.driver.iter().any(|d| !d.hot && !d.outrun));
    }
    #[test]
    fn a_shortcut_must_rejoin_and_outrun_has_no_finish_win() {
        use ResultLine::*;
        let mut s = RoadState { progress: [420., 120.], deviation: [50., 0.], ..Default::default() };
        assert_eq!(score(true, &s, 20., 2.), None);
        s.deviation[0] = 0.;
        assert_eq!(score(true, &s, 22., 0.), Some(Win));
        s.progress.swap(0, 1);
        assert_eq!(score(true, &s, 22., 0.), Some(Loss));
        s.progress = [420., 400.];
        s.crossed = 1;
        assert_eq!(score(true, &s, 25., 0.), Some(Draw));
        assert_eq!(score(false, &s, 25., 0.), Some(Win));
        s.crossed = 0;
        assert_eq!(score(false, &s, 30., 9.), Some(Loss));
    }
}
