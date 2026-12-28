//! One high-contrast, noninteractive timing strip shared by both HUDs.
use super::super::race::Stage;
use super::{Ghost, WorldScene, store};
use egui::{Align2, Color32, FontId, Rect, Vec2};
use std::cmp::Ordering;

pub(in crate::scenes::world) struct Notice {
    title: String,
    value: String,
    standing: Ordering,
    until: f32,
}

impl Notice {
    pub(super) fn split(target: Ghost, time: f32, other: f32) -> Self {
        let delta = time - other;
        let against = match target {
            Ghost::LastRun => "Last Run",
            _ => "Personal Best",
        };
        let label = match delta.total_cmp(&0.0) {
            std::cmp::Ordering::Less => "Ahead",
            std::cmp::Ordering::Greater => "Behind",
            std::cmp::Ordering::Equal => "Even",
        };
        Self {
            title: format!("Split  /  {against}"),
            value: format!("{delta:+.2} s   {label}"),
            standing: delta.total_cmp(&0.0),
            until: time + 3.2,
        }
    }

    pub(super) fn finish(time: f32, photo: crate::viewer::PhotoKind) -> Option<Self> {
        let (title, gap) = photo.trial_summary()?;
        let crate::viewer::PhotoKind::TimeTrial { saved, delta_ms } = photo else { return None };
        let mut value = store::time_text(Some(time));
        if let Some(gap) = gap {
            value.push_str("    ");
            value.push_str(&gap);
        }
        let standing = match (saved, delta_ms) {
            (false, _) => Ordering::Equal,
            (_, None) => Ordering::Less,
            (_, Some(ms)) => ms.cmp(&0),
        };
        Some(Self { title: title.into(), value, standing, until: f32::INFINITY })
    }

    #[cfg(test)]
    pub(super) fn ahead(&self) -> bool {
        self.standing == Ordering::Less
    }

    pub(in crate::scenes::world) fn show(&self, ctx: &egui::Context) {
        let screen = ctx.content_rect();
        let scale = (screen.height() / 1080.).min(screen.width() / 1500.);
        let center = screen.center_top() + Vec2::Y * screen.height() * 0.22;
        let rect = Rect::from_center_size(center, Vec2::new(424., 99.) * scale);
        let ink = match self.standing {
            Ordering::Less => Color32::from_rgb(90, 255, 158),
            Ordering::Greater => Color32::from_rgb(255, 104, 97),
            _ => Color32::WHITE,
        };
        let painter = ctx.layer_painter(egui::LayerId::new(egui::Order::Foreground, egui::Id::new("time_trial")));
        painter.rect_filled(rect, 4., Color32::from_rgba_unmultiplied(9, 16, 24, 226));
        painter.rect_filled(Rect::from_min_size(rect.min, Vec2::new(5. * scale, rect.height())), 1., ink);
        painter.text(
            center - Vec2::Y * 21. * scale,
            Align2::CENTER_CENTER,
            &self.title,
            FontId::proportional(24. * scale),
            Color32::WHITE,
        );
        painter.text(
            center + Vec2::Y * 15. * scale,
            Align2::CENTER_CENTER,
            &self.value,
            FontId::monospace(31. * scale),
            ink,
        );
    }
}

impl WorldScene {
    pub(in crate::scenes::world) fn trial_notice(&self) -> Option<&Notice> {
        let race = self.race.as_ref()?;
        let notice = race.trial.as_ref()?.notice.as_ref()?;
        if !matches!(race.stage, Stage::Running | Stage::Results { .. }) || self.overlay_open {
            return None;
        }
        (race.engine.as_ref()?.elapsed() < notice.until).then_some(notice)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn personal_best_is_only_announced_on_a_saved_improvement() {
        let finish =
            |delta_ms, saved| Notice::finish(57.5, crate::viewer::PhotoKind::TimeTrial { saved, delta_ms }).unwrap();
        let improved = finish(Some(-2500), true);
        assert_eq!(improved.title, "New Personal Best");
        assert!(improved.value.contains("-2.50"));
        assert_eq!(finish(Some(0), true).title, "Time Trial");
        assert_eq!(finish(None, false).title, "Time Not Saved");
        let last = Notice::split(Ghost::LastRun, 12., 11.);
        assert!(last.title.contains("Last Run"));
        assert!(last.value.contains("Behind"));
    }
}
