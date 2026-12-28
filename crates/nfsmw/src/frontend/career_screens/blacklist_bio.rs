//! The rival bio shown during the Blacklist sequence and from the reputation overview.

use super::{
    Args, Cx, DEFAULT_ASPECT, FIRST_RIVAL_STAGE, ListScreen, MenuEntry, MenuList, MenuStyle, PAD_ACCEPT, PAD_BACK,
    Pick, RIVAL_OPENED_CAREER, RIVAL_OPENED_PLAIN, RivalStatus, ScreenLogic, UiAssets, career_rows, current_bin,
    fe_hash_upper, game_text, home, label_hash, media, post_opening, rank_title, rival_entry, rival_key, start_bin,
    status_of,
};
use crate::frontend::career_screens::{RIVAL_BIO_CONTENT, reputation_overview};
use crate::frontend::flow::flow_first_visit::{bio_continue, enter_first_bin_on_open};
use crate::frontend::logic::Command;
use crate::ui::theme::MenuValue;

#[path = "blacklist_introduction.rs"]
mod introduction;
use introduction::Introduction;

/// Objects of `SafehouseRivalBio.fng` by name hash.
const BIO_TITLE: u32 = 0x2426_57CE;
const BIO_NAME: u32 = 0x7ac3_d0c9;
const BIO_AKA: u32 = 0xb1f2_748d;
const BIO_CAR: u32 = 0xcb5b_f41a;
const BIO_STRENGTH: u32 = 0xa6f0_7bf3;
const BIO_TEXT: u32 = 0x27e1_d6d8;
const BIO_KEYBOARD_CONTINUE: u32 = 0xDDE3_DB34;

/// How long a look that draws the page takes to leave it, seconds.
const LEAVE: f32 = 0.12;

/// The rival bio (`SafeHouseRivalBio.fng`): the rival of the current bin.
pub(super) struct BioLogic {
    bin: u8,
    /// The rival the screen was opened for, or 0 for the career's current one.
    asked: u8,
    /// Whether a list look draws the page (`Cx::screen_list_look`, `ListScreen::Blacklist`).
    vertical: bool,
    /// Opened in a Blacklist sequence (`Args::sequence`).
    sequence: bool,
    /// The first visit: this bio entered bin 15, and leaving it goes on with the sequence (`flow_first_visit.rs`).
    first_visit: bool,
    /// Opened from the reputation overview (`Args::overview`): leaving goes back to it.
    overview: bool,
    /// What the screen was opened with, for the menu it goes back to.
    args: Args,
    /// How far the introduction is, in a sequence.
    introduction: Option<Introduction>,
    /// The page is being left: since when, and for what.
    leaving: Option<(f32, Command)>,
}

impl BioLogic {
    pub(super) fn new(args: Args) -> Self {
        Self {
            bin: FIRST_RIVAL_STAGE,
            asked: args.rival,
            vertical: false,
            sequence: args.sequence,
            first_visit: false,
            overview: args.overview,
            introduction: args.sequence.then(Introduction::default),
            leaving: None,
            args,
        }
    }

    /// The rival as the list look shows them, with the pictures of this page.
    fn rival(&self, status: RivalStatus, bounty: u32, assets: &UiAssets) -> MenuEntry {
        let mut entry = rival_entry(self.bin, status, bounty);
        let picture = |suffix: &str| {
            let key = fe_hash_upper(&format!("RIVAL_{:02}{suffix}", self.bin));
            assets.texture(key).map_or(0, |_| key)
        };
        if let MenuValue::Rival(info) = &mut entry.value {
            info.scene = picture("_BG");
            info.tag = picture("_GRAF");
            info.introduced = self.introduction.map(|introduction| introduction.age());
        }
        entry
    }

    /// Goes on with `command`, at once or when the look has taken the page away.
    fn leave(&mut self, cx: &mut Cx, command: Command) {
        if !self.vertical {
            return cx.send(command);
        }
        if self.leaving.is_none() {
            self.leaving = Some((0.0, command));
        }
    }

    fn fill(&self, cx: &mut Cx) {
        if let Some(title) = rank_title(self.bin) {
            cx.text_group(BIO_TITLE, &title);
        }
        cx.label_group(BIO_NAME, label_hash(&rival_key(self.bin, "NAME")));
        cx.label_group(BIO_AKA, label_hash(&rival_key(self.bin, "AKA")));
        cx.label_group(BIO_CAR, label_hash(&rival_key(self.bin, "CAR")));
        cx.label_group(BIO_STRENGTH, label_hash(&rival_key(self.bin, "STRENGTH")));
        cx.label_group(BIO_TEXT, label_hash(&rival_key(self.bin, "BIO")));
        media::bind(cx, self.bin);
    }
}

impl ScreenLogic for BioLogic {
    fn footer(&self) -> crate::frontend::logic::Footer {
        if self.sequence && !self.vertical {
            crate::frontend::logic::Footer::RivalBioContinue
        } else {
            crate::frontend::logic::Footer::Standard
        }
    }

    fn start(&mut self, cx: &mut Cx) {
        self.vertical = cx.screen_list_look(ListScreen::Blacklist);
        // One open message by the context (`career-safehouse-2.md` 11.1 and 11.6): the Blacklist sequence's hides the Back
        // prompt and the side groups, the plain one shows them. The bio panel shows on its own message.
        let opened = if self.sequence { RIVAL_OPENED_CAREER } else { RIVAL_OPENED_PLAIN };
        post_opening(cx, &[opened]);
        if self.sequence {
            cx.rt.set_input_enabled(cx.package, false);
            // The PC footer root carries the start-hidden flag. The parent still controls when it appears.
            cx.hide(BIO_KEYBOARD_CONTINUE, false);
            self.first_visit = enter_first_bin_on_open();
        }
        if !self.sequence {
            post_opening(cx, &[RIVAL_BIO_CONTENT]);
        }
        if let Some(bin) = current_bin() {
            self.bin = start_bin(bin);
        }
        if self.asked != 0 {
            self.bin = start_bin(self.asked);
        }
        self.fill(cx);
    }

    fn tick(&mut self, cx: &mut Cx, dt: f32) {
        self.vertical = cx.screen_list_look(ListScreen::Blacklist);
        if let Some(introduction) = &mut self.introduction {
            introduction.tick(cx, dt);
        }
        let Some((since, _)) = &mut self.leaving else { return };
        *since += dt;
        if *since >= LEAVE
            && let Some((_, command)) = self.leaving.take()
        {
            cx.send(command);
        }
    }

    fn hurry(&mut self) -> bool {
        self.leaving.is_some() || self.introduction.as_mut().is_some_and(Introduction::hurry)
    }

    fn keeps_time(&self) -> bool {
        self.leaving.is_some() || self.introduction.is_some_and(|introduction| !introduction.is_told())
    }

    fn vertical(&self) -> bool {
        self.vertical
    }

    fn list(&self, assets: &UiAssets) -> Option<MenuList> {
        if !self.vertical {
            return None;
        }
        let row = career_rows().into_iter().find(|row| row.bin == self.bin);
        let current = start_bin(current_bin().unwrap_or(FIRST_RIVAL_STAGE));
        let status = row.as_ref().map_or(RivalStatus::Locked, |row| status_of(row, current));
        let bounty = row.map_or(0, |row| row.bounty_needed);
        let template = game_text("TITLE_BLACKLIST_NUMBER");
        let title = blackbox_text::printf::fill(&template, &[self.bin.to_string().as_str()]);
        Some(MenuList {
            title,
            message: game_text(&rival_key(self.bin, "BIO")),
            entries: vec![self.rival(status, bounty, assets)],
            selected: 0,
            first: 0,
            hints: Vec::new(),
            style: MenuStyle::Rival,
            nudge: None,
            scroll: self.leaving.as_ref().map_or(0.0, |(since, _)| since / LEAVE),
            aspect: DEFAULT_ASPECT,
        })
    }

    fn pick_row(&mut self, _cx: &mut Cx, _row: usize, _pick: Pick) {}

    fn message(&mut self, cx: &mut Cx, message: u32) {
        match message {
            PAD_ACCEPT if self.first_visit => self.leave(cx, bio_continue()),
            PAD_BACK if self.sequence => {}
            PAD_ACCEPT | PAD_BACK if self.overview => self.leave(cx, reputation_overview::command(self.bin, self.args)),
            PAD_ACCEPT | PAD_BACK => self.leave(cx, home(self.args)),
            _ => {}
        }
    }
}
