//! The icons of each icon menu: what an icon does, its picture and its name (docs/specs/frontend-menus.md, section 2).
//! `icon_menu.rs` binds them to the package's objects and scrolls them.

use nfsmw_career::safehouse::menu::MenuItem;

use super::icon_menu::Kind;
use super::logic::{Category, PauseCtx, QuitTo};

/// What an icon does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Id {
    Career,
    Challenge,
    QuickRace,
    MyCars,
    PerformanceTuning,
    /// Online has no screen yet, so it is greyed out in the main menu; LAN opens the LAN menu (`lan/`).
    Online,
    LanPlay,
    /// Opens the alias manager's row (`alias_menu.rs`).
    AliasManager,
    Options,
    /// The alias manager's row: make, load, save and delete an alias (`alias_menu.rs`).
    AliasCreate,
    AliasLoad,
    AliasSave,
    AliasDelete,
    /// The career menu's row (`career_screens/career_menu.rs`).
    CareerResume,
    /// Co-op Career: player 2 joins the career (`flow_coop.rs`). Shown once the career has started, is not won and is past
    /// the prologue (`career_icons`).
    CareerCoop,
    CareerNew,
    CareerLoad,
    /// The Quick Race menu's row (`race_menu.rs`); Split Screen opens the mode select with the two-player flow.
    QuickPlay,
    CustomRace,
    SplitScreen,
    /// A kind of custom race on the mode select (`custom_race/`).
    CustomMode(super::custom_race::Mode),
    /// The key list (`controls_screen.rs`).
    Controls,
    /// The sensitivity and camera rows (`widget_menu.rs`).
    ControlOptions,
    EaTrax,
    Credits,
    Category(Category),
    Resume,
    /// The pause menu's items in a race: Resume Race and Restart.
    ResumeRace,
    RestartRace,
    JumpToSafeHouse,
    /// Gives a career race up for free roam.
    QuitRaceToFreeRoam,
    /// The pause menu's End Co-op row, listed only while a co-op session is on (`pause_icons`); plain text label.
    EndCoop,
    /// Quit to the menu the game was started from; the name and the question follow [`QuitTo`].
    Quit(QuitTo),
    /// The safe house menu's items (`career_screens/safehouse_menu.rs`); Blacklist carries the stage it opens.
    SafeHouseResume,
    SafeHouseBlacklist(u8),
    SafeHouseCarSelect,
    SafeHouseRapSheet,
    SafeHouseSave,
}

/// The share of its slot the Discord mark is drawn at. The mark is a bundled 128-unit image drawn whole
/// (`WHOLE_IMAGE`), with no margin, so at full slot size it reads bigger than the package's pictures, which keep
/// a margin inside the slot. Drawing it at this share brings its glyph to about the package pictures' size
/// (docs/specs/frontend-menus.md, 2.2 Discord category). Only the size changes: the picture rectangle stays whole.
pub const DISCORD_DRAW_SCALE: f32 = 0.65;

/// How large an icon's picture is drawn, as a share of its slot.
pub fn draw_scale(icon: &Icon) -> f32 {
    match icon.texture {
        crate::ui::discord_icon::TEXTURE => DISCORD_DRAW_SCALE,
        _ => 1.0,
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Icon {
    pub id: Id,
    /// The texture key of the icon, and the language labels of its name. Texture 0 draws no picture.
    pub texture: u32,
    pub name: u32,
    pub enabled: bool,
}

const fn icon(id: Id, texture: u32, name: u32, enabled: bool) -> Icon {
    Icon { id, texture, name, enabled }
}

/// The icons of a menu: `(texture, name label)` as the original screens give them.
pub fn icons(kind: Kind) -> Vec<Icon> {
    icons_for(kind, crate::settings::UiStyle::Original)
}

pub fn icons_for(kind: Kind, style: crate::settings::UiStyle) -> Vec<Icon> {
    match kind {
        // Challenge Series opens its grid of events. My Cars opens the normal garage; Online stays greyed out.
        // LAN opens the LAN menu (`lan/menu`, an egui panel: the original has no LAN screens).
        // Alias Manager (the original's profile manager, which it adds only when the memory card is enabled) opens
        // the save and load rows (`alias_options.rs`).
        // The PC menu omits Online and LAN. The install has a LAN picture, but no Main_Icon_Online.
        // Custom supplies its own picture for the disabled Online row (docs/specs/frontend-menus.md, 2.1).
        Kind::Main => vec![
            icon(Id::Career, 0x0370_4F3D, 0x5815_A2B5, true),
            icon(Id::Challenge, 0x9A96_2438, 0xCC8C_B746, true),
            icon(Id::QuickRace, 0x4E6F_BB02, 0x5402_0A7A, true),
            icon(Id::MyCars, 0xB0C4_6023, 0x1AFD_5BE6, true),
            icon(Id::Online, 0x2056_3D30, 0x74FB_90A8, false),
            icon(Id::LanPlay, 0xD13A_2E66, 0x4D78_216D, true),
            icon(Id::AliasManager, 0x6B30_3856, 0xBCB1_8F38, true),
            icon(Id::Options, 0x3058_FE37, 0x19A8_C0AF, true),
        ],
        // The original's option list (docs/specs/frontend-menus.md, 2.2): EA Trax opens the jukebox (`jukebox.rs`),
        // Credits the credits roll (`credits.rs`). Both are left out in the pause menu. Online is left out as well:
        // the original shows it only in online mode, which this build never is.
        // Controls opens the key list; Control Options (the sensitivity and camera rows) sits beside it. Discord
        // Rich Presence has its own icon (a bundled mark, `ui/discord_icon.rs`) and its toggles.
        Kind::Categories { pause, mods } => {
            let mut list = vec![
                icon(Id::Category(Category::Audio), 0xF37A_F144, 0xE76C_D783, true),
                icon(Id::Category(Category::Video), 0x8A00_6328, 0xE8E2_4508, true),
                icon(Id::Category(Category::Gameplay), 0x4DF9_8FB2, 0xD0CF_6EE1, true),
                icon(Id::Category(Category::Player), 0xD708_EFEF, 0xF760_EABE, true),
            ];
            if style != crate::settings::UiStyle::Original {
                let gauge = match style {
                    crate::settings::UiStyle::Custom => crate::ui::theme::custom::notify::icon::key("instruments"),
                    _ => 0x4DF9_8FB2,
                };
                list.push(icon(Id::Category(Category::Hud), gauge, 0, true));
            }
            list.push(icon(Id::Controls, 0xA04A_7B26, 0x04DC_6DB5, true));
            let controller = match style {
                crate::settings::UiStyle::Custom => crate::ui::theme::custom::notify::icon::key("gamepad"),
                _ => crate::ui::input_icons::ATLAS,
            };
            list.push(icon(Id::ControlOptions, controller, 0, true));
            list.push(icon(Id::Category(Category::Discord), crate::ui::discord_icon::TEXTURE, 0, true));
            // The Mods page is listed when a mod is listed (`mod_options.rs`) or has rows (`bb.menus`). Its picture is the mod manager's.
            if mods {
                list.push(icon(Id::Category(Category::Mods), crate::ui::mod_icon::TEXTURE, 0, true));
            }
            if !pause {
                list.push(icon(Id::EaTrax, 0xC52C_CBF6, 0xDCFB_6B36, true));
                list.push(icon(Id::Credits, 0x5100_9E20, 0x0905_101F, true));
            }
            list
        }
        Kind::Pause => pause_icons(PauseCtx::default()),
        // The alias manager: Create, Load, Save, Delete, each with its own picture
        // (docs/specs/career-parity-menus.md, section 3).
        Kind::AliasManager => vec![
            icon(Id::AliasCreate, 0x4379_8644, 0x5542_3473, true),
            icon(Id::AliasLoad, 0x2287_E063, 0x0018_ECFF, true),
            icon(Id::AliasSave, 0x228B_7E32, 0x001C_8ACE, true),
            icon(Id::AliasDelete, 0x0D90_35CE, 0x56B0_0632, true),
        ],
        // The Quick Race menu: Quick Play, Custom Race and Split Screen, each with the install's picture.
        Kind::QuickRace => vec![
            icon(Id::QuickPlay, 0xE631_3967, 0xB5E8_F82F, true),
            icon(Id::CustomRace, 0x2A49_B5E2, 0x25BB_D4C3, true),
            icon(Id::SplitScreen, 0xF365_B5F5, 0x841D_518A, true),
        ],
        // The mode select: Circuit, Sprint, Drag, Tollbooth, Lap Knockout, Speedtrap, each with its picture; in split
        // screen Circuit, Sprint, Drag and Speedtrap only.
        Kind::CustomRace => {
            let split = super::custom_race::state::with(|state| state.split.on);
            let modes = match split {
                true => &super::custom_race::split::MODES[..],
                false => &super::custom_race::Mode::ALL[..],
            };
            modes.iter().map(|mode| icon(Id::CustomMode(*mode), mode.icon(), mode.name(), true)).collect()
        }
        // The career menu and the safe house row depend on the career: see `career_icons` and `safehouse_icons`.
        Kind::Career | Kind::SafeHouse => Vec::new(),
    }
}

/// The picture of Resume Race, Resume Free Roam and Resume Career's pause counterpart (`INGAME_ICON_RESUME_RACE`).
const RESUME_TEXTURE: u32 = 0x12BB_5EA2;
const QUIT_TEXTURE: u32 = 0x4C9E_34E6;

/// The pause menu's items: resume, restart (a race only), options, end co-op (a co-op session only), quit. The original
/// puts quit before options; the rewrite keeps its own order, with the new items first
/// (docs/specs/career-parity-menus.md, section 5). End Co-op (docs/specs/coop-career.md, section 3.2) takes the quit
/// picture, since it also leaves a session, and its label is plain text (`vertical.rs`, `special_text`), as the
/// Discord row's is.
pub fn pause_icons(ctx: PauseCtx) -> Vec<Icon> {
    if ctx.busted {
        return restart_icons(ctx);
    }
    let mut list = Vec::new();
    match ctx.race {
        true => {
            list.push(icon(Id::ResumeRace, RESUME_TEXTURE, 0xDED3_57E7, true));
            list.push(icon(Id::RestartRace, 0xB295_A6B6, 0xF893_AFA1, true));
        }
        false => list.push(icon(Id::Resume, RESUME_TEXTURE, 0x01BD_185C, true)),
    }
    if let Some(stage) = ctx.blacklist {
        list.push(icon(Id::SafeHouseBlacklist(stage), 0x2C14_AC23, 0x80B9_FF9B, true));
    }
    if let Some(enabled) = ctx.safe_house {
        list.push(icon(Id::JumpToSafeHouse, QUIT_TEXTURE, 0x3C14_C420, enabled));
    }
    if ctx.free_roam {
        list.push(free_roam_icon());
    }
    list.push(icon(Id::Options, 0x520D_E4E3, 0x2B5A_03A8, true));
    if ctx.tuning.is_some() {
        list.push(icon(Id::PerformanceTuning, 0x4832_38FD, 0x6A36_72A2, true));
    }
    if ctx.coop {
        // Greyed out while player 2 races or is chased: their car cannot leave a race or a chase halfway.
        list.push(icon(Id::EndCoop, QUIT_TEXTURE, 0, !ctx.coop_locked));
    }
    list.push(quit_icon(ctx.quit));
    list
}

/// The restart menu after a bust in a race (docs/specs/busted-sequence.md, section 8): Restart, then the ways out. A
/// career race past the prologue leads to the safe house or free roam, every other one to its menu.
fn restart_icons(ctx: PauseCtx) -> Vec<Icon> {
    let mut list = vec![icon(Id::RestartRace, 0xB295_A6B6, 0xF893_AFA1, true)];
    if !ctx.free_roam {
        list.push(quit_icon(ctx.quit));
        return list;
    }
    list.extend(ctx.safe_house.map(|enabled| icon(Id::JumpToSafeHouse, QUIT_TEXTURE, 0x3C14_C420, enabled)));
    list.push(free_roam_icon());
    list
}

fn free_roam_icon() -> Icon {
    icon(Id::QuitRaceToFreeRoam, 0x56FF_BD2C, 0x9DC5_99B0, true)
}

fn quit_icon(to: QuitTo) -> Icon {
    let name = match to {
        QuitTo::Main => 0xE950_B7AF,
        QuitTo::QuickRace => 0x4349_998B,
        QuitTo::Career => 0x690E_9B7C,
    };
    icon(Id::Quit(to), QUIT_TEXTURE, name, true)
}

/// The icons of the career menu: Resume Career (Start Career while the prologue is not over) when the profile's career has started and was not won, Co-op Career
/// after it outside the prologue (docs/specs/coop-career.md, section 3.1), Start New Career (Start Career for a profile
/// whose career has not started), and Load. With no profile loaded the row is Start New Career and Load
/// (docs/specs/career-parity-menus.md, section 6).
pub fn career_icons(started: bool, won: bool, prologue: bool) -> Vec<Icon> {
    const NEW_CAREER: u32 = 0xE735_3BE7;
    const START_CAREER: u32 = 0x6005_281E;
    const RESUME_CAREER: u32 = 0xE072_DB21;
    // The split screen's picture: a co-op career is a second player on the same career.
    const CO_OP: u32 = 0xF365_B5F5;
    const CO_OP_NAME: u32 = 0x841D_518A;
    let mut list = Vec::new();
    if started && !won {
        // Until the first safe house is reached the career has not really begun: the row says Start Career.
        let name = match prologue {
            true => START_CAREER,
            false => RESUME_CAREER,
        };
        list.push(icon(Id::CareerResume, 0xC1C0_89CE, name, true));
    }
    if started && !won && !prologue {
        list.push(icon(Id::CareerCoop, CO_OP, CO_OP_NAME, true));
    }
    list.push(icon(Id::CareerNew, NEW_CAREER, 0x17E1_8F87, true));
    list.push(icon(Id::CareerLoad, 0x2287_E063, 0x0018_ECFF, true));
    list
}

/// The icons of the safe house menu, one per item in menu order (`career-safehouse-2.md`). The pictures are the
/// original's own (`MAIN_ICON_TOP_15`, `MAIN_ICON_CAR_SELECT`, `MAIN_ICON_RAP_SHEET`, `GENERIC_ICON_SAVE`, and the pause
/// menu's resume picture; docs/provenance/career-parity-menus.md). The safe house stands before the world, which starts
/// in the career's current car when Resume Free Roam is chosen, so Car Select works there. The Rap Sheet is always on the row: it is greyed out until the career has it (`items` has no Rap Sheet),
/// where the original leaves it off the row **[ours]**.
pub fn safehouse_icons(items: &[MenuItem]) -> Vec<Icon> {
    let mut icons: Vec<Icon> = items
        .iter()
        .map(|item| match *item {
            MenuItem::ResumeFreeRoam => icon(Id::SafeHouseResume, 0x12BB_5EA2, 0x01BD_185C, true),
            MenuItem::Blacklist(stage) => icon(Id::SafeHouseBlacklist(stage), 0x2C14_AC23, 0x80B9_FF9B, true),
            MenuItem::CarSelect => icon(Id::SafeHouseCarSelect, 0xC6A1_A6E0, 0x00D5_F627, true),
            MenuItem::RapSheet => rap_sheet_icon(true),
            MenuItem::Save => icon(Id::SafeHouseSave, 0x228B_7E32, 0x001C_8ACE, true),
        })
        .collect();
    if items.contains(&MenuItem::RapSheet) {
        return icons;
    }
    let before_save = icons.iter().position(|icon| icon.id == Id::SafeHouseSave).unwrap_or(icons.len());
    icons.insert(before_save, rap_sheet_icon(false));
    icons
}

fn rap_sheet_icon(enabled: bool) -> Icon {
    icon(Id::SafeHouseRapSheet, 0x2FD8_B206, 0xAC22_F27E, enabled)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_menus_have_the_original_icons() {
        let main = icons(Kind::Main);
        assert_eq!(main.len(), 8, "the original's main menu, Alias Manager included, plus LAN and Online");
        assert!(main[0].enabled && main[1].enabled, "career and the challenge series open their screens");
        let alias = main.iter().find(|i| i.id == Id::AliasManager).expect("Alias Manager");
        assert!(alias.enabled, "Alias Manager opens the save and load rows");
        assert!(
            main.iter()
                .filter(|i| {
                    ![Id::Career, Id::Challenge, Id::QuickRace, Id::MyCars, Id::Options, Id::AliasManager, Id::LanPlay]
                        .contains(&i.id)
                })
                .all(|i| !i.enabled)
        );
        let categories = icons(Kind::Categories { pause: false, mods: false });
        assert_eq!(categories.len(), 9, "Original keeps Player, Control Options and Discord");
        let controls = categories.iter().find(|i| i.id == Id::Controls).expect("the Controls icon");
        assert_eq!(controls.texture, 0xA04A_7B26, "OMController's picture (docs/specs/frontend-menus.md, 2.2)");
        let options = categories.iter().position(|i| i.id == Id::ControlOptions).expect("Control Options");
        assert_eq!(categories[options - 1].id, Id::Controls, "Control Options follows Controls");
        let player = categories.iter().find(|i| i.id == Id::Category(Category::Player)).expect("the Player category");
        assert_eq!((player.texture, player.name), (0xD708_EFEF, 0xF760_EABE), "the original's Player icon");
        assert!(player.enabled);
        let pause = icons(Kind::Categories { pause: true, mods: false });
        assert_eq!(pause.len(), 7, "EA Trax and Credits remain absent in pause");
        assert_eq!(pause[3].id, Id::Category(Category::Player));
        assert_eq!(pause[4].id, Id::Controls);
        for pause in [false, true] {
            for mods in [false, true] {
                for style in crate::settings::UiStyle::ALL {
                    let icons = icons_for(Kind::Categories { pause, mods }, style);
                    let hud = icons.iter().position(|i| i.id == Id::Category(Category::Hud));
                    assert_eq!(hud, (style != crate::settings::UiStyle::Original).then_some(4));
                }
            }
        }
        assert!(pause[3].enabled);
        assert_eq!(icons(Kind::Pause)[0].name, 0x01BD_185C, "Resume Free Roam");
    }

    #[test]
    fn end_coop_shows_only_in_coop() {
        let solo = pause_icons(PauseCtx { coop: false, ..PauseCtx::default() });
        assert!(solo.iter().all(|i| i.id != Id::EndCoop), "no End Co-op outside a co-op session");
        let coop = pause_icons(PauseCtx { coop: true, ..PauseCtx::default() });
        let end = coop.iter().filter(|i| i.id == Id::EndCoop).collect::<Vec<_>>();
        assert_eq!(end.len(), 1, "one End Co-op row in a co-op session");
        assert!(end[0].enabled);
        assert_eq!(coop.len(), solo.len() + 1, "End Co-op is the only extra row");
        assert_eq!(coop.last().map(|i| i.id), Some(Id::Quit(QuitTo::Main)), "Quit stays last");
        let locked = pause_icons(PauseCtx { coop: true, coop_locked: true, ..PauseCtx::default() });
        let end = locked.iter().find(|i| i.id == Id::EndCoop).expect("End Co-op is still listed");
        assert!(!end.enabled, "greyed out while player 2 races or is chased");
    }

    #[test]
    fn the_career_row_says_start_until_the_first_safe_house_is_reached() {
        let name = |icons: &[Icon]| icons.iter().find(|i| i.id == Id::CareerResume).map(|i| i.name);
        assert_eq!(name(&career_icons(true, false, true)), Some(0x6005_281E), "Start Career in the prologue");
        assert_eq!(name(&career_icons(true, false, false)), Some(0xE072_DB21), "Resume Career after it");
    }

    #[test]
    fn the_co_op_career_is_offered_once_the_career_is_under_way() {
        let has_co_op = |icons: &[Icon]| icons.iter().any(|i| i.id == Id::CareerCoop);
        let under_way = career_icons(true, false, false);
        assert!(has_co_op(&under_way), "a started, unwon career past the prologue offers co-op");
        let resume = under_way.iter().position(|i| i.id == Id::CareerResume).expect("Resume Career");
        assert_eq!(under_way[resume + 1].id, Id::CareerCoop, "co-op follows Resume Career");
        assert!(!has_co_op(&career_icons(true, false, true)), "hidden in the prologue");
        assert!(!has_co_op(&career_icons(true, true, false)), "hidden once the career is won");
        assert!(!has_co_op(&career_icons(false, false, false)), "hidden before the career starts");
    }

    #[test]
    fn discord_has_its_own_category_icon_with_the_bundled_mark() {
        for pause in [false, true] {
            let categories = icons(Kind::Categories { pause, mods: false });
            let discord =
                categories.iter().find(|i| i.id == Id::Category(Category::Discord)).expect("the Discord category icon");
            assert_eq!(discord.texture, crate::ui::discord_icon::TEXTURE);
            assert!(discord.enabled);
        }
    }

    #[test]
    fn the_mods_page_is_listed_only_when_a_mod_has_rows() {
        for pause in [false, true] {
            let without = icons(Kind::Categories { pause, mods: false });
            assert!(without.iter().all(|i| i.id != Id::Category(Category::Mods)));
            let with = icons(Kind::Categories { pause, mods: true });
            let mods = with.iter().find(|i| i.id == Id::Category(Category::Mods)).expect("the Mods category icon");
            assert!(mods.enabled);
            assert_eq!(mods.texture, crate::ui::mod_icon::TEXTURE, "the mod manager's own picture");
            assert_eq!(with.len(), without.len() + 1);
        }
    }

    #[test]
    fn the_discord_mark_is_drawn_smaller_than_its_slot() {
        let categories = icons(Kind::Categories { pause: false, mods: false });
        let discord = categories.iter().find(|i| i.id == Id::Category(Category::Discord)).expect("Discord");
        assert!(draw_scale(discord) < 1.0, "the mark fills the slot unless it is drawn smaller");
        assert!((draw_scale(discord) - DISCORD_DRAW_SCALE).abs() < f32::EPSILON);
        let controls = categories.iter().find(|i| i.id == Id::Controls).expect("Controls");
        assert_eq!(draw_scale(controls), 1.0, "the package pictures keep their full slot");
    }

    #[test]
    fn ea_trax_and_credits_have_their_pictures_and_work() {
        let categories = icons(Kind::Categories { pause: false, mods: false });
        let ea_trax = categories.iter().find(|i| i.id == Id::EaTrax).expect("EA Trax");
        assert_eq!((ea_trax.texture, ea_trax.name), (0xC52C_CBF6, 0xDCFB_6B36), "the original's EA Trax picture");
        assert!(ea_trax.enabled);
        let credits = categories.iter().find(|i| i.id == Id::Credits).expect("Credits");
        assert_eq!((credits.texture, credits.name), (0x5100_9E20, 0x0905_101F), "the original's Credits picture");
        assert!(credits.enabled);
    }

    #[test]
    fn online_is_listed_dimmed_and_lan_opens_its_menu() {
        let main = icons(Kind::Main);
        let online = main.iter().find(|i| i.id == Id::Online).expect("Online");
        assert_eq!((online.texture, online.name), (0x2056_3D30, 0x74FB_90A8), "Main_Icon_Online, the label Online");
        assert!(!online.enabled);
        let lan = main.iter().find(|i| i.id == Id::LanPlay).expect("LAN");
        assert_eq!((lan.texture, lan.name), (0xD13A_2E66, 0x4D78_216D), "Main_Icon_LAN, the label lan");
        assert!(lan.enabled, "LAN play has its menu");
    }
}

#[cfg(test)]
#[path = "pause_playtest.rs"]
mod pause_playtest;
