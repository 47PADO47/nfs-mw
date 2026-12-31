//! A single free-roam encounter, driven by the host's scene tick.
mod economy;
mod offer;
mod rules;
#[cfg(test)]
mod tests;

use blackbox_modding::sdk::{Ctx, Error, Event, Level, MessageStyle, Mod, ModResult, SettingValue, declare_mod};
use nfsmw_modding::abi::{
    BbName,
    road::{RoadOrder, RoadState, order, phase},
};
use nfsmw_modding::sdk::{NfsmwExt, Races};
use rules::{Driver, ResultLine, Roster, score};
use std::cell::RefCell;
use std::rc::Rc;
use std::time::{SystemTime, UNIX_EPOCH};

const ENABLED: &str = "street_challengers_enabled";
const INTERVAL: &str = "street_challengers_interval";

#[derive(Default)]
struct Console {
    now: Option<String>,
    go: bool,
    decline: bool,
    status: String,
    last_result: String,
}

impl Console {
    fn command(&mut self, words: &[&str]) -> String {
        match words {
            ["status"] => format!("{} {}", self.status, self.last_result),
            ["decline"] => {
                self.decline = true;
                "Passing on this offer".into()
            }
            ["go"] => {
                self.go = true;
                "Accepting the current offer".into()
            }
            [] | [_] => {
                self.now = Some(words.first().copied().unwrap_or_default().to_owned());
                "Calling a driver on the next open road".into()
            }
            _ => "challenger [name | go | status]".into(),
        }
    }
}

struct Encounter {
    driver: Driver,
    index: usize,
    forced: bool,
    rematch: bool,
    fallback: bool,
    offer: offer::Offer,
    time: f32,
    away: f32,
    last_progress: f32,
    result: Option<ResultLine>,
}

impl Encounter {
    fn spawn(&self, s: RoadState) -> RoadOrder {
        let d = &self.driver;
        let mut c = RoadOrder::new(order::SPAWN);
        c.car = name(&d.car);
        c.skill = d.skill;
        c.performance = d.performance;
        c.style = d.style;
        c.marker_radius = 120.;
        c.offset = match self.forced {
            true => -30.,
            false => d.offset(),
        };
        c.speed = d.pace(s.speed, c.offset, 0.);
        c
    }

    fn stake(&self, s: RoadState) -> String {
        if s.career == 0 {
            return "Practice".into();
        }
        let d = &self.driver;
        format!("Win ${} / Lose ${} / +{} heat", d.cash, d.stake, d.heat)
    }

    fn race(&mut self, s: RoadState) -> RoadOrder {
        if s.countdown > 0. {
            let mut c = RoadOrder::new(order::DISPLAY);
            c.title = name(&format!("{} / {}", self.driver.name, self.driver.kind()));
            c.line = name(match (s.countdown > 3., self.driver.stake > 0) {
                (true, _) => "Line up",
                (_, true) => "Quit after GO and lose your stake",
                _ => "Follow the route",
            });
            return c;
        }
        self.time += s.dt;
        // A parallel road or an unmarked shortcut is still a valid way to
        // the finish. Warn only when the player is also making no headway.
        self.away += s.dt;
        let wrong_level = s.wrong_level & 1 != 0;
        if !wrong_level && (s.deviation[0] <= 110. || s.progress[0] >= self.last_progress + 12.) {
            self.last_progress = s.progress[0];
            self.away = 0.;
        }
        let d = &self.driver;
        if let Some(result) = score(d.outrun_gap, &s, self.time, self.away) {
            self.result = Some(result);
            let mut c = RoadOrder::new(order::FINISH);
            c.line = name(&self.result_text(s.career != 0));
            if result == ResultLine::Win {
                c.cash = d.cash;
            }
            if result == ResultLine::Loss {
                c.stake = d.stake;
            }
            if result != ResultLine::Draw {
                c.heat = d.heat;
            }
            return c;
        }
        let mut c = RoadOrder::new(order::DISPLAY);
        c.title = name(&format!("{} / {}", d.name, d.kind()));
        let lead = s.progress[0] - s.progress[1];
        [c.catch_up, c.ease_off] = d.assistance(self.time, lead);
        let line = match (self.away >= 2., d.outrun_gap != 0) {
            (true, _) if wrong_level => format!("Wrong level / Rejoin in {:.0} s", (60. - self.away).ceil()),
            (true, _) => format!("Rejoin in {:.0} s or draw", (60. - self.away).ceil()),
            (_, true) => format!("{lead:+.0} m   /   {:.0} s left", (rules::OUTRUN_LIMIT - self.time).ceil()),
            _ => format!("{:.0} m left   /   {lead:+.0} m", s.length - s.progress[0]),
        };
        c.line = name(&line);
        c
    }

    fn result_text(&self, career: bool) -> String {
        let d = &self.driver;
        let risk = match career && d.heat > 0. {
            true => format!(" / +{} heat", d.heat),
            false => String::new(),
        };
        match self.result {
            Some(ResultLine::Win) if career => format!("Won ${}{risk}", self.driver.cash),
            Some(ResultLine::Win) => "Practice win".into(),
            Some(ResultLine::Loss) if career => format!("Lost ${}{risk}", d.stake),
            Some(ResultLine::Loss) => format!("{} wins", d.name),
            _ => "Draw".into(),
        }
    }
}

fn name(s: &str) -> BbName {
    BbName::new(s).unwrap_or(BbName::EMPTY)
}

fn tell(ctx: &Ctx, text: &str) {
    if let Some(hud) = ctx.hud() {
        let _ = hud.message(text, MessageStyle::Info, 3.);
    }
}

pub struct Challengers {
    roster: Vec<Driver>,
    console: Rc<RefCell<Console>>,
    seed: u64,
    active: Option<Encounter>,
    elapsed: f32,
    cooldown: f32,
    rematch: Option<usize>,
    last: Option<usize>,
}

impl Challengers {
    fn roll(&mut self) -> usize {
        self.seed = self.seed.wrapping_mul(6364136223846793005).wrapping_add(1);
        (self.seed >> 32) as usize
    }

    fn choose(&mut self, requested: Option<String>, s: RoadState) -> Option<Encounter> {
        let forced = requested.is_some();
        let rare = self.roll().is_multiple_of(18);
        let eligible = |d: &Driver| d.eligible(s);
        let again = self.rematch.filter(|&i| eligible(&self.roster[i]) && self.last != Some(i));
        let index = match requested.as_deref() {
            Some("") => 0,
            Some(who) => self.roster.iter().position(|d| d.name.eq_ignore_ascii_case(who))?,
            None if again.is_some() => again?,
            None => {
                let mut pool: Vec<_> = self
                    .roster
                    .iter()
                    .enumerate()
                    .filter(|(i, d)| eligible(d) && Some(*i) != self.last && d.rare == rare)
                    .map(|(i, _)| i)
                    .collect();
                if pool.is_empty() {
                    pool.extend(self.roster.iter().position(eligible));
                }
                if pool.is_empty() {
                    return None;
                }
                pool[self.roll() % pool.len()]
            }
        };
        let mut driver = self.roster[index].clone();
        if !eligible(&driver) {
            return None;
        }
        let rematch = self.rematch == Some(index);
        driver.quote(s, rematch);
        if rematch {
            self.rematch = None;
        }
        self.last = Some(index);
        Some(Encounter {
            driver,
            index,
            rematch,
            forced,
            fallback: false,
            offer: offer::Offer::default(),
            time: 0.,
            away: 0.,
            last_progress: 0.,
            result: None,
        })
    }

    fn retire(&mut self) {
        self.console.borrow_mut().go = false;
        if self.active.take().is_some() {
            self.cooldown = 1. + (self.roll() % 31) as f32 / 100.;
            self.elapsed = 0.;
        }
    }

    fn tick(&mut self, ctx: &Ctx, races: Races, s: RoadState) -> ModResult<()> {
        let settings = ctx.settings().ok_or(Error::Unsupported)?;
        let enabled = settings.get(ENABLED)? == "on";
        let mut console = self.console.borrow_mut();
        let who = self.active.as_ref().map_or("-", |a| a.driver.name.as_str());
        console.status = format!(
            "{who} phase {} / gap {:.0} / road {:.0} vs {:.0} of {:.0} / heat {:.1} / career {} / wait {:.0}",
            s.phase, s.gap, s.progress[0], s.progress[1], s.length, s.heat, s.career, self.elapsed
        );
        let go = std::mem::take(&mut console.go);
        let decline = std::mem::take(&mut console.decline);
        drop(console);
        if let Some(a) = self.active.as_mut() {
            let reason = match s.phase {
                _ if !enabled => "disabled",
                phase::CRUISING if decline => "declined",
                phase::BLOCKED => "free roam blocked",
                phase::BUSY => "driver slot busy",
                phase::DEPARTING => "driver departing",
                phase::READY if !a.fallback || a.offer.age > 0. => "driver released",
                phase::FAILED if a.offer.age > 0. || a.fallback || a.driver.car == "GTI" => "driver unavailable",
                _ => "",
            };
            if !reason.is_empty() {
                a.offer.finish(ctx, &a.driver.name, reason);
            }
        }
        if decline && s.phase == phase::CRUISING {
            return races.road_order(&RoadOrder::new(order::CLEAR));
        }
        if !enabled || matches!(s.phase, phase::BLOCKED | phase::BUSY | phase::DEPARTING) {
            if !enabled {
                self.console.borrow_mut().now = None;
                if self.active.is_some() {
                    let _ = races.road_order(&RoadOrder::new(order::CLEAR));
                }
            }
            self.retire();
            return Ok(());
        }
        if s.phase == phase::READY {
            if let Some(a) = self.active.as_ref().filter(|a| a.fallback && a.offer.age == 0.) {
                return races.road_order(&a.spawn(s));
            }
            self.retire();
            if s.speed >= 7. {
                self.elapsed += s.dt;
            }
            let interval = match settings.get(INTERVAL)?.as_str() {
                "often" => 120.,
                "rarely" => 600.,
                _ => 300.,
            };
            let request = self.console.borrow_mut().now.take();
            if s.career != 0 && s.balance == 0 {
                if request.is_some() {
                    tell(ctx, "Need cash to race");
                }
                return Ok(());
            }
            if request.is_none() && (self.elapsed < interval * self.cooldown || s.speed < 7.) {
                return Ok(());
            }
            let Some(encounter) = self.choose(request, s) else {
                tell(ctx, "Driver unavailable");
                self.elapsed = 0.;
                return Ok(());
            };
            races.road_order(&encounter.spawn(s))?;
            self.active = Some(encounter);
            return Ok(());
        }
        let Some(a) = self.active.as_mut() else { return Ok(()) };
        match s.phase {
            phase::CRUISING => {
                let cmd = a.cruise(s, go);
                races.road_order(&cmd)?;
                if matches!(cmd.action, order::START | order::CLEAR) {
                    a.offer.finish(ctx, &a.driver.name, "accepted");
                }
                Ok(())
            }
            phase::RUNNING => races.road_order(&a.race(s)),
            phase::SAVED => {
                let text = a.result_text(s.career != 0);
                offer::record(ctx, &format!("race {}: {text}", a.driver.name));
                self.console.borrow_mut().last_result = format!("Last: {text}");
                tell(ctx, &text);
                if a.result == Some(ResultLine::Win) && !a.rematch && self.rematch.is_none() {
                    self.rematch = Some(a.index);
                }
                self.retire();
                Ok(())
            }
            phase::FAILED => {
                if a.offer.age == 0. && !a.fallback && a.driver.car != "GTI" {
                    a.driver.car = "GTI".into();
                    a.driver.label = "Golf GTI".into();
                    a.fallback = true;
                    return Ok(());
                }
                if a.result.is_some() {
                    offer::record(ctx, &format!("race {}: reward save failed", a.driver.name));
                    tell(ctx, "Reward could not be saved");
                }
                if a.offer.windows > 0 && a.result.is_none() {
                    tell(ctx, "Run canceled");
                }
                self.retire();
                Ok(())
            }
            _ => Ok(()),
        }
    }
}

impl Mod for Challengers {
    fn load(ctx: &mut Ctx) -> ModResult<Self> {
        let text = std::fs::read_to_string(ctx.mod_dir()?.join("presets/racers.toml")).map_err(|_| Error::NotFound)?;
        let roster: Roster = toml::from_str(&text).map_err(|_| Error::Arg)?;
        let roster = roster.drivers().ok_or(Error::Arg)?;
        let settings = ctx.settings().ok_or(Error::Unsupported)?;
        let section = settings.section("Street Challengers");
        section.add_toggle(ENABLED, "Enabled", true, |_, _| {})?;
        section.add_option(
            INTERVAL,
            "Minimum interval",
            &[
                SettingValue { id: "normal", label: "5 minutes" },
                SettingValue { id: "often", label: "2 minutes" },
                SettingValue { id: "rarely", label: "10 minutes" },
            ],
        )?;
        let console = Rc::new(RefCell::new(Console::default()));
        let control = console.clone();
        ctx.commands().ok_or(Error::Unsupported)?.register(
            "challenger",
            "Call a driver [name], go, decline or status",
            move |_, words| Ok(control.borrow_mut().command(words)),
        )?;
        let seed = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_nanos() as u64;
        Ok(Self { roster, seed, console, active: None, elapsed: 0., cooldown: 1., last: None, rematch: None })
    }

    fn event(&mut self, ctx: &mut Ctx, event: &Event<'_>) {
        if !matches!(event, Event::SceneTick { paused: false, .. }) {
            return;
        }
        let Some(races) = ctx.nfsmw_races() else { return };
        if let Ok(state) = races.road_state()
            && let Err(e) = self.tick(ctx, races, state)
        {
            ctx.log(Level::Warn, &format!("Street Challengers: {e}"));
        }
    }

    fn unload(&mut self, ctx: &mut Ctx) {
        if let Some(a) = self.active.as_mut() {
            a.offer.finish(ctx, &a.driver.name, "unloaded");
        }
        if self.active.is_some()
            && let Some(races) = ctx.nfsmw_races()
        {
            let _ = races.road_order(&RoadOrder::new(order::CLEAR));
        }
        self.retire();
    }
}

declare_mod!(Challengers);
