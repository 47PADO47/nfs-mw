//! What the Custom HUD draws of the notifications this frame: the queue's visible notices and the feedback lane's chip,
//! with their text resolved in the current language from the catalogue's Fluent ids and the values their events carry.
//! The HUD plugin puts it in the Custom feed (`ui/theme/custom/feed.rs`) each frame.

use crate::hud::HudEvent;
use crate::i18n::{Args, fmt, text};
use crate::ui::theme::custom::feed::{ChipView, NoticeView, NotificationView};

use super::HudNotifications;
use super::catalog::spec;
use super::feedback::{Chip, ChipKind};

impl HudNotifications {
    /// The notices and the chip on the screen. `count_up` animates the bounty delta (off with
    /// motion reduction, which shows the sum at once).
    pub fn view(&self, count_up: bool) -> NotificationView {
        let clock = self.queue.clock();
        let offence = |payload: &HudEvent| matches!(payload, HudEvent::Infraction(_));
        let newest = self.queue.visible().iter().filter(|active| offence(&active.payload)).map(|active| active.started);
        let newest = newest.fold(f32::NEG_INFINITY, f32::max);
        // Of offences that came up together only one tells the count.
        let mut counted = self.offences == 0;
        let mut notices: Vec<NoticeView> = self
            .queue
            .visible()
            .iter()
            .filter_map(|active| {
                let entry = spec(&active.payload)?;
                let id = entry.text?;
                let counts = !counted && offence(&active.payload) && active.started == newest;
                counted |= counts;
                let secondary = match counts {
                    true => Some(text("hud-notify-infraction-count", &Args::new().with("count", self.offences))),
                    false => entry.secondary.map(|id| text(id, &Args::new())),
                };
                Some(NoticeView {
                    id: entry.id,
                    priority: entry.priority,
                    category: entry.category,
                    text: text(id, &args(&active.payload)),
                    secondary,
                    icon: entry.icon,
                    age: (clock - active.started).max(0.0),
                    remaining: (active.expires - clock).max(0.0),
                    count: active.count,
                })
            })
            .collect();
        // The most urgent on top, then the oldest: the age runs the other way from the arrival.
        notices.sort_by(|a, b| a.priority.cmp(&b.priority).then(b.age.total_cmp(&a.age)));
        NotificationView {
            notices,
            chip: self.lane.chip().and_then(|chip| chip_view(chip, self.lane.clock(), count_up)),
            nitrous_age: self.lane.nitrous_age(),
        }
    }
}

/// The lane's chip as drawn at the lane's clock `now`.
fn chip_view(chip: &Chip, now: f32, count_up: bool) -> Option<ChipView> {
    let entry = spec(&chip.event)?;
    let id = entry.text?;
    let args = match chip.kind {
        ChipKind::Bounty => Args::new().with("amount", fmt::grouped(i64::from(chip.bounty_at(now, count_up)))),
        _ => args(&chip.event),
    };
    Some(ChipView {
        kind: chip.kind,
        text: text(id, &args),
        icon: entry.icon,
        age: (now - chip.started).max(0.0),
        remaining: (chip.expires - now).max(0.0),
        count: chip.count,
    })
}

/// The values of `event`'s text (the Fluent variables of its catalogue message).
fn args(event: &HudEvent) -> Args {
    match *event {
        HudEvent::Infraction(infraction) => Args::new().with("name", crate::hud::infraction_name(infraction)),
        HudEvent::Lap { lap, laps } => Args::new().with("lap", lap).with("laps", laps),
        HudEvent::BountyMilestone { bounty } => Args::new().with("bounty", fmt::grouped(i64::from(bounty))),
        HudEvent::BountyGained { amount } => Args::new().with("amount", fmt::grouped(i64::from(amount))),
        _ => Args::new(),
    }
}
