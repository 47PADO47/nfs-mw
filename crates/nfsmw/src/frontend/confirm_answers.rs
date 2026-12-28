//! The package places Button 3 on the left, Button 1 in the middle and Button 2 on the right.
use super::*;

impl ConfirmLogic {
    pub(super) fn holders(&self) -> &'static [u32] {
        if self.confirm.cancel { &[UNUSED_HOLDER, YES_HOLDER, NO_HOLDER] } else { &[YES_HOLDER, NO_HOLDER] }
    }

    pub(super) fn first_holder(&self) -> u32 {
        if self.confirm.focus_yes { self.holders()[0] } else { NO_HOLDER }
    }

    pub(super) fn focused(&self, cx: &Cx) -> usize {
        let current = cx.rt.current_button(cx.package);
        self.holders()
            .iter()
            .position(|&id| by_guid(cx, id).is_some_and(|o| Some(o) == current))
            .unwrap_or(self.holders().len() - 1)
    }

    pub(super) fn select(&self, cx: &mut Cx, row: usize) {
        if let Some(&guid) = self.holders().get(row) {
            focus(cx, guid);
        }
    }

    pub(super) fn point_at(&self, cx: &mut Cx, point: glam::Vec2) -> Option<usize> {
        if self.vertical {
            return None;
        }
        let targets: Vec<_> = self.holders().iter().filter_map(|&id| by_guid(cx, id)).collect();
        let hit = cx.rt.object_at(&targets, point)?;
        cx.rt.focus_button(hit);
        self.holders().iter().position(|&id| by_guid(cx, id) == Some(hit))
    }

    /// A question takes one answer: a second press as the dialog closes cannot buy or pay twice.
    pub(super) fn answer(&mut self, cx: &mut Cx, row: usize) {
        if std::mem::replace(&mut self.answered, true) {
            return;
        }
        cx.send(Command::Pop);
        let action = match row {
            0 => Some(&*self.confirm.on_yes),
            1 => self.confirm.on_no.as_deref(),
            _ => None,
        };
        if let Some(command) = action {
            cx.send(command.clone());
        }
    }
}
