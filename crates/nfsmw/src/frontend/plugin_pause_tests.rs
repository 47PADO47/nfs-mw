use super::*;
use crate::viewer::Scene;

#[test]
fn only_a_visible_inactive_offline_game_takes_a_focus_hold() {
    let mut window = Window { visible: true, focused: false, ..Default::default() };
    assert!(focus_hold(&Stage::Playing, &window, false));
    assert!(!focus_hold(&Stage::Paused, &window, false));
    assert!(!focus_hold(&Stage::Playing, &window, true));
    window.visible = false;
    assert!(!focus_hold(&Stage::Playing, &window, false));
    window.visible = true;
    window.focused = true;
    assert!(!focus_hold(&Stage::Playing, &window, false));
}

#[derive(Default)]
struct Screen {
    staging: bool,
    card: bool,
}
impl Scene for Screen {
    fn title(&self) -> String {
        String::new()
    }
    fn init(&mut self, _: &mut dyn blackbox_gfx::RenderBackend) -> anyhow::Result<()> {
        Ok(())
    }
    fn update(&mut self, _: &mut dyn blackbox_gfx::RenderBackend, _: &ActionState, _: f32) {}
    fn frame(&mut self, _: f32) -> (blackbox_gfx::FrameParams, &[blackbox_gfx::Instance]) {
        unreachable!()
    }
    fn race_staging(&self) -> bool {
        self.staging
    }
    fn hud_state(&self) -> Option<crate::hud::HudState> {
        Some(crate::hud::HudState { message_card: self.card, visible: false, ..Default::default() })
    }
}

#[test]
fn pause_waits_for_the_grid_and_card_but_a_hidden_hud_alone_does_not_block_it() {
    for (staging, card, permits) in [(true, false, false), (false, true, false), (false, false, true)] {
        let scene = crate::frontend::Pausable::new(Box::new(Screen { staging, card }), Default::default());
        assert_eq!(manual_pause_allowed(&scene), permits);
    }
}
