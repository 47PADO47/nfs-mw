//! The option screens: numbered rows of a title, a data string or a slider, and arrows
//! (docs/specs/frontend-menus.md, section 3). The package supplies the row objects and the highlight scripts;
//! this logic puts the settings on them, moves the selection and changes the values.

use blackbox_feng::ids::{
    BUTTON_PRESSED, PAD_ACCEPT, PAD_BACK, PAD_DOWN, PAD_LEFT, PAD_LTRIGGER, PAD_RIGHT, PAD_RTRIGGER, PAD_START, PAD_UP,
};
use blackbox_feng::{ObjectRef, fe_hash_upper};
use blackbox_ui::menu::EntryFlags;
use glam::Vec2;

use super::disabled;
use super::ids::{self, screen};
use super::logic::{Args, Command, Cx, Pick, ScreenLogic, Way};
use super::mod_options;
use super::options::{self, Control, Data, Row, Setting, Title};
use super::widget_layout::{
    Layout, RowObjects, draw_slider, hide_short_scrollbar, hide_unused, scrollbar_arrow_at, show_overflow_arrows,
};
use crate::i18n::t;
use crate::ui::theme::MenuEntry;

mod advanced;
mod folders;
mod heading;
mod navigate;
mod vertical;
use vertical::{control_of, data_of};

/// Rows the screen shows at once (ten from the pause menu).
const ROWS_ON_SCREEN: usize = 9;
const ROWS_ON_SCREEN_PAUSED: usize = 10;
/// The slider base sits this far below the row's top.
const SLIDER_DROP: f32 = 9.5;
pub struct WidgetMenu {
    args: Args,
    /// The rows, section titles included, and how the list treats each (`blackbox_ui::menu`).
    rows: Vec<Row>,
    flags: Vec<EntryFlags>,
    objects: Vec<RowObjects>,
    layout: Option<Layout>,
    selected: usize,
    /// The first row on screen.
    top: usize,
    on_screen: usize,
    leaving: bool,
    changed_value: bool,
    /// Whether a list look (Remastered or Custom) draws this page, and the rows as it shows them (`vertical.rs`).
    vertical: bool,
    entries: Vec<MenuEntry>,
    /// The page's heading, and the line under it (the HUD page's preview), for the list.
    heading: String,
    note: String,
    /// Seconds since the page opened, and the last press on a row: its index, its way and the time it was made.
    clock: f32,
    nudge: Option<(usize, bool, f32)>,
    /// The colour the package gave its row titles, and which slots showed a section title at the last frame
    /// (`heading.rs`).
    authored: Option<[u8; 3]>,
    titled: Vec<bool>,
    folders: Option<folders::Picker>,
}

fn top_left(cx: &Cx, o: ObjectRef) -> Option<(Vec2, Vec2)> {
    let p = cx.rt.position(o)?;
    let s = cx.rt.size(o)?;
    let size = Vec2::new(s.x.abs(), s.y.abs());
    Some((Vec2::new(p.x, p.y) - size * 0.5, size))
}

impl WidgetMenu {
    pub fn new(args: Args) -> Self {
        let on_screen = if args.pause { ROWS_ON_SCREEN_PAUSED } else { ROWS_ON_SCREEN };
        Self {
            args,
            rows: Vec::new(),
            flags: Vec::new(),
            objects: Vec::new(),
            layout: None,
            selected: 0,
            top: 0,
            on_screen,
            leaving: false,
            changed_value: false,
            vertical: false,
            entries: Vec::new(),
            heading: String::new(),
            note: String::new(),
            clock: 0.0,
            nudge: None,
            authored: None,
            titled: Vec::new(),
            folders: None,
        }
    }

    /// The trial toggle changes which choices apply. Keep focus on the same setting
    /// when the row moves, including after resetting the race options.
    pub(super) fn reload_choices(&mut self, cx: &mut Cx) {
        let focused = self.rows.get(self.selected).map(|row| row.setting);
        self.load_rows(cx);
        self.selected = self.rows.iter().position(|row| Some(row.setting) == focused).unwrap_or_default();
        self.top = 0;
        self.nudge = None;
        self.refresh(cx);
        self.layout_rows(cx);
    }

    fn find_rows(&mut self, cx: &mut Cx) {
        for n in 1.. {
            let Some(name) = cx.named(&format!("OPTION_NAME_{n}")) else { break };
            let guid = cx.rt.package(cx.package).map_or(0, |p| p.objects[name.index].guid);
            self.objects.push(RowObjects {
                name,
                guid,
                data: cx.named(&format!("OPTION_DATA_{n}")),
                left: cx.named(&format!("LEFT_ARROW_{n}")),
                right: cx.named(&format!("RIGHT_ARROW_{n}")),
                base: cx.named(&format!("BASE_SLIDER_{n}")),
                fill: cx.named(&format!("FILLBAR_SLIDER_{n}")),
            });
        }
        let masters = (cx.named("TITLE_MASTER"), cx.named("DATA_MASTER"));
        if let (Some(title_object), Some(data_object)) = masters
            && let (Some((title, title_size)), Some((data, data_size))) =
                (top_left(cx, title_object), top_left(cx, data_object))
        {
            self.layout = Some(Layout { title, title_size, data, data_size, title_object, data_object });
        }
    }

    /// The objects of every row, however many the package has.
    fn each_object(r: &RowObjects) -> impl Iterator<Item = ObjectRef> {
        [Some(r.name), r.data, r.left, r.right, r.base, r.fill].into_iter().flatten()
    }

    /// Places screen slot `slot`: the title right-aligned against the title column, the data
    /// centred in the data column, the arrows at its ends, the slider under its middle.
    fn place(&self, cx: &mut Cx, slot: usize) {
        let (Some(layout), Some(r)) = (&self.layout, self.objects.get(slot)) else { return };
        let top = layout.title.y + slot as f32 * layout.title_size.y;
        let middle = top + layout.title_size.y * 0.5;
        // A section title is centred across the whole row, under no arrows (`heading.rs`).
        if self.heading_in(slot) {
            let (left, right) = (layout.title.x, layout.data.x + layout.data_size.x);
            return heading::centre_string(cx, r.name, left, right - left, middle);
        }
        // Each string sits in its column by its own justification (the title right aligned, the data centred).
        cx.align_string(r.name, layout.title.x, layout.title_size.x, middle);
        if let Some(data) = r.data {
            cx.align_string(data, layout.data.x, layout.data_size.x, middle);
        }
        if let Some(left) = r.left {
            cx.rt.set_position_xy(left, layout.data.x, middle);
        }
        if let Some(right) = r.right {
            cx.rt.set_position_xy(right, layout.data.x + layout.data_size.x, middle);
        }
        if let Some(base) = r.base {
            let size = cx.rt.size(base).map_or(Vec2::ZERO, |s| Vec2::new(s.x.abs(), s.y.abs()));
            let tl = Vec2::new(layout.data.x + layout.data_size.x * 0.5 - size.x * 0.5, top + SLIDER_DROP);
            cx.rt.set_position_xy(base, tl.x + size.x * 0.5, tl.y + size.y * 0.5);
        }
    }

    /// Shows the rows in view and hides the rest, positions them and refreshes their values.
    fn layout_rows(&mut self, cx: &mut Cx) {
        let (first, last) = (self.top, (self.top + self.window()).min(self.rows.len()));
        for slot in 0..self.objects.len() {
            let visible = slot < last - first;
            for o in Self::each_object(&self.objects[slot]) {
                cx.rt.set_hidden(o, !visible);
            }
            if visible {
                self.place(cx, slot);
                self.draw_row(cx, first + slot, slot);
                // A title is measured by its text, which is set by now.
                self.style_title(cx, slot);
                if self.heading_in(slot) {
                    self.place(cx, slot);
                }
            }
        }
        self.mark_selection(cx);
    }

    /// Writes the title, the value and the slider of a row from the settings.
    fn draw_row(&self, cx: &mut Cx, index: usize, slot: usize) {
        let (Some(row), Some(r)) = (self.rows.get(index), self.objects.get(slot)) else { return };
        if let Some(picker) = &self.folders {
            return picker.draw(cx, index, r);
        }
        match (mod_options::shown(cx.mods, row.setting), row.title) {
            (Some(shown), _) => cx.rt.set_text(r.name, &shown.label),
            (None, Title::Label(label)) => cx.rt.set_label(r.name, label),
            (None, title @ Title::Key(_)) => cx.rt.set_text(r.name, title.text()),
        }
        // A section title has no value, arrows or slider, and is never dimmed (the slot may have held a dimmed row).
        if row.setting.is_heading() {
            for o in [r.data, r.left, r.right, r.base, r.fill].into_iter().flatten() {
                cx.rt.set_hidden(o, true);
            }
            return Self::dim(cx, r, true);
        }
        let control = control_of(cx, row.setting);
        let slider = matches!(control, Control::Slider(_));
        for o in [r.data, r.left, r.right].into_iter().flatten() {
            // A slider row has no data string; its arrows stay.
            if Some(o) == r.data {
                cx.rt.set_hidden(o, slider);
            }
        }
        for o in [r.base, r.fill].into_iter().flatten() {
            cx.rt.set_hidden(o, !slider);
        }
        Self::dim(cx, r, row.setting.enabled_in(cx.settings, &cx.caps));
        match control {
            Control::Toggle => {
                let Some(data) = r.data else { return };
                match data_of(cx, row.setting) {
                    Data::Label(label) => cx.rt.set_label(data, label),
                    Data::Text(text) => cx.rt.set_text(data, text),
                }
            }
            Control::Slider(percent) => draw_slider(cx, r, f32::from(percent) / 100.0),
        }
    }

    /// Dims a disabled row. The package's scripts own the alpha of the arrows and the data (they show the arrows
    /// on the highlighted row only), so this only caps it: a hidden object stays hidden, a shown one is dimmed.
    /// A row that is enabled again, or that scrolls into the slot of a dimmed one, gets back the full alpha. Any other
    /// alpha of an enabled row is the package's own animation and stays.
    fn dim(cx: &mut Cx, r: &RowObjects, enabled: bool) {
        for o in [r.data, r.left, r.right].into_iter().flatten().chain([r.name]) {
            let Some(current) = cx.rt.alpha(o) else { continue };
            let alpha = match (enabled, current) {
                (true, disabled::TEXT_ALPHA) => 255,
                (true, _) => continue,
                (false, _) => current.min(disabled::TEXT_ALPHA),
            };
            cx.rt.set_alpha(o, alpha);
        }
    }

    /// Redraws every row in view, so a change that alters another row's state (vsync and the frame limit) shows.
    fn draw_visible(&self, cx: &mut Cx) {
        let (first, last) = (self.top, (self.top + self.window()).min(self.rows.len()));
        for index in first..last {
            self.draw_row(cx, index, index - first);
        }
    }

    /// The package focus and the highlight scripts of the data and the slider follow the selection.
    fn mark_selection(&self, cx: &mut Cx) {
        let selected_slot = self.selected.saturating_sub(self.top);
        for (slot, r) in self.objects.iter().enumerate() {
            let on = slot == selected_slot;
            let script = if on { ids::SCRIPT_HIGHLIGHT } else { ids::SCRIPT_UNHIGHLIGHT };
            for o in [r.data, r.base, r.fill].into_iter().flatten() {
                cx.rt.run_script(o, script);
            }
        }
        if let Some(r) = self.objects.get(selected_slot) {
            cx.rt.set_focus(cx.package, r.guid);
        }
        let slot = self.selected.saturating_sub(self.top) + 1;
        if let Some(cursor) = cx.object(CURSOR) {
            cx.rt.run_script(cursor, fe_hash_upper(&format!("POS{slot}")));
        }
    }

    /// Original pages animate all their row names, including catalogue titles in reused slots.
    /// Only pages added by the remake keep a selected catalogue title opaque until exit.
    fn keep_selected_title_readable(&self, cx: &mut Cx) {
        use super::logic::Category;
        if self.leaving
            || matches!(self.args.category, Category::Audio | Category::Video | Category::Gameplay | Category::Player)
        {
            return;
        }
        let Some(row) = self.rows.get(self.selected) else { return };
        if !matches!(row.title, Title::Key(_)) {
            return;
        }
        let Some(r) = self.objects.get(self.selected.saturating_sub(self.top)) else { return };
        let alpha = if row.setting.enabled_in(cx.settings, &cx.caps) { 255 } else { disabled::TEXT_ALPHA };
        cx.rt.set_alpha(r.name, alpha);
    }

    fn leave(&mut self, cx: &mut Cx) {
        if self.leaving {
            return;
        }
        self.leaving = true;
        // A page drawn as a list has no package animation to wait for.
        if self.vertical {
            return self.finish(cx);
        }
        cx.rt.post_to_package(cx.package, ids::LEAVE_SCREEN);
    }

    /// Back to the screen the options were opened from.
    fn finish(&mut self, cx: &mut Cx) {
        cx.send(Command::SaveSettings);
        if self.args.category == super::logic::Category::VideoAdvanced {
            return self.to_video(cx);
        }
        let next = match (self.args.pause, self.args.category) {
            (true, _) => Command::Switch(screen::PAUSE_MENU.into(), Args { pause: true, options: true, ..self.args }),
            (false, _) => Command::Switch(screen::MAIN_MENU_SUB.into(), Args { options: true, ..self.args }),
        };
        cx.send(next);
    }
}

/// The group whose scripts `POS1` .. `POSn` move the cursor to a row slot (its name is only known as a hash).
const CURSOR: u32 = 0x0674_5352;

impl ScreenLogic for WidgetMenu {
    fn sound_trigger(
        &mut self,
        _: &blackbox_feng::Runtime,
        _: blackbox_feng::PackageId,
        message: u32,
        cue: Option<i32>,
    ) -> Option<i32> {
        // The Options exit script sends Back on a later frame. List themes
        // close immediately and rely on the host's input feedback instead.
        if message == PAD_BACK && !self.vertical && !self.args.pause {
            return None;
        }
        if super::sound_rules::horizontal(message) && self.rows.get(self.selected).is_some() && !self.changed_value {
            return None;
        }
        cue
    }

    fn local_buttons(&self) -> u32 {
        use blackbox_feng::runtime::pad;
        if self.folders.is_some() {
            return pad::ACCEPT | pad::BACK;
        }
        let setting = self.rows.get(self.selected).map(|row| row.setting);
        match setting {
            Some(Setting::OpenMusic | Setting::ChooseMusic | Setting::ForgetMusic) => pad::ACCEPT,
            _ => 0,
        }
    }

    fn pad_pressed(&mut self, cx: &mut Cx, bits: u32) {
        use blackbox_feng::runtime::pad;
        let local = self.local_buttons() & bits;
        if local & pad::BACK != 0 {
            return self.close_folders(cx);
        }
        if local & pad::ACCEPT != 0 {
            self.change(cx, true);
        }
    }

    fn accepts_input(&self) -> bool {
        !self.leaving
    }

    fn start(&mut self, cx: &mut Cx) {
        self.load_rows(cx);
        // A page that opens on a section title starts on the first row under it.
        self.selected = self.first_selection();
        self.back_from_advanced(cx);
        self.find_rows(cx);
        self.authored = self.objects.first().and_then(|r| cx.rt.colour_rgba(r.name)).map(|c| [c[0], c[1], c[2]]);
        // Packages supply reusable screen slots, not one object for every logical setting.
        self.on_screen = self.on_screen.min(self.objects.len());
        hide_short_scrollbar(cx, self.rows.len(), self.on_screen, self.top);
        hide_unused(cx);
        show_overflow_arrows(cx, self.rows.len(), self.on_screen);
        let title = match (self.args.category, self.args.pause) {
            (super::logic::Category::Audio, false) => 0x3932_C2E4,
            (super::logic::Category::Video, false) => 0x4847_8029,
            (super::logic::Category::Gameplay, false) => 0x01CC_E8C2,
            (super::logic::Category::Player, false) => 0xC055_165F,
            (super::logic::Category::Audio, true) => 0xB142_6DFA,
            (super::logic::Category::Video, true) => 0xD94E_A03F,
            (super::logic::Category::Gameplay, true) => 0x3936_D9F8,
            (super::logic::Category::Player, true) => 0xD9DC_2F12,
            (super::logic::Category::Controls | super::logic::Category::Discord | super::logic::Category::Mods, _) => 0,
            (super::logic::Category::Hud | super::logic::Category::VideoAdvanced, _) => 0,
            (super::logic::Category::CustomRace, _) => super::custom_race::state::mode().options_title(),
        };
        self.heading = vertical::heading(cx, self.args.category, title);
        cx.label_group(ids::HEADER_TEXT, title);
        if self.args.category == super::logic::Category::Player
            && let Some(icon) = cx.object(0x0800_7B4C)
        {
            cx.rt.set_texture(icon, 0xD708_EFEF);
        }
        match self.args.category {
            // The Controls icon opens the key list; this list is the Control Options item.
            super::logic::Category::Controls => cx.text_group(ids::HEADER_TEXT, &t!("menus-control-options")),
            super::logic::Category::Discord => cx.text_group(ids::HEADER_TEXT, "Discord"),
            super::logic::Category::Mods => cx.text_group(ids::HEADER_TEXT, &t!("menus-mods")),
            super::logic::Category::Hud => cx.text_group(ids::HEADER_TEXT, &t!("menus-hud")),
            super::logic::Category::VideoAdvanced => {
                cx.text_group(ids::HEADER_TEXT, &t!("options-advanced-graphics"));
            }
            _ => {}
        }
        self.refresh(cx);
        self.layout_rows(cx);
    }

    fn message(&mut self, cx: &mut Cx, message: u32) {
        match message {
            // Package INIT scripts can focus the original footer button after start().
            // Restore our first setting row once those scripts have completed.
            ids::INIT_COMPLETE => self.mark_selection(cx),
            PAD_UP => self.move_selection(cx, false),
            PAD_DOWN => self.move_selection(cx, true),
            PAD_LTRIGGER => self.page(cx, false),
            PAD_RTRIGGER => self.page(cx, true),
            PAD_LEFT => self.change(cx, false),
            PAD_RIGHT | BUTTON_PRESSED => self.change(cx, true),
            // The package runs its own leave animation for accept; back asks for the same one.
            PAD_ACCEPT if self.rows.get(self.selected).is_some_and(|row| row.setting.opens()) => self.change(cx, true),
            PAD_ACCEPT if self.vertical => self.leave(cx),
            PAD_ACCEPT => self.leaving = true,
            PAD_BACK if self.folders.is_some() => self.close_folders(cx),
            PAD_BACK => self.leave(cx),
            PAD_START if self.args.pause => cx.send(Command::Resume),
            ids::EXIT_COMPLETE => self.finish(cx),
            _ => {}
        }
    }

    fn click(&mut self, cx: &mut Cx, point: Vec2) -> bool {
        if !self.vertical
            && !self.leaving
            && self.rows.len() > self.window()
            && let Some(forward) = scrollbar_arrow_at(cx, point)
        {
            self.move_selection(cx, forward);
            return true;
        }
        self.click_row(cx, point)
    }

    fn vertical(&self) -> bool {
        self.vertical
    }

    fn pick_row(&mut self, cx: &mut Cx, row: usize, pick: Pick) {
        self.pick(cx, row, pick);
    }

    fn list(&self, _assets: &crate::ui::UiAssets) -> Option<crate::ui::theme::MenuList> {
        self.menu_list()
    }

    /// The wheel moves the selection, as the up and down arrows do.
    fn scroll(&mut self, cx: &mut Cx, steps: i32) {
        for _ in 0..steps.unsigned_abs() {
            self.move_selection(cx, steps < 0);
        }
    }

    /// The package's scripts write positions (the arrows' scripts hold their placeholder place); the rows are put
    /// back where the layout wants them after every update.
    fn tick(&mut self, cx: &mut Cx, dt: f32) {
        self.changed_value = false;
        self.poll_folders(cx);
        hide_short_scrollbar(cx, self.rows.len(), self.on_screen, self.top);
        show_overflow_arrows(cx, self.rows.len(), self.on_screen);
        self.clock += dt;
        self.refresh(cx);
        let (first, last) = (self.top, (self.top + self.window()).min(self.rows.len()));
        for index in first..last {
            let slot = index - first;
            self.place(cx, slot);
            self.style_title(cx, slot);
            let (Some(row), Some(r)) = (self.rows.get(index), self.objects.get(slot)) else { continue };
            if let Control::Slider(percent) = control_of(cx, row.setting) {
                draw_slider(cx, r, f32::from(percent) / 100.0);
            }
            // The package's scripts reset the title's alpha, so a disabled row is dimmed every frame.
            if !row.setting.enabled_in(cx.settings, &cx.caps) {
                Self::dim(cx, r, false);
            }
        }
        self.keep_selected_title_readable(cx);
    }
}

#[cfg(test)]
#[path = "widget_menu_tests.rs"]
mod tests;
