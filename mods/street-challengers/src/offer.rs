//! Keep the same driver available through a short separation. The card
//! has separate entry and exit distances so it won't flicker at the edge.
use super::*;
use std::io::Write;

const SHOW: f32 = 45.;
const HIDE: f32 = 75.;
const FAR: f32 = 180.;
const DROP_SECONDS: f32 = 5.;
const FOLLOW_SECONDS: f32 = 30.;

#[derive(Default)]
pub(super) struct Offer {
    pub age: f32,
    pub windows: u32,
    visible: bool,
    pacing: f32,
    separated: f32,
    far: f32,
    gap: f32,
    ahead: f32,
    speed: f32,
    ended: bool,
    reason: Option<&'static str>,
}

impl Offer {
    fn update(&mut self, s: RoadState) {
        self.age += s.dt;
        self.gap = s.gap;
        self.ahead = s.ahead;
        self.speed = s.speed;
        let limit = if self.windows == 0 { 390. } else { FAR };
        self.far = if s.gap > limit { self.far + s.dt } else { 0. };
        if self.far >= DROP_SECONDS {
            self.reason = Some("dropped away");
            return;
        }
        if !self.visible && s.gap <= SHOW {
            self.visible = true;
            self.windows += 1;
            self.pacing = 0.;
        }
        if self.windows == 0 {
            if self.age >= 65. {
                self.reason = Some("approach timed out");
            }
            return;
        }
        if s.gap > HIDE {
            self.visible = false;
        }
        if self.visible {
            self.separated = 0.;
            self.pacing += s.dt;
            return;
        }
        self.separated += s.dt;
        if self.separated >= FOLLOW_SECONDS {
            self.reason = Some("no return");
        }
    }

    pub fn finish(&mut self, ctx: &Ctx, driver: &str, reason: &str) {
        if self.ended {
            return;
        }
        self.ended = true;
        let reason = self.reason.unwrap_or(reason);
        let line = format!(
            "offer {driver}: {reason}, windows={}, age={:.1}s, apart={:.1}s, gap={:.0}m, ahead={:.0}m, player={:.1}m/s",
            self.windows, self.age, self.separated, self.gap, self.ahead, self.speed
        );
        record(ctx, &line);
    }
}

pub(super) fn record(ctx: &Ctx, line: &str) {
    // The release game compiles out Info. Emit only one line per outcome.
    let line = line.replace(['\n', '\r'], " ");
    ctx.log(Level::Warn, &line);
    let Some(dir) = std::env::var_os("NFSMW_ROAD_LOG_DIR").filter(|p| !p.is_empty()) else { return };
    let dir = std::path::PathBuf::from(dir);
    if std::fs::create_dir_all(&dir).is_ok()
        && let Ok(mut log) = std::fs::OpenOptions::new().create(true).append(true).open(dir.join("offers.log"))
    {
        let stamp = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_millis();
        let _ = writeln!(log, "{stamp} {line}");
    }
}

impl Encounter {
    pub(super) fn cruise(&mut self, s: RoadState, go: bool) -> RoadOrder {
        let d = &self.driver;
        let offer = &mut self.offer;
        // Interact was sampled against the previous frame's visible card.
        let pressed = offer.visible && s.accepted != 0;
        offer.update(s);
        if offer.reason.is_some() && !pressed {
            return RoadOrder::new(order::CLEAR);
        }
        let mut c = RoadOrder::new(order::CRUISE);
        c.speed = match offer.windows {
            0 => d.pace(s.speed, s.ahead, 0.),
            // Stop trying to catch a player who has pulled away. Leave
            // room for someone following behind to close the gap instead.
            _ if offer.pacing >= d.seconds_to_accept => 25.,
            _ if !offer.visible && s.ahead < 0. => 23.,
            _ if !offer.visible => d.pace(s.speed, s.ahead, 6.).clamp(6., 23.),
            _ => d.pace(s.speed, s.ahead, offer.pacing),
        };
        if !offer.visible && !pressed {
            return c;
        }
        if offer.windows == 1 {
            c.lights = d.lights(offer.pacing);
        }
        let tag = match self.rematch {
            true => "Rematch / ",
            false => "",
        };
        c.title = name(&format!("{tag}{} / {} / {}", d.name, d.label, d.kind()));
        c.line = name(&format!("{}  -  Enter / D-pad Up", self.stake(s)));
        if s.accepted != 0 || go {
            c.action = order::START;
            c.meters = d.meters as f32;
            c.avoid = d.avoid;
            c.extra_avoid = d.extra_avoid;
            c.turn_penalty = d.turn_penalty;
            c.blocked = d.blocked;
            c.recovery_delay = 12.;
            c.countdown = 3.;
            c.stake = d.stake;
            c.cash = d.cash;
            c.heat = d.heat;
            c.base_boost = d.base_boost;
            [c.catch_up, c.ease_off] = d.assistance(0., 0.);
            c.lights = 0;
            c.title = name(&format!("{} / {}", d.name, d.kind()));
            c.line = name("Line up");
        }
        c
    }
}
