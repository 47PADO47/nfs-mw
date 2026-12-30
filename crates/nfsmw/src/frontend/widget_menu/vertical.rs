//! The option screens as a vertical list: what a theme that draws them its own way (the Remastered and Custom settings
//! pages) reads and does. The package still supplies the messages; the rows, their values and the window onto them are
//! published as a [`MenuList`], and a click or the pointer picks a row.

use blackbox_ui::menu::nav;

use super::options::{self, Control, Data, Row, Title};
use super::{Cx, Pick, Way, WidgetMenu, mod_options};
use crate::frontend::needs::Running;
use crate::frontend::options_about;
use crate::i18n::t;
use crate::ui::Text;
use crate::ui::theme::remastered::menu::layout::{MAX_ROWS, window_start};
use crate::ui::theme::{DEFAULT_ASPECT, MenuEntry, MenuList, MenuNudge, MenuStyle, MenuValue};

impl WidgetMenu {
    /// Left or right on the selected row changes its setting; the new value is in effect at once.
    pub(super) fn change(&mut self, cx: &mut Cx, forward: bool) {
        let Some(row) = self.rows.get(self.selected) else { return };
        let setting = row.setting;
        let before = (*cx.settings, data_of(cx, setting), cx.commands.len());
        self.apply_change(cx, forward);
        self.changed_value = before != (*cx.settings, data_of(cx, setting), cx.commands.len());
        if self.changed_value
            && self.args.category == super::super::logic::Category::Audio
            && let Control::Slider(value) = setting.control(cx.settings)
        {
            crate::audio::menu::preview_common_level(f32::from(value) / 100.0);
        }
    }

    /// Pointer edits have no FEng pad announcement. Play feedback only when the edit succeeds.
    pub(super) fn change_from_pointer(&mut self, cx: &mut Cx, forward: bool) {
        let Some(row) = self.rows.get(self.selected).copied() else { return };
        if self.leaving || !row.setting.enabled_in(cx.settings, &cx.caps) {
            return;
        }
        self.change(cx, forward);
        if std::mem::take(&mut self.changed_value) {
            let message = match row.setting {
                setting if setting.opens() => blackbox_feng::ids::BUTTON_PRESSED,
                _ => blackbox_feng::ids::PAD_RIGHT,
            };
            crate::audio::menu::request(message);
        }
    }

    /// How many rows show at once: the package's own count, or the vertical list's window when that is smaller.
    pub(super) fn window(&self) -> usize {
        match self.vertical {
            true => self.on_screen.min(MAX_ROWS),
            false => self.on_screen,
        }
    }

    /// Whether a list look draws this page, and if it does the rows as the list shows them. The window follows the
    /// selection, so a theme change on this very page leaves the selected row in view.
    pub(super) fn refresh(&mut self, cx: &Cx) {
        self.vertical = cx.list_look();
        if !self.vertical {
            self.entries.clear();
            return;
        }
        // The title of the section the selection is in stays in view with the selected row when the window slides up.
        let title = self.with_title(self.selected);
        self.top = window_start(window_start(self.top, title, self.rows.len()), self.selected, self.rows.len());
        if let Some(picker) = &self.folders {
            self.entries = picker.entries();
            self.note = picker.note();
            return;
        }
        self.entries = self.rows.iter().map(|row| entry_of(cx, row)).collect();
        let running = Running::now(&cx.caps);
        let help = |row: &Row| options_about::help(row.setting, cx.settings, &running);
        let about = self.rows.get(self.selected).map(help).unwrap_or_default();
        self.note = match self.args.category {
            super::super::logic::Category::Hud => options::hud_options::note(cx.settings, about),
            _ => about,
        };
    }

    /// The page as a list, or `None` when it is not drawn as one.
    pub(super) fn menu_list(&self) -> Option<MenuList> {
        if !self.vertical || self.entries.is_empty() {
            return None;
        }
        let nudge = self.nudge.map(|(row, forward, since)| MenuNudge { row, forward, age: self.clock - since });
        let style = match self.args.pause {
            true => MenuStyle::Pause,
            false => MenuStyle::Sub,
        };
        Some(MenuList {
            title: self.heading.clone(),
            message: self.note.clone(),
            entries: self.entries.clone(),
            selected: self.selected,
            first: self.top,
            hints: Vec::new(),
            style,
            nudge,
            scroll: 0.0,
            aspect: DEFAULT_ASPECT,
        })
    }

    /// The pointer is over a row (`Pick::Hover`), or a click landed on it: on a chevron it changes the value that way, and
    /// anywhere else it steps the value on.
    pub(super) fn pick(&mut self, cx: &mut Cx, row: usize, pick: Pick) {
        if self.leaving || row >= self.rows.len() {
            return;
        }
        // A section title is not highlighted by the pointer, and a press on it does nothing.
        if !nav::can_hover(&self.flags, row) {
            return;
        }
        self.select(cx, row);
        let Pick::Press(way, _) = pick else { return };
        if !nav::can_press(&self.flags, row) {
            return;
        }
        self.change_from_pointer(cx, way != Way::Back);
    }
}

/// The control of a row: a Mods row's from the bridge, any other row's from the settings.
pub(super) fn control_of(cx: &Cx<'_>, setting: options::Setting) -> Control {
    mod_options::shown(cx.mods, setting).map_or_else(|| setting.control(&*cx.settings), |shown| shown.control)
}

/// The data of a row: a Mods row's from the bridge, any other row's from the settings.
pub(super) fn data_of(cx: &Cx<'_>, setting: options::Setting) -> Data {
    mod_options::shown(cx.mods, setting).map_or_else(|| setting.data_in(&*cx.settings, &cx.caps), |shown| shown.data)
}

/// The game's "Track Options" (`LAN_TRACK_OPTIONS`), the custom race's options heading.
const TRACK_OPTIONS: u32 = 0x73F3_6979;

/// The page's heading: a language label, or the page's own name.
pub(super) fn heading(_cx: &Cx, category: super::super::logic::Category, label: u32) -> String {
    use super::super::logic::Category;
    match category {
        Category::Controls => t!("menus-control-options"),
        Category::Discord => "Discord".into(),
        Category::Hud => t!("menus-hud"),
        Category::VideoAdvanced => t!("options-advanced-graphics"),
        Category::Mods => t!("menus-mods"),
        Category::CustomRace => Text::Game(TRACK_OPTIONS).show(),
        _ => Text::Game(label).resolve().unwrap_or_default(),
    }
}

/// One row as the list shows it: its title, whether it can be changed, and its value.
fn entry_of(cx: &Cx, row: &Row) -> MenuEntry {
    let shown = mod_options::shown(cx.mods, row.setting);
    let label = match (&shown, row.title) {
        (Some(shown), _) => shown.label.clone(),
        (None, Title::Label(label)) => Text::Game(label).resolve().unwrap_or_default(),
        (None, title @ Title::Key(_)) => title.text(),
    };
    // A section title: its text across the row, in the colour of highlighted text, with no value.
    if row.setting.is_heading() {
        return MenuEntry::title(label);
    }
    let value = match control_of(cx, row.setting) {
        Control::Slider(percent) => MenuValue::Slider(percent),
        Control::Toggle => {
            let text = match data_of(cx, row.setting) {
                Data::Label(label) => Text::Game(label).resolve().unwrap_or_default(),
                Data::Text(text) => text,
            };
            // A row that opens something or runs a command has no values to cycle, so no chevrons.
            let acts = row.setting.opens();
            MenuValue::Choice { text, arrows: !acts }
        }
    };
    MenuEntry { label, enabled: row.setting.enabled_in(cx.settings, &cx.caps), value, icon: None, flags: row.flags() }
}
