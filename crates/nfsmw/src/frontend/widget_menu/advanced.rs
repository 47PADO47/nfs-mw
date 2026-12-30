//! The way from the Video page to its Advanced page and back. Both are the same screen with other rows.

use super::{Command, Cx, WidgetMenu, options};
use crate::frontend::logic::{Args, Category};
use crate::frontend::options::Setting;

/// Set while the Advanced page is open, so the Video page comes back on the row that opened it.
const RETURNS: &str = "video-advanced";

impl Setting {
    /// Whether the row opens something, and so has no values to step through.
    pub fn opens(self) -> bool {
        use crate::frontend::graphics_page::PageSetting;
        matches!(
            self,
            Setting::OpenMusic
                | Setting::ChooseMusic
                | Setting::ForgetMusic
                | Setting::AdvancedGraphics
                | Setting::Page(PageSetting::AllSettings)
        )
    }
}

impl WidgetMenu {
    pub(super) fn open_advanced(&mut self, cx: &mut Cx) {
        cx.memory.insert(RETURNS.to_owned(), 1);
        self.leaving = true;
        cx.send(Command::SaveSettings);
        self.switch(cx, Category::VideoAdvanced);
    }

    pub(super) fn to_video(&self, cx: &mut Cx) {
        self.switch(cx, Category::Video);
    }

    /// Select the row of the Advanced page when the player comes from there.
    pub(super) fn back_from_advanced(&mut self, cx: &mut Cx) {
        if self.args.category != Category::Video || cx.memory.remove(RETURNS).is_none() {
            return;
        }
        let advanced = |row: &options::Row| row.setting == Setting::AdvancedGraphics;
        self.selected = self.rows.iter().position(advanced).unwrap_or(self.selected);
        let window = self.on_screen.min(crate::ui::theme::remastered::menu::layout::MAX_ROWS);
        self.top = (self.selected + 1).saturating_sub(window);
    }

    fn switch(&self, cx: &mut Cx, category: Category) {
        let name = cx.name.to_owned();
        cx.send(Command::Switch(name, Args { category, ..self.args }));
    }
}
