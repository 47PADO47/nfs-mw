//! The loading screen of the career (`Loading_Tips.fng`, docs/specs/loading-screen.md section 5): `LOADING...` at the
//! bottom left and a game tip with its picture in the middle. The package also has a `Press (key) To Continue` prompt for
//! the end of the first safe-house arrival. Other tips advance automatically.

use std::sync::OnceLock;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use blackbox_feng::ids::{BUTTON_PRESSED, PAD_ACCEPT};
use blackbox_feng::resource_handle;
use blackbox_text::label_hash;

use super::logic::{Command, Cx, Footer, ListScreen, ScreenLogic};
use crate::i18n::t;
use crate::ui::UiAssets;
use crate::ui::theme::{DEFAULT_ASPECT, MenuEntry, MenuIcon, MenuList, MenuStyle};
use crate::ui::tips::{self, TIPS};

/// The tip's text and title strings and its picture, by object name (`dump-screen Loading_Tips.fng`).
const BODY: u32 = 0xC5FB_C710;
const TITLE: u32 = 0x0D55_5245;
const PICTURE: u32 = 0xC9D7_7CB6;
/// The package's message that fades the tip group in.
const TIP_IN: u32 = 0xB237_48F4;
const SHOW_CONTINUE: u32 = 0x9938_A38F;
const INTRO_TIP_SECONDS: f32 = 5.0;
/// The tip the next career load shows: the first is picked by the clock, the ones after it follow in table order, so
/// loads in a row show different tips.
fn next_key() -> &'static str {
    static START: OnceLock<usize> = OnceLock::new();
    static LOADS: AtomicUsize = AtomicUsize::new(0);
    let start = *START.get_or_init(first_tip);
    TIPS[(start + LOADS.fetch_add(1, Ordering::Relaxed)) % TIPS.len()]
}

/// Where the tips start: the run's seed when it has one (`--seed`, `parity/seed.rs`), else the clock.
fn first_tip() -> usize {
    if let Some(seed) = crate::parity::seed::fixed(crate::parity::seed::Stream::LoadingTips) {
        return (seed % TIPS.len() as u64) as usize;
    }
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.subsec_nanos() as usize)
}

/// `Loading_Tips.fng` with the tip of its load, or `WS_Loading.fng`, which has no tip of its own: a look that lays the
/// loading screens out itself shows one there too.
pub struct LoadingTips {
    key: &'static str,
    intro_left: Option<f32>,
    /// Whether the package is `WS_Loading.fng`.
    plain: bool,
    /// Whether the look in use draws the screen itself.
    listed: bool,
}

impl LoadingTips {
    pub fn new() -> Self {
        Self { key: next_key(), intro_left: None, plain: false, listed: false }
    }

    /// Over `WS_Loading.fng`.
    pub(super) fn plain() -> Self {
        Self { plain: true, ..Self::new() }
    }

    pub(super) fn first_safe_house() -> Self {
        Self { intro_left: Some(INTRO_TIP_SECONDS), ..Self::of("ENGAGE_MECHANIC") }
    }

    fn of(key: &'static str) -> Self {
        Self { key, intro_left: None, plain: false, listed: false }
    }

    #[cfg(test)]
    pub(super) fn with_key(key: &'static str) -> Self {
        Self::of(key)
    }

    fn page(&self) -> MenuList {
        let text = |label: String| crate::i18n::game(label_hash(&label)).unwrap_or_default();
        let icon = Some(MenuIcon { texture: resource_handle(&tips::picture_name(self.key)), uv: [0.0, 0.0, 1.0, 1.0] });
        MenuList {
            title: t!("menus-loading"),
            message: text(tips::description_label(self.key)),
            entries: vec![MenuEntry { icon, ..MenuEntry::plain(text(tips::header_label(self.key)), true) }],
            selected: 0,
            first: 0,
            hints: Vec::new(),
            style: MenuStyle::Loading,
            nudge: None,
            scroll: 0.0,
            aspect: DEFAULT_ASPECT,
        }
    }
}

impl ScreenLogic for LoadingTips {
    fn vertical(&self) -> bool {
        self.listed
    }

    fn list(&self, _: &UiAssets) -> Option<MenuList> {
        self.listed.then(|| self.page())
    }

    fn footer(&self) -> Footer {
        match self.listed {
            true => Footer::Loading { waits: self.intro_left.is_some_and(|left| left <= 0.0) },
            false => Footer::default(),
        }
    }

    fn start(&mut self, cx: &mut Cx) {
        self.listed = cx.screen_list_look(ListScreen::Loading);
        if self.plain {
            return;
        }
        if let Some(title) = cx.object(TITLE) {
            cx.label(title, label_hash(&tips::header_label(self.key)));
        }
        if let Some(body) = cx.object(BODY) {
            cx.label(body, label_hash(&tips::description_label(self.key)));
        }
        if let Some(picture) = cx.object(PICTURE) {
            cx.rt.set_texture(picture, resource_handle(&tips::picture_name(self.key)));
        }
        cx.rt.post_to_package(cx.package, TIP_IN);
        if self.intro_left.is_some() {
            cx.rt.set_input_enabled(cx.package, false);
        }
    }

    fn tick(&mut self, cx: &mut Cx, dt: f32) {
        let Some(left) = self.intro_left.as_mut().filter(|left| **left > 0.0) else { return };
        *left -= dt;
        if *left <= 0.0 {
            cx.rt.post_to_package(cx.package, SHOW_CONTINUE);
        }
    }

    fn accepts_input(&self) -> bool {
        self.intro_left.is_none_or(|left| left <= 0.0)
    }

    fn message(&mut self, cx: &mut Cx, message: u32) {
        if matches!(message, PAD_ACCEPT | BUTTON_PRESSED) && self.intro_left.is_some_and(|left| left <= 0.0) {
            self.intro_left = None;
            cx.send(Command::ContinueFirstSafeHouse);
        }
    }
}

#[cfg(test)]
#[path = "loading_tips_tests.rs"]
mod tests;
