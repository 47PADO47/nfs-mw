//! The keys that open a career screen straight from driving: the phone's inbox (`flow_sms.rs`) and the Blacklist
//! (d-pad down). The original HUD's pad handler opens the Blacklist outside races, once the first rival is entered.

use super::*;
use crate::frontend::career_screens::reputation_overview;
use crate::frontend::ids::screen::SAFE_HOUSE_RIVAL_CHALLENGE;
use crate::frontend::logic::{ListScreen, screen_list_look_of};
use crate::input::{Action, ActionState};

impl Frontend {
    /// Opens the career screen whose key was pressed this frame, if any. `driving`: the game runs and takes the keys.
    pub(in crate::frontend) fn poll_hud_keys(
        &mut self,
        driving: bool,
        actions: &ActionState,
        script_key: Option<bevy_input::keyboard::KeyCode>,
        host: &mut Host,
        env: &mut Env,
    ) {
        if driving && actions.just_pressed(Action::Blacklist) {
            return self.open_blacklist(host, env);
        }
        self.poll_inbox(driving, actions, script_key, host, env);
    }

    /// Opens the Blacklist over the frozen game where the pause menu offers it too; its Back goes on driving. The free
    /// camera and a cutscene keep the button, as they show no HUD.
    fn open_blacklist(&mut self, host: &mut Host, env: &mut Env) {
        let pause_ctx = self.pause_context(host);
        let Some(stage) = pause_ctx.blacklist else { return };
        if !host.scene.hud_state().is_some_and(|hud| hud.visible) {
            return;
        }
        self.latch = true;
        self.paused.set(true);
        self.stage = Stage::Paused;
        self.screens.set_in_game();
        let args = Args { safehouse: true, pause: true, from_world: true, rival: stage, pause_ctx, ..Args::default() };
        let mod_theme = env.mods.as_ref().is_some_and(|mods| mods.ui_theme_choice().is_some());
        // As the pause menu: a list look opens the list of rivals, the Original look the overview page.
        let screen = match screen_list_look_of(ListScreen::Blacklist, env.settings.ui_style, mod_theme) {
            true => SAFE_HOUSE_RIVAL_CHALLENGE,
            false => reputation_overview::package(true),
        };
        let commands = self.screens.open(screen, args, true, env);
        self.apply(commands, host, env);
    }
}
