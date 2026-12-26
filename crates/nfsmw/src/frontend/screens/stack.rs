//! Putting a screen on the stack and taking it off again (docs/specs/frontend-menus.md, section 1).

use std::time::{Duration, Instant};

use super::{Screen, Screens, aspect, pause_background, shown};
use crate::frontend::logic::{Command, Cx, Env, ScreenLogic};
use crate::frontend::look::Look;
use crate::frontend::prompts;
use crate::ui::theme::ElementId;

/// Opening a screen may take this long before the log says where the time went: the game stands still meanwhile.
const SLOW_OPEN: Duration = Duration::from_millis(30);

impl Screens {
    /// Loads `name` on top of the stack and starts its logic.
    pub(super) fn open_as(
        &mut self,
        name: &str,
        mut logic: Box<dyn ScreenLogic>,
        slot: Option<ElementId>,
        (look, pose): (Option<Look>, Option<&'static str>),
        replace: bool,
        env: &mut Env,
    ) -> Vec<Command> {
        let Some(package) = self.catalog.find(name).cloned() else {
            log::warn!("no screen {name:?} in the install");
            return Vec::new();
        };
        if replace && let Some(old) = self.stack.pop() {
            self.runtime.unload(old.id);
            // Returning from tuning reloads the pause package. Its dimmer
            // must stay in place instead of replaying its entrance over the world.
            if !pause_background::wants_background(name, self.in_game) {
                self.close_bare_background();
            }
        }
        self.open_in_game_background(name);
        let opening = Instant::now();
        let missing = self.assets.missing_resources(&package);
        if !missing.is_empty() {
            log::debug!("{name}: resources without a texture or font: {missing:?}");
        }
        let file_name = package.name.clone();
        let checked = opening.elapsed();
        let id = self.runtime.load(package);
        let loaded = opening.elapsed();
        prompts::package_footer::reveal_keys(&mut self.runtime, id, &file_name);
        let mut commands = Vec::new();
        let mut cx = Cx {
            rt: &mut self.runtime,
            package: id,
            assets: &self.assets,
            settings: env.settings,
            changed: env.changed,
            caps: env.caps,
            commands: &mut commands,
            memory: &mut self.memory,
            key_texts: &self.key_texts,
            world_map: self.world_map.as_ref(),
            mods: env.mods,
            name: &file_name,
        };
        logic.start(&mut cx);
        aspect::bind(cx.rt, cx.package, cx.name, self.aspect);
        let opened = opening.elapsed();
        if opened > SLOW_OPEN {
            let (start, load) = (opened - loaded, loaded - checked);
            log::warn!(
                "opening {file_name} took {opened:.0?}: resources {checked:.0?}, package {load:.0?}, start {start:.0?}"
            );
        }
        let shown = shown::Shown::default();
        self.stack.push(Screen { id, name: file_name, logic, slot, look, pose, shown });
        self.trace_stack("open");
        self.await_release = true;
        self.give_control();
        commands
    }

    /// Unloads the top screen. The screen below gets its buttons back: the press that opened the screen on top
    /// (a quit question, say) switched them off, as a package does while it leaves.
    pub fn pop(&mut self, env: &mut Env) -> Vec<Command> {
        if let Some(old) = self.stack.pop() {
            self.runtime.unload(old.id);
        }
        self.close_bare_background();
        self.trace_stack("pop");
        self.await_release = true;
        self.give_control();
        let Self { runtime, assets, stack, memory, key_texts, world_map, aspect, quick, .. } = self;
        let Some(top) = stack.last_mut() else {
            quick.closed();
            return Vec::new();
        };
        runtime.set_input_enabled(top.id, true);
        let (settings, changed, caps, mods) = (&mut *env.settings, &mut *env.changed, env.caps, env.mods);
        let mut commands = Vec::new();
        let mut cx = Cx {
            rt: runtime,
            package: top.id,
            assets,
            settings,
            changed,
            caps,
            commands: &mut commands,
            memory,
            key_texts,
            world_map: world_map.as_ref(),
            mods,
            name: &top.name,
        };
        top.logic.resume(&mut cx);
        aspect::bind(cx.rt, cx.package, cx.name, *aspect);
        commands
    }
}
