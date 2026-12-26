//! Starting a race: choosing the stored race, planning the grid and the opponents, and asking for the player's car
//! to stand on the grid. The rest of the start happens in `load.rs` once the world and the models are ready.

use blackbox_race::{Course, RaceConfig};
use nfsmw_data::gameplay::{GameplayData, Race, RaceStory, RaceType};

use super::grid;
use super::heat::{self, HeatChase, Police};
use super::setup::{self, RaceOptions};
use super::startable;
use super::wrong_way;
use super::{Banner, Origin, RaceSession, RacerPlan, Stage};
use crate::scenes::world::road::Spawn;
use crate::scenes::world::{View, WorldScene, space};

/// What the run needs once the grid is ready.
pub(in crate::scenes::world) struct Prepared {
    pub course: Course,
    pub config: RaceConfig,
    /// A rolling start: no hold and no countdown; the cars begin moving.
    pub rolling: bool,
    /// The start speed of a rolling start, m/s.
    pub initial_speed: f32,
    pub catch_up: bool,
}

/// The race a query names: the exact collection name, then a unique name ending in `/query`, then a unique career event
/// id (`1.5.2`), then a unique name containing the query.
pub(super) fn resolve<'a>(data: &'a GameplayData, query: &str) -> Result<&'a Race, String> {
    let query = query.trim();
    if let Some(race) = data.race_named(query) {
        return Ok(race);
    }
    let lower = query.to_ascii_lowercase();
    let matches = |test: &dyn Fn(&str) -> bool| -> Vec<&Race> {
        data.races.iter().filter(|r| test(&r.name.to_ascii_lowercase())).collect()
    };
    let by_leaf = matches(&|name| name.rsplit('/').next() == Some(lower.as_str()));
    let by_event = data.races.iter().filter(|r| crate::career::race_event_id(r) == query).collect::<Vec<_>>();
    let by_part = matches(&|name| name.contains(&lower));
    for found in [by_leaf, by_event, by_part] {
        match found.as_slice() {
            [] => continue,
            [only] => return Ok(only),
            many => {
                let names: Vec<&str> = many.iter().take(6).map(|r| r.name.as_str()).collect();
                return Err(format!("{query:?} matches {} races, for example {}", many.len(), names.join(", ")));
            }
        }
    }
    Err(format!("no race matches {query:?} (race list shows them)"))
}

impl WorldScene {
    /// Asks for a race to start as soon as the player's car exists: the front end uses it for a quick race, which opens
    /// the world and the race in one go.
    pub fn queue_race(&mut self, query: String, options: RaceOptions) {
        self.queued_race = Some((query, options));
        self.queued_again = None;
    }

    /// Asks for a split-screen race: as [`queue_race`](Self::queue_race), with two players on the grid.
    pub fn queue_split_race(&mut self, query: String, options: RaceOptions, setup: super::SplitSetup) {
        self.queued_race = Some((query, options));
        self.queued_again = None;
        self.queued_split = Some(setup);
    }

    /// Starts the race `query` names. The player's car is put on the grid and the opponents are loaded; the countdown
    /// starts when everything stands. Quick race and the console use this; the career's race entry too.
    pub(in crate::scenes::world) fn start_race(&mut self, query: &str, options: RaceOptions) -> Result<String, String> {
        let data = self.gameplay.clone().ok_or("the race data could not be read from the install")?;
        let race = resolve(&data, query)?.clone();
        self.begin_race(race, options, None)
    }

    /// Starts `race`, on `course` when one is given (a race a mod registered), else on the course its data makes.
    pub(in crate::scenes::world) fn begin_race(
        &mut self,
        race: Race,
        options: RaceOptions,
        course: Option<Course>,
    ) -> Result<String, String> {
        // A new race takes the screen from the fade of the scene before it.
        self.screen_fade.clear();
        if self.race.is_some() {
            return Err("a race is already running (race stop ends it)".into());
        }
        let data = self.gameplay.clone().ok_or("the race data could not be read from the install")?;
        if !startable::can_start(&race) {
            return Err(format!("{} is a {:?} race, which this version does not run", race.name, race.race_type));
        }
        if self.players.is_empty() {
            return Err("not driving (use the drive command first)".into());
        }
        if race.race_type == Some(RaceType::Challenge) {
            return self.start_challenge(&race, options);
        }
        let given_course = course.clone();
        let course = match course {
            Some(course) => course,
            None => {
                let mut course = setup::course_of(&data, &race, &options)?;
                wrong_way::add_zones(&mut course, &data, &race.name);
                course
            }
        };
        let start = race.start.ok_or("the race has no start")?;
        let tables = nfsmw_data::car::CarTables::load(&self.dir).ok();
        let resolve_preset = |name: &str| {
            let tables = tables.as_ref()?;
            let ride = tables.preset(name)?;
            let vehicle = nfsmw_data::car::physics::performance::preset::vehicle_name(&tables.attributes, ride);
            Some(format!("{vehicle}:{}", ride.preset_name))
        };
        // A co-op race seats player 2 as a split-screen race does, among the race's own opponents (`players/race.rs`).
        // The network's seats race as people beside the lead; a co-op guest on this machine takes the split-screen seat.
        let people = self.net_race_people(&race);
        let coop = match people.is_empty() {
            true => self.coop_race_setup(&race),
            false => None,
        };
        let queued = self.queued_split.take();
        let split = coop.clone().or(queued);
        let race_opponents = match (&split, coop.is_some()) {
            (Some(setup), true) => {
                let mut opponents = vec![setup.second_player()];
                opponents.extend(setup::opponents_of(&data, &race, &options, &resolve_preset));
                opponents
            }
            (Some(setup), false) => vec![setup.second_player()],
            (None, _) => setup::opponents_of(&data, &race, &options, &resolve_preset),
        };
        let mut opponents: Vec<_> = people.iter().map(|seat| seat.opponent()).chain(race_opponents).collect();
        let pool = stock_pool(&self.dir);
        self.assign_opponent_cars(&mut opponents);
        let has_road = self.traffic.is_some();
        let mut plan = plan_racers(&race, &start, &opponents, &pool, has_road);
        if split.is_none() && people.is_empty() && !race.params.rolling_start {
            grid::road_slots(self.traffic.as_ref(), &start, &opponents, &mut plan);
        }
        if !options.career
            && split.is_none()
            && people.is_empty()
            && !race.params.rolling_start
            && opponents.iter().all(|opponent| opponent.start.is_none())
            && let Some(traffic) = self.traffic.as_mut()
        {
            let seed = self.rules.seed.is_none().then(|| self.rules.name_seed());
            let slot = traffic.race_grid_slot(plan.len(), seed);
            grid::move_player(&mut plan, slot);
        }
        let seed = race.key ^ self.rules.name_seed();
        super::names::name_opponents(&mut plan, &self.dir, seed);
        if let (Some((_, duel)), Some(rival)) = (options.duel, plan.get_mut(1)) {
            rival.name.clone_from(&duel.name);
        }
        if let Some(setup) = &split {
            if plan.len() < 2 {
                return Err("a split-screen race needs the road network of the track".into());
            }
            setup.name_players(&mut plan);
            self.name_coop_racers(&mut plan);
        }
        if !people.is_empty() {
            self.seat_race_people(&mut plan, &people)?;
        }
        let mut looks = blackbox_roads::SplitMix(u64::from(seed));
        for racer in plan.iter_mut().skip(1) {
            racer.appearance = racer
                .model
                .as_deref()
                .and_then(|model| super::super::racer_appearance::key(model, racer.person.is_some(), &mut looks));
        }
        self.stand_on_intro_grid(&race, &start, options.career, &mut plan);
        for racer in &mut plan {
            racer.spawn = grid::at_road_height(self.traffic.as_ref(), racer.spawn);
        }
        let p = &race.params;
        let prepared = Prepared {
            course,
            config: if people.is_empty() { setup::config_of(&race) } else { setup::net_config_of(&race) },
            rolling: p.rolling_start,
            initial_speed: p.initial_speed.max(0.0),
            // Nothing slows the leader between two people.
            catch_up: (options.career || options.catch_up.unwrap_or(p.catch_up)) && split.is_none(),
        };
        let prepared_catch_up = prepared.catch_up;
        let held = !prepared.rolling || plan[0].rolling_speed.is_some();
        let speed = if held { 0.0 } else { prepared.initial_speed };
        let player_spawn = plan[0].spawn;
        self.ready_race_start(player_spawn, speed, held, race.race_type == Some(RaceType::Drag));
        self.view = View::Chase;
        let previous_traffic = self.traffic_manual;
        let drag = race.race_type == Some(RaceType::Drag);
        let cars = match drag {
            true => 0,
            // Event percentages scale the manager's density, not its actor cap.
            false => previous_traffic.unwrap_or(self.traffic_setting.cars as usize),
        };
        self.traffic_manual = Some(cars);
        // A Heat Level above None starts a chase at the green light (`heat.rs`) and the car carries its heat into any later
        // chase; None calls off a chase unless the race is a pursuit race (`docs/specs/custom-race.md` section 4). A split-screen
        // race has no police (`docs/specs/split-screen.md`).
        let police = match split.is_some() && coop.is_none() {
            true => Police::CallOff,
            false => heat::police_of(options.heat, p.pursuit_race, p.cops_in_race),
        };
        if let Some(traffic) = self.traffic.as_mut() {
            police.ready(traffic, p, options.from_menu);
        }
        let heat_chase = police.chase().map(HeatChase::Waiting);
        log::info!(
            "race: {} ({:?}), {} lap(s), {} opponent(s), traffic {} car(s)",
            race.name,
            race.race_type,
            prepared.course.laps,
            plan.len() - 1,
            cars
        );
        let racers = plan.len();
        self.split = split.map(crate::scenes::world::split::SplitState::new);
        self.park_guest_for_race();
        self.second_view = crate::scenes::world::split::SecondView::new();
        // Only the race's own walls stand during the run: the stage's region gates are lifted first and come back with
        // the race's end (`docs/specs/career-regions.md` section 3.5).
        self.lift_region_gates();
        let walls = self.raise_race_walls(&race.barriers);
        // The route and its shortcuts are searched with the walls up (they read them); an intro scene plays with them down.
        let mut route = self.build_race_route(&prepared.course, player_spawn);
        let shortcuts = self.race_shortcuts(&race, &mut route);
        self.start_race_traffic(&prepared.course, route.as_deref(), &shortcuts, p);
        let intro_nis = super::intro::has_intro_nis(&race.story, options.career);
        let deferred_walls = if intro_nis { race.barriers.clone() } else { Vec::new() };
        let walls = if intro_nis { self.lower_race_walls(walls) } else { walls };
        let kind = race.race_type.unwrap_or(RaceType::Sprint);
        let map_route = route.as_deref().and_then(|route| self.map_race_route(route, &prepared.course, kind));
        // A race a mod registered has no finish trigger in the install's data, so no flares.
        match given_course {
            Some(_) => self.finish_flares.clear(),
            None => self.show_finish_flares(&data, &race),
        }
        crate::scenes::world::ai::configure_pursuit_context(self, super::police_context::context_of(&race, &options))?;
        if options.career {
            self.apply_career_environment(&race.story);
        }
        self.race = Some(RaceSession {
            event: crate::career::race_event_id(&race),
            map: crate::hud::MapSource::of_race(
                &crate::career::race_event_id(&race),
                p.pursuit_race,
                race.region.as_deref(),
            ),
            name: race.name.clone(),
            kind,
            options,
            stage: Stage::Loading { waited: 0.0 },
            engine: None,
            plan,
            setup: Some(prepared),
            previous_traffic,
            glue: Vec::new(),
            adaptive_decided: false,
            catch_up: prepared_catch_up,
            player_top_speed_rating: 1.0,
            demo_clock: 0.0,
            lane: Default::default(),
            log_clock: 0.0,
            banner: Banner::default(),
            launch_banner: Banner::default(),
            next_toll: Default::default(),
            lap_mark: 0.0,
            result: None,
            report: None,
            chain: p
                .post_race_activity
                .and_then(|key| data.races.iter().find(|r| r.key == key))
                .map(|r| r.name.clone()),
            cash_value: options.cash.unwrap_or_else(|| race.win_cash_value()),
            pool,
            challenge: None,
            heat_chase,
            walls,
            deferred_walls,
            collisions: 0,
            origin: Origin { race: race.clone(), course: given_course },
            route,
            map_route,
            shortcuts,
            shortcut_seed: 0,
            restarted: false,
        });
        Ok(format!("{}: {} racer(s), getting to the grid", race.name, racers))
    }

    pub(super) fn apply_career_environment(&mut self, story: &RaceStory) {
        if let Some(phase) = story.sun_phase {
            self.set_story_phase(phase);
        }
        let dry = story.chance_of_rain.is_some_and(crate::weather::forces_dry);
        self.rain.set_story_override(if dry { -1.0 } else { 0.0 });
    }
}

/// The race start as a spawn: the `racestart` marker in render space, facing its heading.
pub(super) fn start_spawn(start: &nfsmw_data::gameplay::Placement) -> Spawn {
    Spawn { position: space::to_render(start.position.to_array()), heading: grid::spawn_heading(start.heading_deg) }
}

/// The stock cars an opponent may drive when its character names none: the cars of the car lot.
pub(super) fn stock_pool(dir: &game_install::GameDir) -> Vec<String> {
    let folders = nfsmw_data::car::list(dir);
    let on_disk = |name: &String| folders.iter().any(|f| f.eq_ignore_ascii_case(name));
    nfsmw_data::career_cars::load(dir)
        .map(|cars| cars.into_iter().filter(|c| c.for_sale).filter_map(|c| c.name).filter(on_disk).collect())
        .unwrap_or_default()
}

/// The racers' plans: the player first, then the opponents on the grid. Without a road network there are no opponents.
/// What the player is called in the race's results: the loaded profile's alias (a Quick Race runs with a profile that is
/// loaded but not played, so `with_loaded`), else `player`.
fn player_name() -> String {
    let alias = crate::career::CareerHandle::shared().with_loaded(|career| career.alias.clone());
    alias.unwrap_or_else(|| crate::i18n::t!("race-player-fallback"))
}

pub(super) fn plan_racers(
    race: &Race,
    start: &nfsmw_data::gameplay::Placement,
    opponents: &[setup::Opponent],
    pool: &[String],
    has_road: bool,
) -> Vec<RacerPlan> {
    let slot = start_spawn;
    let mut plan = vec![RacerPlan {
        name: player_name(),
        name_label: None,
        model: None,
        spawn: slot(start),
        road_alternate: None,
        rolling_speed: None,
        grid_slot: 0,
        skill: 1.0,
        bias: 1.0,
        tried: Vec::new(),
        person: None,
        appearance: None,
    }];
    if !has_road {
        return plan;
    }
    for (i, opponent) in opponents.iter().enumerate() {
        let placement = opponent.start.unwrap_or_else(|| grid::grid_slot(start, i + 1));
        let model = opponent.car.clone().or_else(|| setup::stock_car(pool, race.key, i).cloned());
        let Some(model) = model else { continue };
        plan.push(RacerPlan {
            name: opponent.name.clone(),
            name_label: opponent.name_label.clone(),
            model: Some(model),
            spawn: slot(&placement),
            road_alternate: None,
            rolling_speed: None,
            grid_slot: i + 1,
            skill: opponent.skill,
            bias: opponent.bias,
            tried: Vec::new(),
            person: None,
            appearance: None,
        });
    }
    plan
}

#[cfg(test)]
mod tests {
    use super::*;
    use nfsmw_data::gameplay::RaceParams;

    fn race(name: &str) -> Race {
        Race {
            key: name.len() as u32,
            name: name.to_owned(),
            event: None,
            event_icon: "p2p".into(),
            race_type: Some(RaceType::Sprint),
            region: None,
            laps: 1,
            start: None,
            finish: None,
            checkpoints: Vec::new(),
            barriers: Vec::new(),
            params: RaceParams::default(),
            story: Default::default(),
        }
    }

    fn data() -> GameplayData {
        GameplayData {
            races: vec![
                race("race_bin_10/10_2_1_sprint"),
                race("race_bin_10/10_2_2_sprint"),
                race("race_bin_09/9_1_1_circuit"),
                race("race_bin_09/9_1_1_circuit_r"),
            ],
            ..Default::default()
        }
    }

    #[test]
    fn the_exact_name_picks_a_race() {
        let d = data();
        assert_eq!(resolve(&d, "race_bin_10/10_2_2_sprint").unwrap().name, "race_bin_10/10_2_2_sprint");
    }

    #[test]
    fn a_leaf_name_or_an_event_id_picks_a_race() {
        let d = data();
        assert_eq!(resolve(&d, "10_2_1_sprint").unwrap().name, "race_bin_10/10_2_1_sprint");
        assert_eq!(resolve(&d, "10.2.2").unwrap().name, "race_bin_10/10_2_2_sprint");
    }

    #[test]
    fn a_query_that_matches_many_names_some() {
        let err = resolve(&data(), "sprint").unwrap_err();
        assert!(err.contains("matches 2 races"), "{err}");
    }

    #[test]
    fn an_unknown_query_is_an_error() {
        assert!(resolve(&data(), "nothing").is_err());
    }

    #[test]
    fn a_unique_part_of_a_name_picks_a_race() {
        assert_eq!(resolve(&data(), "9_1_1_circuit_r").unwrap().name, "race_bin_09/9_1_1_circuit_r");
    }

    fn opponent(name: &str, car: Option<&str>) -> setup::Opponent {
        setup::Opponent {
            name: name.into(),
            name_label: None,
            skill: 0.5,
            bias: 0.5,
            car: car.map(str::to_owned),
            start: None,
        }
    }

    #[test]
    fn the_plan_puts_the_player_first_and_skips_cars_that_cannot_be_named() {
        let start = nfsmw_data::gameplay::Placement { position: glam::Vec3::ZERO, heading_deg: 0.0 };
        let named = opponent("a", Some("c1"));
        let nameless = opponent("b", None);
        let plan = plan_racers(&race("r"), &start, &[named.clone(), nameless.clone()], &[], true);
        assert_eq!(plan.len(), 2, "the car-less opponent has no pool to draw from");
        assert!(plan[0].model.is_none());
        assert_eq!(plan[1].model.as_deref(), Some("c1"));
        let pool = vec!["x".to_owned()];
        let plan = plan_racers(&race("r"), &start, &[named, nameless], &pool, true);
        assert_eq!(plan.len(), 3);
        assert_eq!(plan[2].model.as_deref(), Some("x"));
    }

    #[test]
    fn without_a_road_network_nobody_else_races() {
        let start = nfsmw_data::gameplay::Placement { position: glam::Vec3::ZERO, heading_deg: 0.0 };
        let named = opponent("a", Some("c1"));
        assert_eq!(plan_racers(&race("r"), &start, &[named], &[], false).len(), 1);
    }

    #[test]
    fn a_different_starting_slot_preserves_player_and_opponent_identity() {
        let start = nfsmw_data::gameplay::Placement { position: glam::Vec3::ZERO, heading_deg: 0.0 };
        let mut plan =
            plan_racers(&race("r"), &start, &[opponent("a", Some("c1")), opponent("b", Some("c2"))], &[], true);
        let original: Vec<_> = plan.iter().map(|racer| racer.spawn).collect();
        grid::move_player(&mut plan, 2);
        assert_eq!(plan[0].model, None);
        assert_eq!(plan[1].model.as_deref(), Some("c1"));
        assert_eq!(plan[2].model.as_deref(), Some("c2"));
        assert_eq!(plan[0].spawn.position, original[2].position);
        assert_eq!(plan[2].spawn.position, original[0].position);
        assert_eq!(plan.iter().map(|racer| racer.grid_slot).collect::<Vec<_>>(), [2, 1, 0]);
    }

    #[test]
    fn an_opponent_hands_its_fixed_name_label_to_the_plan() {
        let start = nfsmw_data::gameplay::Placement { position: glam::Vec3::ZERO, heading_deg: 0.0 };
        let rival = setup::Opponent {
            name_label: Some("BLACKLIST_RIVAL_10_LEADERBOARD".into()),
            ..opponent("race_bin_10/karl_smit", Some("CAYMANS"))
        };
        let plan = plan_racers(&race("r"), &start, &[rival, opponent("b", Some("c1"))], &[], true);
        assert_eq!(plan[1].name_label.as_deref(), Some("BLACKLIST_RIVAL_10_LEADERBOARD"));
        assert_eq!(plan[1].model.as_deref(), Some("CAYMANS"), "the rival keeps its own car");
        assert_eq!(plan[2].name_label, None);
        assert_eq!(plan[0].name_label, None, "the player is named by the profile");
    }
}
