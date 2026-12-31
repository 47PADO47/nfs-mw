//! The HUD of the world scene: the drive's state, with the traffic's and the map's blips on the minimap.

use glam::Vec3;
use nfsmw_career::settings::PROLOGUE_STAGE;
use nfsmw_data::gameplay::{ActivityKind, ActivityMarker, GameplayData, Race, RaceType};

use super::hud_pursuit::{chase_summary, pursuit_board};
use super::players::LEAD;
use super::{View, WorldScene, space};
use crate::hud::{
    AUTO_SHOP, CAR_LOT, MapBlip, RACE_CIRCUIT, RACE_DRAG, RACE_KNOCKOUT, RACE_SPEEDTRAP, RACE_SPRINT, RACE_TOLLBOOTH,
    SAFE_HOUSE,
};

impl WorldScene {
    /// Whether a cutscene (an in-engine scene or a story movie) has the screen: no HUD and no world markers then.
    pub(super) fn cutscene_playing(&self) -> bool {
        self.nis.is_playing() || self.story_movie.is_playing()
    }

    /// Whether the HUD is drawn this frame: the rule of `hud_state` and `hud_frame`, without building the frame.
    pub(super) fn hud_shown(&self) -> bool {
        if self.moment.hides_hud() || self.moment_shots.cams.hides_hud() || self.cutscene_playing() {
            return false;
        }
        if self.view == View::Fly {
            return false;
        }
        let Some(drive) = self.players.lead() else { return false };
        if drive.camera_looking_back(self.camera_mode) && !self.tuning.show_hud_on_look_back {
            return false;
        }
        drive.has_sim()
    }

    /// The HUD for this frame. Hidden in the fly view and while there is no car yet.
    pub(super) fn hud_frame(&self) -> Option<crate::hud::HudState> {
        let hidden = Some(crate::hud::HudState { visible: false, ..Default::default() });
        if self.view == View::Fly {
            return hidden;
        }
        // No car yet (the world is still loading): hidden, not the idle HUD a viewer shows.
        let mut hud = self.players.lead().and_then(|drive| drive.hud_state()).or(hidden);
        if let Some(state) = hud.as_mut() {
            state.skin = self.garage.applied.gauges.skin;
            state.gauge_colors = self.garage.applied.gauges.colors();
            if let Some(blip) = self.route_blip() {
                state.blips.push(blip);
            }
            // The co-op guest's car, for the world map's second mark.
            state.second_player = self.players.first_guest().map(|drive| {
                let pose = drive.pose();
                crate::scenes::world::split::map_position(pose.position, pose.rotation * Vec3::X)
            });
            if let Some(traffic) = self.traffic.as_ref() {
                traffic.map_blips(&mut state.blips);
                self.breaker_icons.blips(traffic.is_pursuing(), &mut state.blips);
                let mut meter = 0.0;
                if let Some(drive) = self.players.lead() {
                    let player = drive.player_view();
                    meter = traffic.pursuit_meter(player.position, player.speed);
                }
                state.vehicle_heat = traffic.vehicle_heat();
                state.cops_engaged = traffic.cops_engaged();
                state.cops_damaged = traffic.cops_damaged();
                state.pursuit = pursuit_board(traffic, meter);
                state.busted = self.busted_meter_for(LEAD, traffic);
                state.busted_overlay = traffic.busted_overlay();
                state.busted_summary = state.busted_overlay.then(|| chase_summary(traffic));
                state.pursuit_phase = traffic.pursuit_phase();
                state.police_intel = traffic.police_intel();
            }
            state.radar = self.detector();
            state.cop_nearby = state.radar.is_some();
            self.career.hud.apply(state);
            state.milestone_board = self.milestone_board(state.pursuit.is_some());
            state.race = self.race_hud();
            state.road_count = self.road_count();
            state.trial = self.race.as_ref().and_then(|s| s.trial.as_ref()).map(|trial| trial.hud_target());
            state.pursuit_event = self.race.as_ref().is_some_and(|s| s.origin.race.params.pursuit_race);
            state.race_info = self.race_info();
            state.camera = self.hud_camera();
            state.route = self.nav_route();
            state.markers = self.nav_markers();
            state.world_marks = self.world_marks(state);
            state.map_roads = self.map_roads.clone();
            state.race_route = super::race::map_route_of(self.race.as_ref()).or_else(|| self.guide.course_map());
            state.events = self.hud_feed.events().to_vec();
            state.events_frame = self.hud_feed.frame();
            state.leaders = self.race_leaders();
            // The bust and the race's lines first (the original gives them the higher priority), then a cop car taken out.
            state.message = self
                .hud_feed
                .busted_message()
                .cloned()
                .or_else(|| self.race_message())
                .or_else(|| self.hud_feed.takedown_message().cloned())
                .or_else(|| self.lead_catch_up_line());
            state.context = self.hud_context();
            state.drag = self.race.as_ref().is_some_and(|r| r.kind == RaceType::Drag);
            state.map_source = self.race.as_ref().map(|r| r.map.clone()).unwrap_or_default();
            self.race_blips(&mut state.blips);
            self.race_start_blips(&mut state.blips);
            // A race shows its own route only: no garages, car lots, safe houses or free-roam speed traps.
            if self.race.is_none() && self.in_prologue() {
                // Until the first safe house is reached it is the only place on the map (`story-flow.md` section 2.5).
                state.blips.extend(self.first_safe_house_blip());
            } else if self.race.is_none() {
                self.speed_trap_blips(state);
                state.blips.extend_from_slice(&self.map_blips);
            }
            self.chase_map_icons(&mut state.blips);
            state.blips.extend_from_slice(&self.mod_blips);
            #[cfg(feature = "multiplayer")]
            self.apply_net_hud(state);
        }
        hud
    }

    /// The end-of-pursuit card, drawn over the frame while it is up. Not in the fly view.
    pub(super) fn show_pursuit_end(&self, ctx: &egui::Context) {
        let Some(card) = self.pursuit_end() else { return };
        crate::hud::show_pursuit_end(ctx, &card);
    }

    /// The end-of-pursuit card that is up, if one is; none in the fly view. [`Self::show_pursuit_end`] draws it and
    /// the scene's `wants_ui` asks for it. An escape in a career's free roam has none: the original's rewards screen and
    /// statistics page tell it (`docs/specs/pursuit-escape-results.md`).
    pub(super) fn pursuit_end(&self) -> Option<crate::hud::PursuitEndCard> {
        if self.view == View::Fly || self.race.as_ref().is_some_and(|s| !s.origin.race.params.pursuit_race) {
            return None;
        }
        let card = self.traffic.as_ref().and_then(|traffic| traffic.pursuit_end_card())?;
        let escape_screens = self.race.is_none() && self.career.handle.is_active();
        if card.reason == blackbox_pursuit::EndReason::Evaded && escape_screens {
            return None;
        }
        Some(card)
    }
}

/// The map blips of the interiors (auto shops, car lots, safe houses), in the minimap's render space. They do not
/// move, so they are made once, when the world opens.
pub(super) fn interior_blips(data: &GameplayData) -> Vec<MapBlip> {
    data.markers.iter().map(interior_blip).collect()
}

/// The race start icons indexed into the installed race table, made once when the world opens. Which of them show is
/// decided each frame (`WorldScene::race_start_blips`): none during a race, and in a career only the open ones.
pub(super) fn race_start_blips(data: &GameplayData) -> Vec<(usize, MapBlip)> {
    data.races.iter().enumerate().filter_map(|(index, race)| Some((index, race_blip(data, race)?))).collect()
}

/// The first safe house, the one zone the map shows before it is reached.
pub(super) const FIRST_SAFE_HOUSE: &str = "menu_gate_safehouse/zone_safehouse_1";

impl WorldScene {
    /// Whether the career being played is still in its prologue (stage 16): the first safe house has not been reached.
    pub(super) fn in_prologue(&self) -> bool {
        self.career.handle.with(|career| career.stage() == PROLOGUE_STAGE).unwrap_or(false)
    }

    /// The blip of the first safe house, the one place the map shows in the prologue.
    fn first_safe_house_blip(&self) -> Option<MapBlip> {
        let data = self.gameplay.as_ref()?;
        data.markers.iter().find(|marker| marker.name == FIRST_SAFE_HOUSE).map(interior_blip)
    }

    /// Appends the icons of the races that can be started now: none while a race runs, and in a career only the races the
    /// Blacklist has opened or does not list (`docs/specs/world-markers.md` section 2).
    pub(super) fn race_start_blips(&self, out: &mut Vec<MapBlip>) {
        if self.race.is_some() || self.in_prologue() {
            return;
        }
        self.refresh_race_locks();
        let Some(data) = self.gameplay.as_ref() else { return };
        let shown = self.race_starts.iter().filter_map(|&(index, blip)| {
            let race = data.races.get(index)?;
            let blip = match self.palmont_duel_at(race) {
                true => MapBlip { style: crate::hud::RACE_RIVAL, ..blip },
                false => blip,
            };
            (!self.career_race_locked(&race.name)).then_some(blip)
        });
        out.extend(shown);
    }
}

/// A rival has its own icon regardless of the race mode. The GPS target is the road trigger.
fn race_blip(data: &GameplayData, race: &Race) -> Option<MapBlip> {
    let (position, _) = super::entry_zones::race_entry_sphere(data, race)?;
    let style = match race.story.boss_race {
        true => crate::hud::RACE_RIVAL,
        false => race_style(race.race_type?)?,
    };
    Some(map_blip(style, position))
}

fn race_style(kind: RaceType) -> Option<&'static str> {
    match kind {
        RaceType::Sprint => Some(RACE_SPRINT),
        RaceType::Drag => Some(RACE_DRAG),
        RaceType::Circuit => Some(RACE_CIRCUIT),
        RaceType::Knockout => Some(RACE_KNOCKOUT),
        RaceType::Tollbooth => Some(RACE_TOLLBOOTH),
        RaceType::SpeedTrap => Some(RACE_SPEEDTRAP),
        _ => None,
    }
}

/// An auto shop, car lot or safe house: a fixed blip, so its icon turns with the player's arrow.
fn interior_blip(marker: &ActivityMarker) -> MapBlip {
    let style = match marker.kind {
        ActivityKind::AutoShop => AUTO_SHOP,
        ActivityKind::CarLot => CAR_LOT,
        ActivityKind::SafeHouse => SAFE_HOUSE,
    };
    map_blip(style, marker.position)
}

/// A stored position (physics space, see `gameplay`) as a map blip in render space.
fn map_blip(style: &'static str, position: Vec3) -> MapBlip {
    let at = space::to_render(position.to_array());
    MapBlip { style, position: [at.x, at.y], active: false, heading: None }
}

impl WorldScene {
    /// The interior icons the chase allows on the minimap, and the hiding spots while it cools down
    /// (`hud_map_icons.rs`). A race keeps its own icons.
    fn chase_map_icons(&self, blips: &mut Vec<crate::hud::MapBlip>) {
        use super::hud_map_icons::{Chase, hiding_blips, shown};
        let Some(traffic) = self.traffic.as_ref() else { return };
        let chase = match (traffic.is_pursuing(), traffic.cooldown_status()) {
            (false, _) => Chase::None,
            (true, blackbox_pursuit::CooldownStatus::CoolDown) => Chase::CoolDown,
            (true, _) => Chase::Active,
        };
        blips.retain(|blip| shown(blip.style, chase));
        if chase == Chase::CoolDown && self.race.is_none() {
            let player = self.players.lead().map_or(Vec3::ZERO, |drive| drive.position());
            hiding_blips(traffic.hiding_icon_positions(), player, blips);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use nfsmw_data::gameplay::{EngageMarker, Placement};

    fn race(race_type: Option<RaceType>, start: Option<Placement>) -> Race {
        Race {
            key: 1,
            name: "race".to_string(),
            event: None,
            event_icon: String::new(),
            race_type,
            region: None,
            laps: 0,
            start,
            finish: None,
            checkpoints: Vec::new(),
            barriers: Vec::new(),
            params: Default::default(),
            story: Default::default(),
        }
    }

    fn data(races: Vec<Race>, markers: Vec<ActivityMarker>) -> GameplayData {
        GameplayData { races, markers, ..Default::default() }
    }

    #[test]
    fn a_race_start_is_a_blip_of_its_race_type_in_render_space() {
        // Physics (-4404.865, 209.6, 1511.8) is render (1511.8, 4404.9, 209.6): the map's own coordinates.
        let start = Placement { position: Vec3::new(-4404.865, 209.6045, 1511.824), heading_deg: 0.0 };
        let blips = race_start_blips(&data(vec![race(Some(RaceType::Sprint), Some(start))], Vec::new()));
        assert_eq!(blips.len(), 1);
        assert_eq!(blips[0].0, 0);
        assert_eq!(blips[0].1.style, RACE_SPRINT);
        assert_eq!(blips[0].1.position, [1511.824, 4404.865]);
        assert!(!blips[0].1.active);
    }

    #[test]
    fn the_rival_blip_uses_the_road_trigger_and_excludes_chain_only_events() {
        let start = Placement { position: Vec3::ZERO, heading_deg: 0.0 };
        let mut boss = race(Some(RaceType::Sprint), Some(start));
        boss.story.boss_race = true;
        let mut next = boss.clone();
        next.key = 2;
        let mut game = data(vec![boss, next], vec![]);
        game.engages.push(EngageMarker { target: 1, position: Vec3::new(1.0, 2.0, 3.0), radius: 5.0 });
        let blips = race_start_blips(&game);
        assert_eq!(blips.len(), 1);
        assert_eq!(blips[0].1.style, crate::hud::RACE_RIVAL);
        assert_eq!(blips[0].1.position, [3.0, -1.0]);
    }

    #[test]
    fn a_race_without_a_known_type_or_a_start_has_no_blip() {
        let start = Placement { position: Vec3::ZERO, heading_deg: 0.0 };
        let no_type = race(None, Some(start));
        let no_start = race(Some(RaceType::Drag), None);
        let challenge = race(Some(RaceType::Challenge), Some(start));
        assert!(race_start_blips(&data(vec![no_type, no_start, challenge], Vec::new())).is_empty());
    }

    #[test]
    #[ignore = "needs the game (set NFSMW_GAME_DIR)"]
    fn the_install_has_race_and_interior_blips() {
        let root = std::env::var_os("NFSMW_GAME_DIR").expect("NFSMW_GAME_DIR");
        let dir = game_install::GameDir::open(std::path::PathBuf::from(root)).unwrap();
        let data = nfsmw_data::gameplay::load(&dir).unwrap();
        let blips = interior_blips(&data);
        let races = race_start_blips(&data).len();
        let shops = blips.iter().filter(|b| b.style == AUTO_SHOP).count();
        let houses = blips.iter().filter(|b| b.style == SAFE_HOUSE).count();
        eprintln!("blips: {races} races, {shops} auto shops, {houses} safe houses");
        for blip in blips.iter().filter(|b| b.style == AUTO_SHOP || b.style == SAFE_HOUSE) {
            eprintln!("{} at {:?}", blip.style, blip.position);
        }
        assert!(shops == 8 && houses == 4, "8 auto shops and 4 safe houses in the install");
    }

    #[test]
    fn the_interiors_are_blips_of_their_own_styles() {
        let marker = |kind| ActivityMarker {
            key: 2,
            name: "zone".to_string(),
            kind,
            position: Vec3::new(0.0, 0.0, 10.0),
            radius: 6.0,
            respawn: None,
            respawn_key: None,
            icon_index: None,
        };
        let blips =
            interior_blips(&data(Vec::new(), vec![marker(ActivityKind::AutoShop), marker(ActivityKind::SafeHouse)]));
        let styles: Vec<&str> = blips.iter().map(|b| b.style).collect();
        assert_eq!(styles, [AUTO_SHOP, SAFE_HOUSE]);
        // Physics (0, 0, 10) is render (10, 0, 0).
        assert_eq!(blips[0].position, [10.0, 0.0]);
    }
}
