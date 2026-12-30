//! The Bevy plugin: loads the HUD, copies the scene's state into it each frame, and presents it.

use bevy_app::{App, Plugin, Update};
use bevy_ecs::prelude::*;
use bevy_time::Time;
use bevy_window::{PrimaryWindow, Window};
use blackbox_feng::{PackageId, Runtime};
use blackbox_ui::{ThemeId, UiTree};
use game_install::GameDir;
use nfsmw_career::regions::MapVariant;

use super::asi_skin::{self, AsiSkin};
use super::bind::HudBinding;
use super::blip_styles;
use super::busted_overlay::{BustedOverlay, OVERLAY_PACKAGE};
use super::custom_feed::{self, Sources};
use super::event_tiles::{EventTiles, install_loader};
use super::frame_cache::{FrameCache, TreeKey};
use super::joined_map::JoinedMaps;
use super::lan_layer::present_lan;
use super::map_ink::InkedMaps;
use super::map_mode::apply_map_mode;
use super::map_source::{MapSource, resolve_stem};
use super::message_card::{CARD_PACKAGE, MessageCard, play_posts};
use super::minimap::MinimapBinding;
use super::notify::{HudNotifications, intense};
use super::passage::Passage;
use super::radio::RadioHud;
use super::state::HudState;
use super::trax::{self, TraxBinding};
use super::viewport::{HudViewport, parameters};
use super::withdrawn::Drawn;
use crate::app::{FrameSet, Host};
use crate::career::CareerHandle;
use crate::gui::UiOutput;
use crate::settings::{Settings, SpeedUnits, UiStyle};
use crate::ui::present::Screen;
use crate::ui::theme::original::FengSource;
use crate::ui::theme::{ElementId, UiThemes, slot_layer};
use crate::ui::{AssetsLoad, Catalog, Job, Presenter, SharedAssets, UiAssets, UiLoading};

/// The package that is the in-game HUD, and the files that hold it.
const HUD_PACKAGE: &str = "HUD_SingleRace.fng";
/// The HUD of a drag race (layout number 2, `docs/specs/race-mode.md` section 6).
const DRAG_PACKAGE: &str = "HUD_Drag.fng";
const HUD_FILES: [&str; 2] = ["GLOBAL/InGameB.bun", "GLOBAL/INGAMEC.BUN"];

pub struct HudPlugin {
    pub dir: GameDir,
    /// What the HUD shows until a scene provides its own state.
    pub initial: HudState,
    /// The career the minimap's map variant follows (the same handle the front end and the world hold). Empty outside
    /// career mode, where the full map shows.
    pub career: CareerHandle,
}

#[derive(Resource)]
struct Hud {
    runtime: Runtime,
    language: crate::ui::LanguageWatch,
    package: PackageId,
    binding: HudBinding,
    viewport: HudViewport,
    /// The map variants whose tiles are loaded: the minimap switches only among these (`minimap::usable_variant`).
    map_variants: Vec<MapVariant>,
    /// The tiles of the running race's event, read on demand (`docs/specs/race-minimap.md`).
    event_tiles: EventTiles,
    inked: InkedMaps,   // The maps redrawn for the Custom map (`hud/map_ink`).
    joined: JoinedMaps, // Pictures of a world with Carbon's city in it (`hud/joined_map`).
    /// The original EA Trax chyron, when the install has it.
    trax: Option<TraxBinding>,
    /// The busted overlay, when the install has it (`busted_overlay.rs`).
    overlay: Option<BustedOverlay>,
    /// The race's message card, when the install has it (`message_card.rs`).
    card: Option<MessageCard>,
    /// The drag race HUD, when the install has it: it takes the place of the race HUD while a drag race runs.
    drag: Option<DragHud>,
    /// What the trees in the frame cell were built from, and the layers composed from them (`frame_cache.rs`).
    cache: FrameCache,
}

/// `HUD_Drag.fng` with its own binding and viewport, in the same runtime.
struct DragHud {
    package: PackageId,
    binding: HudBinding,
    viewport: HudViewport,
}

impl Plugin for HudPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<super::RadioHud>().add_systems(Update, super::radio::update.in_set(FrameSet::SceneUpdate));
        // The HUD loader and the UI loader run side by side (`ui/loading.rs`).
        let assets = crate::ui::ensure(app, &self.dir);
        let custom = app.world().get_resource::<Settings>().is_some_and(|s| s.ui_style == UiStyle::Custom);
        let dir = self.dir.clone();
        app.world_mut().resource_mut::<UiLoading>().begin(LOAD);
        let (ready, shared) = (resource_exists::<Hud>, resource_exists::<SharedAssets>);
        app.insert_resource(AsiSkin::new(self.dir.clone()))
            .insert_resource(PendingHud(Job::spawn("hud-load", move || {
                if custom {
                    crate::ui::theme::custom::art::grit_image();
                }
                load(&dir, &assets)
            })))
            .insert_non_send(self.career.clone())
            .insert_resource(self.initial.clone())
            .add_systems(Update, poll.in_set(FrameSet::Prepare).run_if(resource_exists::<PendingHud>))
            // The scene's update moves the world first, so the HUD reads the frame it draws.
            .add_systems(
                Update,
                sync.in_set(FrameSet::SceneUpdate)
                    .after(crate::app::render::update_scene)
                    .run_if(ready)
                    .run_if(resource_exists::<SharedAssets>),
            )
            // A `--hud-scenario` run writes its fixture over the scene's state (`devtools/hud_scenarios`); without the
            // flag the resource is absent and the system never runs.
            .add_systems(
                Update,
                crate::devtools::hud_scenarios::apply
                    .in_set(FrameSet::SceneUpdate)
                    .after(sync)
                    .before(notify)
                    .run_if(ready)
                    .run_if(resource_exists::<crate::devtools::hud_scenarios::ActiveScenario>),
            )
            .add_systems(
                Update,
                raise
                    .in_set(FrameSet::SceneUpdate)
                    .after(sync)
                    .after(crate::devtools::hud_scenarios::apply)
                    .run_if(ready),
            )
            .init_resource::<HudNotifications>()
            .add_systems(Update, notify.in_set(FrameSet::SceneUpdate).after(sync))
            .add_systems(Update, super::notify::output.in_set(FrameSet::SceneUpdate).after(notify))
            .add_systems(Update, super::map_keys::apply.in_set(FrameSet::SceneUpdate).after(sync))
            .add_systems(Update, super::player_rows::apply.in_set(FrameSet::SceneUpdate).after(sync))
            .add_systems(Update, present.in_set(FrameSet::Hud).in_set(super::HudPresent).run_if(ready).run_if(shared))
            .add_systems(Update, present_lan.in_set(FrameSet::Hud).after(present).run_if(ready).run_if(shared));
        super::split::install(app);
    }
}

/// The name of the HUD's load in [`UiLoading`].
const LOAD: &str = "the HUD";

/// What the HUD's loader thread builds: the split-screen HUDs and the HUD, each `None` when the install lacks it.
#[derive(Default)]
struct Loaded {
    split: Option<super::split::SplitHuds>,
    hud: Option<Hud>,
}

/// The HUD being built on its loader thread.
#[derive(Resource)]
struct PendingHud(Job<Loaded>);

/// Reads the HUD's packages, waits for the UI assets that load beside them, and builds the HUDs over both. On the
/// loader thread.
fn load(dir: &GameDir, assets: &AssetsLoad) -> Loaded {
    let catalog = Catalog::load(dir, &HUD_FILES);
    let Some(assets) = assets.wait() else { return Loaded::default() };
    Loaded { split: super::split::load(dir, &assets), hud: build(dir, &assets, &catalog) }
}

/// The HUD of the install, `None` when it has no race HUD.
fn build(dir: &GameDir, assets: &UiAssets, catalog: &Catalog) -> Option<Hud> {
    let Some(package) = catalog.find(HUD_PACKAGE).cloned() else {
        log::warn!("the HUD is off: the install has no {HUD_PACKAGE}");
        return None;
    };
    log::info!(
        "HUD: {} objects, {} resources without a texture",
        package.objects.len(),
        assets.missing_resources(&package).len()
    );
    let mut runtime = crate::ui::runtime();
    let package = runtime.load(package);
    let minimap = MinimapBinding::open_city(&runtime, package, dir, assets);
    // The full map is the one `open_city` opened; the other two variants count when their tiles open too.
    let map_variants: Vec<MapVariant> = [MapVariant::Unlock1, MapVariant::Unlock2]
        .into_iter()
        .filter(|v| MinimapBinding::open_variant(&runtime, package, dir, assets, *v).is_some())
        .chain(minimap.is_some().then_some(MapVariant::Full))
        .collect();
    let mut binding = HudBinding::new(&mut runtime, package).with_minimap(minimap);
    // Before the viewport: its icons take the minimap's side with the others.
    for style in blip_styles::map_icon_styles() {
        binding.add_blip_style(&mut runtime, package, style);
    }
    let viewport = HudViewport::new(&runtime.tree(package), &binding.blip_icon_hashes());
    let trax = trax::load(dir, &mut runtime);
    let overlay = catalog.find(OVERLAY_PACKAGE).cloned().map(BustedOverlay::new);
    // The screen files are shared with the front end through the session memo, so this reads nothing twice.
    let card = Catalog::load(dir, &crate::ui::SCREEN_FILES).find(CARD_PACKAGE).cloned().map(MessageCard::new);
    let drag = catalog.find(DRAG_PACKAGE).cloned().map(|drag| {
        let package = runtime.load(drag);
        let binding = HudBinding::new(&mut runtime, package);
        let viewport = HudViewport::new(&runtime.tree(package), &[]);
        DragHud { package, binding, viewport }
    });
    let event_tiles = EventTiles::new(install_loader(dir.clone()));
    Some(Hud {
        runtime,
        language: crate::ui::LanguageWatch::default(),
        package,
        binding,
        viewport,
        map_variants,
        event_tiles,
        inked: InkedMaps::default(),
        joined: Default::default(),
        trax,
        overlay,
        card,
        drag,
        cache: FrameCache::default(),
    })
}

/// Puts the HUDs in place once they are built.
fn poll(mut commands: Commands, mut pending: ResMut<PendingHud>, mut loading: ResMut<UiLoading>) {
    let Some(loaded) = pending.0.take() else { return };
    commands.remove_resource::<PendingHud>();
    loading.end(LOAD);
    if let Some(split) = loaded.split {
        commands.insert_resource(split);
    }
    if let Some(hud) = loaded.hud {
        commands.insert_resource(hud);
    }
}

/// Take the state the scene wants shown. A scene without telemetry leaves the idle HUD (`--hud` in a viewer).
/// The minimap setting decides whether the scene's map position is shown and how the picture is turned. The career
/// stage decides which map the minimap shows, and a running race's own tiles take its place (`hud/map_source.rs`).
fn sync(
    host: NonSend<Host>,
    career: NonSend<CareerHandle>,
    settings: Res<Settings>,
    (assets, mut presenter): (Res<SharedAssets>, ResMut<Presenter>),
    windows: Query<&Window, With<PrimaryWindow>>,
    mut state: ResMut<HudState>,
    mut hud: ResMut<Hud>,
) {
    let _trace = blackbox_trace::scope("HUD: sync telemetry");
    match host.scene.hud_state() {
        Some(s) => *state = s,
        // A scene without a HUD (a menu after the player quit the world): no race decides the map any more.
        None => state.map_source = MapSource::Stage,
    }
    // A split-screen race draws the two players' HUDs instead (`hud/split`).
    if host.scene.split_active() {
        state.visible = false;
    }
    // The unit is the player's setting, not the scene's: every HUD look reads it from here.
    state.apply_units(settings.speed_units == SpeedUnits::Imperial);
    // World-space markers project into the window the HUD is drawn over, in the presenter's logical pixels.
    if let (Some(camera), Ok(window)) = (state.camera.as_mut(), windows.single()) {
        camera.viewport = [window.width(), window.height()];
        camera.bend = blackbox_gfx::LensBend::new(settings.film_effects().lens);
    }
    let hud = &mut *hud;
    hud.event_tiles.update(state.map_source.event(), &assets.0);
    let stage = career.with(|c| c.stage());
    if state.visible && state.map_source == MapSource::Stage {
        presenter.0.prepare_map(&assets.0, hud.joined.world_texture(stage));
    }
    let stem = resolve_stem(&state.map_source, stage, |v| hud.map_variants.contains(&v), hud.event_tiles.ready_stem());
    if let Some(minimap) = hud.binding.minimap_mut() {
        hud.joined.show(minimap, stem, &state, &assets.0);
        state.map_picture =
            match settings.ui_style == UiStyle::Custom && hud.inked.wanted(settings.hud_options.map_mode) {
                true => {
                    // A race's own tiles show less of the city and its route, which the Custom map draws itself.
                    let stage = resolve_stem(&MapSource::Stage, stage, |v| hud.map_variants.contains(&v), None);
                    hud.inked.show(minimap, stage, hud.joined.ready(), &assets.0)
                }
                false => None,
            };
    }
    apply_map_mode(&mut state, &settings);
}

/// Puts the full-screen packages up and down as the frame's state asks: the message card and the busted overlay with its
/// messages and its line.
fn raise(state: Res<HudState>, mut hud: ResMut<Hud>) {
    let hud = &mut *hud;
    if let Some(card) = hud.card.as_mut() {
        card.set_shown(&mut hud.runtime, state.message_card);
    }
    if let Some(overlay) = hud.overlay.as_mut() {
        overlay.set_shown(&mut hud.runtime, state.busted_overlay);
        overlay.cue(&mut hud.runtime, state.busted_overlay_cue);
        match state.busted_overlay_text {
            Some(label) => overlay.fixed_line(&mut hud.runtime, label),
            None => overlay.suspect_line(&mut hud.runtime, state.busted_summary.as_ref()),
        }
    }
}

/// Feeds the frame's HUD events to the notifications at the player's `[hud_extras] notifications` level, ages them, and
/// takes the dismiss action.
fn notify(
    state: Res<HudState>,
    settings: Res<Settings>,
    time: Res<Time>,
    actions: Option<Res<crate::input::ActionState>>,
    mut notifications: ResMut<HudNotifications>,
) {
    notifications.take_events(&state, settings.hud_options.notifications);
    notifications.tick(time.delta_secs(), intense(&state));
    if actions.is_some_and(|actions| actions.just_pressed(crate::input::Action::DismissNotification)) {
        notifications.dismiss_oldest();
    }
}

/// Draws the HUD through the theme composer (`ui/theme/compose.rs`). Each frame the plugin stores each source's tree in
/// the frame cell, transformed (the chyron placed, the HUD viewported, the busted overlay as it is). The layers are then
/// composed from the active theme's slots and presented in order: the radio layer, the HUD, the busted overlay.
#[allow(clippy::too_many_arguments)]
fn present(
    mut hud: ResMut<Hud>,
    state: Res<HudState>,
    radio: Res<RadioHud>,
    notifications: Res<HudNotifications>,
    settings: Res<Settings>,
    time: Res<Time>,
    assets: Res<SharedAssets>,
    themes: Res<UiThemes>,
    mut presenter: ResMut<Presenter>,
    mut asi: ResMut<AsiSkin>,
    window: Single<&Window, With<PrimaryWindow>>,
    mut out: ResMut<UiOutput>,
    (mut drawn, mut passage): (Local<Drawn>, Local<Passage>),
    (bindings, input): (Option<Res<crate::input::Bindings>>, Option<Res<crate::input::InputPresentation>>),
) {
    let _trace = blackbox_trace::scope("HUD: bind / animate / compose / present");
    // A theme that fills the banner with its own component draws the world's cards too, so the world's egui cards stay
    // out (`cards.rs`).
    let routed =
        !themes.hud_is_static() && themes.provided_by(ElementId::Banner).is_some_and(|id| id != ThemeId::Original);
    super::set_cards_routed(routed);
    let card_age = hud.card.as_mut().and_then(|card| card.advance(time.delta_secs()));
    let sources = |screen: Screen| Sources {
        state: &state,
        settings: &settings,
        notifications: &notifications,
        time: &time,
        screen,
        bindings: bindings.as_deref(),
        input: input.as_deref(),
        card_age,
        radar_reveal: 1.0,
        map_face: None,
        total_bounty: None,
    };
    if !state.busted_overlay {
        themes.custom().end_camera();
    }
    // The message card is a full-screen package of its own: it alone runs and is drawn while it is up. A scene that hides the
    // HUD during an arrest keeps the busted overlay over the frame the same way.
    let hidden = !state.visible || !settings.hud;
    let card = hud.card.as_ref().and_then(MessageCard::shown).map(|card| (card, ElementId::Banner));
    let overlay = hud.overlay.as_ref().and_then(BustedOverlay::shown).filter(|_| hidden);
    // Under Custom the HUD fades as it goes and as it comes back.
    let screen = Screen { width: window.width(), height: window.height(), pixels_per_point: window.scale_factor() };
    let fades = themes.pages_leave();
    if hidden || card.is_some() {
        let on = (&mut *presenter, &*assets.0);
        passage.draw_leaving((time.delta_secs(), fades), &hud.cache, on, screen, &mut out);
    }
    if let Some((package, slot)) = card.or_else(|| overlay.map(|overlay| (overlay, ElementId::BustedOverlay))) {
        drawn.shown();
        hud.runtime.update(time.delta_secs());
        play_posts(&mut hud.runtime);
        let tree = match custom_feed::draws_alone(&themes, slot) {
            true => {
                custom_feed::fill(&themes, &sources(screen));
                slot_layer(&themes, slot, time.elapsed_secs())
            }
            false => hud.runtime.tree(package),
        };
        presenter.0.present(&tree, &assets.0, screen, &mut out);
        if slot == ElementId::BustedOverlay {
            crate::parity::fe_dump::note_drawn("BUSTED_OVERLAY.fng", 1); // drawn (its object count is not taken)
        }
        return;
    }
    if hidden {
        drawn.hidden(&mut out, window.scale_factor());
        return;
    }
    drawn.shown();
    passage.come(time.delta_secs(), fades);
    let hud = &mut *hud;
    // The RadioCard slot decides the radio look. The EA Trax chyron plays and is drawn only where the active theme
    // leaves that slot to Original; a theme that replaces it (Custom's card) gets no chyron.
    // Under the Original theme every slot is Original's, so no slot has to be resolved to know it.
    let static_hud = themes.hud_is_static();
    // The CustomHUD plugin's gauge skin replaces the stock gauges of the Original HUD, when the install has the plugin.
    let skin_on = asi.sync(asi_skin::wanted(&settings, &state, static_hud), &state.car_dir, &assets.0);
    let chyron_shown = static_hud || themes.provided_by(ElementId::RadioCard) == Some(ThemeId::Original);
    // A drag race shows its own package; the other package rests (its objects are not updated or drawn).
    let drag = hud.drag.as_mut().filter(|_| state.drag);
    let (package, binding, viewport) = match drag {
        Some(drag) => (drag.package, &mut drag.binding, &drag.viewport),
        None => (hud.package, &mut hud.binding, &hud.viewport),
    };
    binding.set_mirror_shown(settings.rear_view_mirror);
    // The Custom look tells the infractions in its notices.
    binding.set_infractions_told(static_hud || themes.provided_by(ElementId::Notifications) != Some(ThemeId::Custom));
    binding.advance_mirror_fade(time.delta_secs());
    binding.advance_map(&settings, time.delta_secs());
    binding.apply(&mut hud.runtime, &state);
    if let Some(trax) = hud.trax.as_mut() {
        let song = chyron_shown.then(|| radio.song().zip(radio.serial())).flatten();
        trax.apply(&mut hud.runtime, song);
    }
    hud.language.apply(&mut hud.runtime);
    hud.runtime.update(time.delta_secs());
    binding.finish_frame(&mut hud.runtime, &state);
    if let Some(trax) = hud.trax.as_ref() {
        trax.keep_text(&mut hud.runtime);
    }
    play_posts(&mut hud.runtime);
    let frame = themes.frame();
    // The card places itself from the HUD layout, so it takes the feed, not the viewport.
    themes.radio().set(&radio, screen, settings.hud_layout);
    // The Remastered cluster reads the drive state the same way.
    themes.drive().set(&state, screen);
    // The Custom HUD reads one richer feed: the frame's state, the options and the clock. Nothing reads it under Original,
    // so it is not filled there.
    if !static_hud {
        custom_feed::fill_bound(&themes, sources(screen), binding);
    }
    // A tree is rebuilt only when its package changed since the frame it was built for, or the viewport moved; the
    // cell then keeps its generation and the composed layers below are reused as well.
    let placement = parameters(screen, settings.hud_layout);
    let key = |package: PackageId, runtime: &Runtime| TreeKey::new(package, runtime.revision(package), placement);
    match (chyron_shown, hud.trax.as_ref()) {
        (true, Some(trax)) => {
            let chyron = trax.package();
            hud.cache.refresh(&frame, FengSource::Chyron, key(chyron, &hud.runtime), |tree| {
                hud.runtime.tree_into(chyron, tree);
                trax.place(tree, screen, settings.hud_layout);
            });
        }
        _ => hud.cache.clear(&frame, FengSource::Chyron),
    }
    // The viewport is applied to the source tree (its `index` is the position), never to the composed tree.
    hud.cache.refresh(&frame, FengSource::Hud, key(package, &hud.runtime).hiding(skin_on), |tree| {
        hud.runtime.tree_into(package, tree);
        viewport.apply(tree, screen, settings.hud_layout);
        if skin_on {
            asi_skin::hide_stock(tree);
        }
    });
    match hud.overlay.as_ref().and_then(BustedOverlay::shown) {
        Some(overlay) => {
            let key = TreeKey::new(overlay, hud.runtime.revision(overlay), (1.0, 0.0));
            hud.cache.refresh(&frame, FengSource::BustedOverlay, key, |tree| hud.runtime.tree_into(overlay, tree));
        }
        None => hud.cache.clear(&frame, FengSource::BustedOverlay),
    }
    // The presenter puts each call's meshes over the ones of the calls before it, so the chyron (or the card) goes
    // first, the HUD over it, and the busted overlay last, as the presenter always drew them.
    let time_s = time.elapsed_secs();
    // Under the Original theme the composed HUD layer is the HUD tree of the cell node for node (`compose_tests.rs`;
    // only the `parent` links of the slot roots differ, and nothing draws from them), so it is presented as it is and
    // the layers kept here hold an empty one. The other themes compose theirs every frame.
    let source = static_hud.then(|| frame.get(FengSource::Hud)).flatten();
    let layers = hud.cache.layers(frame.generation(), static_hud, || {
        [
            slot_layer(&themes, ElementId::RadioCard, time_s),
            if static_hud { UiTree::default() } else { super::player_rows::layer(&themes, &state, time_s) },
            slot_layer(&themes, ElementId::BustedOverlay, time_s),
        ]
    });
    let [radio_layer, hud_composed, busted_layer] = layers;
    let hud_tree = source.as_deref().or_else(|| (!static_hud).then_some(hud_composed));
    if hud_tree.is_some_and(|t| !t.nodes.is_empty()) {
        let drawn = hud_tree.map_or(0, |t| t.draw_order.len());
        crate::parity::fe_dump::note_drawn(if state.drag { DRAG_PACKAGE } else { HUD_PACKAGE }, drawn);
    }
    // The skin's gauges go over the HUD and under the busted overlay.
    let skin_tree = skin_on.then(|| asi.frame(&assets.0, &state, screen, time.delta_secs())).flatten();
    let coming = [Some(radio_layer), hud_tree].map(|tree| passage.over(tree));
    let [radio_layer, hud_tree] = [coming[0].as_ref().or(Some(radio_layer)), coming[1].as_ref().or(hud_tree)];
    presenter.0.pace(passage.pictures());
    for layer in [radio_layer, hud_tree, skin_tree.as_ref(), Some(busted_layer)].into_iter().flatten() {
        if layer.nodes.is_empty() {
            continue;
        }
        presenter.0.present(layer, &assets.0, screen, &mut out);
    }
    presenter.0.pace(None);
}
