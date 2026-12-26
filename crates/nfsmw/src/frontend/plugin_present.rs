//! Puts the front end's screens on the frame: one layer per screen through the theme composer, and the pages that have
//! just closed over them (`screens/leaving.rs`).

use std::sync::Arc;

use bevy_ecs::prelude::*;
use bevy_time::Time;
use bevy_window::{PrimaryWindow, Window};

use crate::frontend::flow::{Frontend, Stage};
use crate::frontend::ids::screen::WORLD_MAP;
use crate::frontend::screens::{IN_GAME_BACKGROUND, Leaving, MenuClock, MenuLayers, Page, Presented, one_foot};
use crate::frontend::world_map::Chrome;
use crate::gui::UiOutput;
use crate::input::{Bindings, InputPresentation};
use crate::ui::present::Screen;
use crate::ui::theme::{ElementId, MenuStyle, UiThemes, slot_layer};
use crate::ui::{Presenter, SharedAssets};

/// Draws the screens through the theme composer. Each screen with a menu slot fills that slot's cell once per frame
/// (the tree the presenter gets), and a slot another screen already took keeps its own tree. The menu slots are cleared
/// first, so a closed screen leaves no tree behind (`docs/specs/ui-themes-menus.md`, section 4).
#[allow(clippy::too_many_arguments)]
pub(super) fn present(
    fe: Res<Frontend>,
    assets: Res<SharedAssets>,
    mut presenter: ResMut<Presenter>,
    window: Single<&Window, With<PrimaryWindow>>,
    mut out: ResMut<UiOutput>,
    bindings: Res<Bindings>,
    input: Res<InputPresentation>,
    themes: Res<UiThemes>,
    time: Res<Time>,
    mut layers: Local<MenuLayers>,
    (mut clock, mut leaving): (Local<MenuClock>, Local<Leaving>),
) {
    let _trace = blackbox_trace::scope("Frontend: present");
    let screen = Screen { width: window.width(), height: window.height(), pixels_per_point: window.scale_factor() };
    // The presenter puts what it draws below what is already there, so the top screen goes first.
    let device = fe.script.as_ref().and_then(|s| s.device).unwrap_or(input.device);
    let frame = themes.frame();
    let lists = themes.menu_lists();
    lists.clear();
    let time_s = clock.tick(time.delta_secs());
    // A theme that recolours the FEng map draws its chrome over it. The presenter puts each call below the calls before
    // it (`movie` inserts its backdrop at the front for the same reason), so the chrome is presented FIRST to sit on top
    // of the map screen, which the loop presents after it. A screen stacked over the map (the GPS Yes/No `Dialog.fng`)
    // must stay on top, so the chrome is skipped while the map is not the top screen; the frozen map shows behind it.
    // No built-in theme recolours the map today: Remastered and Custom draw it whole (below).
    let map_on_top = fe.screens.top() == Some(WORLD_MAP);
    let chrome = themes.world_map_chrome();
    if chrome == Chrome::Recoloured && matches!(fe.stage, Stage::Map) && map_on_top {
        let legend = slot_layer(&themes, ElementId::WorldMapChrome, time.elapsed_secs());
        if !legend.nodes.is_empty() {
            presenter.0.present(&legend, &assets.0, screen, &mut out);
        }
    }
    // A LAN page covers the front end: it is drawn, the screens under it are composed (their cells stay current) but not
    // presented (`frontend/lan`).
    let lan_page = frame.lan().has_page();
    if lan_page {
        presenter.0.present(&slot_layer(&themes, ElementId::LanMenu, time_s), &assets.0, screen, &mut out);
    }
    let mut claimed: Vec<ElementId> = Vec::new();
    let reusable = themes.menus_are_static();
    // The layers of the screens, topmost first, and the pages among them that are seen off when they close.
    let seen_off = themes.pages_leave();
    let (mut shown, mut pages) = (Vec::new(), Vec::new());
    let mut foot_taken = false;
    // The race a marker offers leaves the game in view: the dark panel the original has under it stays out.
    let mut clear = false;
    let mut dumped = crate::parity::fe_dump::enabled().then(Vec::new);
    for Presented { tree, serial, slot, mut list, name } in fe.screens.presented(&bindings, device).into_iter().rev() {
        // The themed full-screen map replaces the FEng map screen, in its place in the stack (a dialog over it stays on top).
        if chrome == Chrome::Drawn && name.eq_ignore_ascii_case(WORLD_MAP) {
            shown.push(Arc::new(slot_layer(&themes, ElementId::WorldMapChrome, time.elapsed_secs())));
            continue;
        }
        if clear && name.eq_ignore_ascii_case(IN_GAME_BACKGROUND) {
            continue;
        }
        clear |= seen_off && list.as_ref().is_some_and(|list| list.style == MenuStyle::Event);
        if let Some(list) = list.as_mut().filter(|_| seen_off) {
            one_foot(list, &mut foot_taken);
        }
        let layer = match slot {
            // The topmost screen on a slot takes it. A screen under it on the same slot is drawn as its own tree.
            Some(slot) if !claimed.contains(&slot) => {
                claimed.push(slot);
                let page = list.as_ref().filter(|_| seen_off).map(|list| (list.title.clone(), list.style));
                if let Some(list) = list {
                    lists.set(slot.slot(), list);
                }
                frame.set_menu(slot.slot(), tree);
                // Under the Original theme the layer is the screen's tree, so it is composed again only for a new tree.
                let layer = layers.layer(slot, serial, reusable, || slot_layer(&themes, slot, time_s));
                pages.extend(page.map(|(title, style)| Page::new(slot, title, style, layer.clone())));
                layer
            }
            _ => tree,
        };
        if lan_page {
            continue;
        }
        shown.push(layer.clone());
        if let Some(d) = dumped.as_mut() {
            d.insert(0, (name, layer));
        }
    }
    // A page that has just closed goes out over the ones that are up.
    let gone = leaving.follow(pages, time_s);
    for layer in gone.iter().filter(|_| !lan_page).chain(shown.iter().map(Arc::as_ref)) {
        presenter.0.present(layer, &assets.0, screen, &mut out);
    }
    dumped.iter().for_each(|d| fe.screens.dump_frame(d));
    // A closed screen leaves no tree behind: the menu slots no screen took this frame are emptied (a slot that is not
    // set leaves the cell, and its generation, as it was).
    layers.keep_only(&claimed);
    for slot in ElementId::ALL.iter().filter(|slot| slot.is_menu() && !claimed.contains(slot)) {
        frame.clear_menu(slot.slot());
    }
}
