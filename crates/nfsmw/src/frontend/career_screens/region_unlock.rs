//! The region unlock screen (`SafehouseRegionUnlock.fng`, `docs/specs/career-regions.md` section 7). It shows the rival
//! just beaten over the background picture with the region's text, and waits for Accept, a Continue click or nothing
//! else. The rule (stages, leave time, input) is in `nfsmw_career::regions::unlock`; this file only draws it and sends
//! the game the one command that closes it.
//!
//! The screen is opened in two places with the same `Args` (`safehouse: true`): by the world when a region gate
//! opens (`flow_career::poll_career`, `CareerRequest::RegionUnlock`, the world is paused), and by the Blacklist
//! stepper (step 2, spec 7.1). The two cannot be told apart from the arguments or the stage, and the stepper is not
//! wired to the front end yet, so every Accept or Continue sends `Command::Resume`, which closes the screen and
//! drives on as the world expects. When the stepper is wired, its screen will need its own way back to the stepper.

use blackbox_feng::ids::PAD_ACCEPT;
use blackbox_feng::{fe_hash_upper, resource_handle};
use glam::{Vec2, Vec3};
use nfsmw_career::regions::unlock::{FENG_TICKS_PER_SECOND, LEAVE_TICKS};
use nfsmw_career::regions::{RegionPicture, UnlockEvent, UnlockInput, UnlockScreen, UnlockState, region_unlock_screen};

use crate::career::CareerHandle;
use crate::frontend::ids::{self, screen};
use crate::frontend::logic::{Args, Command, Cx, Footer, ListScreen, ScreenLogic};
use crate::ui::theme::{DEFAULT_ASPECT, MenuEntry, MenuIcon, MenuList, MenuStyle};
use crate::ui::{Text, UiAssets};

/// The background picture object: `H_BG` (`fe_hash_upper`, spec 7.2).
const BACKGROUND: u32 = 0x2CBE_1DD0;
/// The label string the region text is set on (`0xD6C0E097`, spec 7.2). Its black twin is not set (unconfirmed).
const LABEL: u32 = 0xD6C0_E097;
/// The message that runs every object's out script after Accept (spec 7.4, step 2).
const OUT_SCRIPTS: u32 = 0x97BD_B465;
/// The words over the text in the package: "Congratulations!".
const TITLE: u32 = 0x794E_4C49;
/// The Continue button group, by name.
const CONTINUE: &str = "Continue";
/// Half the size of the Continue button in FEng units, around its centre. Not read from the package: a guess until
/// the button's size is decoded (unconfirmed).
const CONTINUE_HALF: Vec2 = Vec2::new(90.0, 24.0);

/// Makes the screen for `name` (lower case) when it is the region unlock screen.
pub fn make(name: &str, _args: Args) -> Option<Box<dyn ScreenLogic>> {
    if name != screen::SAFEHOUSE_REGION_UNLOCK.to_ascii_lowercase() {
        return None;
    }
    Some(Box::new(RegionUnlockLogic::default()))
}

/// The region unlock screen: the state machine of the spec, the picture and the text of the career's stage.
#[derive(Default)]
pub struct RegionUnlockLogic {
    screen: UnlockScreen,
    picture: Option<RegionPicture>,
    /// Whether the look in use draws the page from its list (`ListScreen::Story`).
    listed: bool,
}

impl ScreenLogic for RegionUnlockLogic {
    fn vertical(&self) -> bool {
        self.listed
    }

    fn footer(&self) -> Footer {
        match (self.listed, self.screen.state) {
            (true, UnlockState::Waiting) => Footer::Continue,
            (true, _) => Footer::Loading { waits: false },
            (false, _) => Footer::default(),
        }
    }

    fn list(&self, _: &UiAssets) -> Option<MenuList> {
        let picture = self.picture.filter(|_| self.listed)?;
        let icon = MenuIcon { texture: resource_handle(&picture.texture_name()), uv: [0.0, 0.0, 1.0, 1.0] };
        Some(MenuList {
            title: Text::Game(TITLE).show(),
            message: Text::Game(picture.label_hash).show(),
            entries: vec![MenuEntry { icon: Some(icon), ..MenuEntry::plain("", true) }],
            selected: 0,
            first: 0,
            hints: Vec::new(),
            style: MenuStyle::Story,
            nudge: None,
            scroll: left_share(self.screen.state),
            aspect: DEFAULT_ASPECT,
        })
    }

    fn start(&mut self, cx: &mut Cx) {
        self.listed = cx.screen_list_look(ListScreen::Story);
        let picture = CareerHandle::shared().with(|career| region_unlock_screen(career.stage())).flatten();
        let Some(picture) = picture else {
            // No region opens at this stage: nothing to show, so the screen closes at once.
            cx.send(Command::Resume);
            return;
        };
        self.picture = Some(picture);
        show(cx, picture);
        // The package starts with its button off; the intro keeps playing and input is live at once (spec 7.4).
        cx.rt.post_to_package(cx.package, ids::INPUT_ENABLE);
    }

    fn message(&mut self, cx: &mut Cx, message: u32) {
        if message != PAD_ACCEPT {
            return;
        }
        self.press(cx, UnlockInput::Accept);
    }

    fn tick(&mut self, cx: &mut Cx, dt: f32) {
        let event = self.screen.tick(ticks_for(dt));
        self.handle(cx, event);
    }

    fn click(&mut self, cx: &mut Cx, point: Vec2) -> bool {
        // The look's own Continue is a hint of its footer.
        if self.listed {
            return false;
        }
        let Some(centre) = continue_centre(cx) else { return false };
        if !is_continue_point(point, centre) {
            return false;
        }
        let event = self.screen.input(UnlockInput::MouseReleaseOnContinue);
        if matches!(event, UnlockEvent::Accepted { .. }) {
            crate::audio::menu::request(blackbox_feng::ids::BUTTON_PRESSED);
        }
        self.handle(cx, event);
        true
    }
}

impl RegionUnlockLogic {
    fn press(&mut self, cx: &mut Cx, input: UnlockInput) {
        let event = self.screen.input(input);
        self.handle(cx, event);
    }

    /// Runs what the state machine did: the out scripts after Accept, the game's command when the leave is over.
    fn handle(&mut self, cx: &mut Cx, event: UnlockEvent) {
        if let UnlockEvent::Accepted { .. } = event {
            cx.rt.post_to_package(cx.package, OUT_SCRIPTS);
        }
        if let Some(command) = command_for(event) {
            cx.send(command);
        }
    }
}

/// How much of its leaving the screen has behind it, 0 to 1.
fn left_share(state: UnlockState) -> f32 {
    match state {
        UnlockState::Waiting => 0.0,
        UnlockState::Leaving { elapsed } => elapsed as f32 / LEAVE_TICKS as f32,
        UnlockState::Finished => 1.0,
    }
}

/// Sets the region's text and background picture. The background is named `RIVAL_<key>_BG`; its texture comes from
/// `GLOBAL/RIVALS.BIN`, which the UI assets load (`ui::assets`, spec 8).
fn show(cx: &mut Cx, picture: RegionPicture) {
    if let Some(label) = cx.object(LABEL) {
        cx.label(label, picture.label_hash);
    }
    let Some(background) = cx.object(BACKGROUND) else { return };
    cx.rt.set_texture(background, resource_handle(&picture.texture_name()));
}

/// The centre of the Continue button on the screen, from its node in the package tree.
fn continue_centre(cx: &Cx) -> Option<Vec2> {
    let hash = fe_hash_upper(CONTINUE);
    let tree = cx.rt.tree(cx.package);
    let node = tree.nodes.iter().find(|n| n.name_hash == hash)?;
    Some(node.world.transform_point3(Vec3::ZERO).truncate())
}

/// The FEng ticks in `dt` seconds (1200 a second), rounded. A negative time counts as none.
pub(super) fn ticks_for(dt: f32) -> u32 {
    (dt.max(0.0) * FENG_TICKS_PER_SECOND as f32).round() as u32
}

/// Whether a point is on the Continue button around `centre`.
pub(super) fn is_continue_point(point: Vec2, centre: Vec2) -> bool {
    (point - centre).abs().cmple(CONTINUE_HALF).all()
}

/// The command the game gets for an event: the leave is over, so the screen closes and the world goes on driving.
pub(super) fn command_for(event: UnlockEvent) -> Option<Command> {
    match event {
        UnlockEvent::Done => Some(Command::Resume),
        UnlockEvent::None | UnlockEvent::Accepted { .. } => None,
    }
}

#[cfg(test)]
#[path = "region_unlock_tests.rs"]
mod tests;
