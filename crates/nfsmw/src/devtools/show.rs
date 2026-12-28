//! Drawing the panel that is up, and doing what it asks for.

use super::graphics_lab::{self, GraphicsLab};
use super::menu::{self, MenuAction, MenuView};
use super::metrics::Metrics;
use super::panels::{DevPanels, Panel, Request, VehiclePage};
use super::shot::Shot;
use super::{hud_scenarios, mods_panel, picture, vehicle, world_panel};
use crate::app::{Host, Picture};
use crate::garage::hosted;
use crate::modding::Mods;
use crate::settings::Settings;

/// What every panel may read or change.
pub(super) struct Panels<'a> {
    pub ctx: &'a egui::Context,
    pub dev: &'a mut DevPanels,
    pub host: &'a mut Host,
    pub settings: &'a mut Settings,
    pub lab: &'a mut GraphicsLab,
    pub metrics: &'a Metrics,
    /// What the picture is taken with, for the panels that show it.
    pub shot: &'a Shot,
    pub scenario: Option<&'a hud_scenarios::ActiveScenario>,
    /// `None` when the game was started without mods.
    pub mods: Option<&'a Mods>,
}

impl Panels<'_> {
    /// The page the console asked for, whether or not its panel is up yet.
    pub(super) fn go_to(&mut self) {
        let Some((panel, name)) = self.dev.go_to.take() else { return };
        let found = match panel {
            Panel::ExtraOptions => world_panel::page_named(&name).map(|page| self.dev.world_page = page),
            Panel::GraphicsLab => self.lab.go_to(&name),
            Panel::Vehicle => VehiclePage::named(&name).map(|page| self.dev.page = page),
            Panel::Garage => self.host.scene.garage().and_then(|model| crate::garage::go_to(model, &name)),
            Panel::Mods => {
                let rows = self.mods.map(|mods| mods.manager().rows()).unwrap_or_default();
                self.dev.mods_panel.go_to(&name, &rows)
            }
            Panel::Menu | Panel::Console => None,
        };
        if found.is_none() {
            log::warn!("{} has no page called {name:?}", panel.label());
        }
    }

    pub(super) fn home(&mut self) {
        graphics_lab::read_environment(self.lab, self.host.scene.as_ref());
        let view = MenuView {
            garage: self.host.scene.garage().is_some(),
            state: self.host.scene.extra_options(),
            shot: self.dev.prefs.shot,
            recording: self.lab.recorder.recording(),
            lab: self.lab,
            settings: self.settings,
            scenario: self.scenario.map(|active| active.0.name()),
            status: self.metrics.short_line(),
            message: self.dev.message.clone(),
        };
        for action in menu::show(self.ctx, view) {
            self.home_action(action);
        }
    }

    fn home_action(&mut self, action: MenuAction) {
        let said = match action {
            MenuAction::Open(panel) => {
                self.dev.request(Request::Open { panel, from_menu: true });
                None
            }
            MenuAction::Metrics(level) => {
                self.settings.show_metrics = level;
                world_panel::save_overlays(self.settings);
                None
            }
            MenuAction::Shot(on) => {
                self.dev.prefs.shot = on;
                None
            }
            MenuAction::CopyShot => {
                self.ctx.copy_text(self.shot.line());
                Some("Copied.".to_owned())
            }
            MenuAction::Picture => Some(match picture::file(None) {
                Ok(path) => {
                    let said = format!("Saved in {}", path.display());
                    self.host.picture = Some(Picture::new(path, true));
                    said
                }
                Err(error) => error,
            }),
            MenuAction::ToggleTrace => {
                self.lab.recorder.toggle();
                None
            }
            MenuAction::Option(action) => Some(world_panel::option(self.host, action)),
            MenuAction::Failed(error) => Some(error),
        };
        if let Some(said) = said {
            self.dev.message = Some(said);
        }
    }

    pub(super) fn mods(&mut self) {
        let state = &mut self.dev.mods_panel;
        let message = self.dev.message.clone();
        let view = match self.mods {
            None => mods_panel::View { message, ..Default::default() },
            Some(mods) => {
                state.changes.get_or_insert_with(|| mods.changes());
                let chosen = state.chosen.as_deref().unwrap_or_default();
                mods_panel::View {
                    rows: mods.manager().rows(),
                    broken: mods.rejected().iter().filter(|r| r.id.is_none()).map(|r| r.summary()).collect(),
                    settings: crate::modding::menu_rows(mods.bridge()),
                    games: mods.other_games().clone(),
                    needs: mods.needs(chosen),
                    replaced: mods.bridge().replacement_counts(chosen),
                    texture_files: nfsmw_data::texture_packs::active()
                        .and_then(|packs| packs.sources().iter().find(|source| source.spec.id == chosen))
                        .map(|source| (source.replaced(), source.file_count())),
                    clashes: mods.bridge().replacement_clashes(),
                    message,
                }
            }
        };
        let asks = mods_panel::show(self.ctx, state, &view);
        let Some(mods) = self.mods else { return };
        for ask in asks {
            let said = match ask {
                mods_panel::Ask::Prefer(id) => {
                    mods.manager().prefer(&id).map(|()| "Priority saved. Restart to use the new order.".to_owned())
                }
                mods_panel::Ask::Switch(at) => mods.switch(at).map(|on| {
                    let live = view.rows.get(at).is_some_and(|row| row.live);
                    let word = if on { "On" } else { "Off" };
                    if live { format!("{word}.") } else { format!("{word} when the game starts again.") }
                }),
                mods_panel::Ask::Set(handle, value) => {
                    crate::modding::choose_menu_row(mods.bridge(), handle, value);
                    continue;
                }
                mods_panel::Ask::Folder(game, folder) => mods.set_other_game(game, &folder).map(|()| {
                    self.dev.mods_panel.forget(game);
                    "Saved. The mods that read it load when the game starts again.".to_owned()
                }),
            };
            self.dev.message = Some(said.unwrap_or_else(|error| error));
        }
    }

    pub(super) fn world(&mut self) {
        if !self.dev.spawner.loaded() {
            let cars = self.host.scene.garage().map(|model| model.cars.iter());
            let names = cars.map(|cars| cars.map(|car| (car.folder.clone(), car.name.clone())).collect::<Vec<_>>());
            let dir = self.host.scene.vehicle().and_then(|scene| scene.install_dir());
            self.dev.spawner.load(dir, &names.unwrap_or_default());
        }
        graphics_lab::read_environment(self.lab, self.host.scene.as_ref());
        let traffic =
            world_panel::shows_traffic(self.dev.world_page).then(|| self.host.scene.traffic_status()).flatten();
        let view = world_panel::View {
            state: self.host.scene.extra_options(),
            lab: self.lab,
            settings: self.settings,
            prefs: &mut self.dev.prefs,
            spawner: &mut self.dev.spawner,
            shot: self.shot,
            traffic,
            status: self.metrics.short_line(),
        };
        let asks = world_panel::show(self.ctx, &mut self.dev.world_page, view);
        world_panel::run(self.ctx, asks, self.host, self.shot);
    }

    pub(super) fn cars(&mut self) {
        let Some(model) = self.host.scene.garage() else { return };
        let Some(selection) = crate::garage::show(self.ctx, model, self.settings) else { return };
        let result = self.wear(selection);
        if let Some(model) = self.host.scene.garage() {
            model.message = Some(result);
        }
    }

    /// Put the car, paint and parts of `selection` on the driven car.
    fn wear(&mut self, selection: crate::garage::Selection) -> Result<String, String> {
        let renderer = self.host.renderer.as_mut().ok_or("the renderer is not ready")?;
        let applied = self.host.scene.apply_garage(renderer.as_mut(), selection);
        applied.map(|()| "Done.".to_owned()).map_err(|error| format!("{error:#}"))
    }

    /// The vehicle panel: the pages of the vehicle's own options, and the pages the garage hosts, whose changes are applied the
    /// way the F6 garage applies them.
    pub(super) fn vehicle(&mut self) {
        vehicle::ensure_gear_catalogue(self.host.scene.vehicle().and_then(|scene| scene.install_dir()));
        let gear = vehicle::current_gear();
        let options = self.host.scene.vehicle().and_then(|scene| scene.options());
        let before = self.host.scene.garage().and_then(hosted::begin);
        let view = vehicle::PanelView {
            options: options.as_ref(),
            gear: gear.as_deref(),
            message: self.dev.message.as_deref(),
            hosted: before.is_some(),
        };
        let (host, settings) = (&mut *self.host, &mut *self.settings);
        let mut hosted_page = |ui: &mut egui::Ui, page: VehiclePage| {
            let Some(model) = host.scene.garage() else { return };
            match page {
                VehiclePage::Setups => hosted::setups(ui, model),
                VehiclePage::Tuning => hosted::tuning(ui, model),
                VehiclePage::Lights => hosted::lights(ui, model),
                VehiclePage::Appearance => hosted::appearance(ui, model, settings),
                VehiclePage::Parts | VehiclePage::Performance | VehiclePage::Gear => {}
            }
        };
        let actions = vehicle::show(self.ctx, &view, &mut self.dev.page, &mut hosted_page);
        for action in actions {
            self.dev.message = Some(self.vehicle_action(action).unwrap_or_else(|error| error));
        }
        let Some(before) = before else { return };
        let Some(selection) = self.host.scene.garage().and_then(|model| hosted::changed(model, &before)) else {
            return;
        };
        self.dev.message = Some(self.wear(selection).unwrap_or_else(|error| error));
    }

    fn vehicle_action(&mut self, action: vehicle::PanelAction) -> Result<String, String> {
        match action {
            vehicle::PanelAction::Vehicle(change) => {
                let renderer = self.host.renderer.as_mut().ok_or("the renderer is not ready")?;
                let scene = self.host.scene.vehicle().ok_or("no vehicle on show")?;
                scene.change(renderer.as_mut(), &change)
            }
            vehicle::PanelAction::Gear { part, id } => {
                let worn = match id.is_empty() {
                    true => "the rider's own gear",
                    false => &id,
                };
                let kept = crate::garage::rider_gear::commit(part, &id);
                kept.map(|()| format!("{}: {worn}", part.label())).map_err(|error| format!("{error:#}"))
            }
        }
    }
}
