//! The cop manager's roadblock work, once a frame (`UpdatePursuits` and `UpdateRoadBlocks`, spec sections 1 and 5): the
//! lottery that asks for a roadblock and the latch that builds it, the heavy support request, and for each standing
//! roadblock the dodge, the "roadblock sees you" rule, the cheat rule that recruits a car, and the release when no car
//! is left. Repeated roadblocks follow from the release: the pursuit asks again once its roadblock is gone.

use blackbox_collision::CollisionWorld;
use blackbox_pursuit::roadblock::request::Ask;
use blackbox_pursuit::roadblock::standing::{self, Car};
use blackbox_pursuit::support::Strategy;
use blackbox_roads::RandomSource;
use glam::Vec3;
use nfsmw_data::car::physics::SurfaceTable;

use super::build::Cause;
use super::state::HeavyRequest;
use crate::scenes::world::ai::{PlayerView, TrafficWorld};
use crate::scenes::world::props::PropWorld;
use crate::scenes::world::space;

impl TrafficWorld {
    /// Advances the roadblocks by `dt` seconds of simulated time. `props` is the prop world (the sawhorses live there).
    pub(in crate::scenes::world) fn update_roadblocks(
        &mut self,
        dt: f32,
        view: PlayerView,
        collision: &CollisionWorld,
        props: Option<&mut PropWorld>,
        surfaces: &SurfaceTable,
    ) {
        let target = Vec3::from_array(space::to_physics(view.position));
        let pursuing = self.is_pursuing();
        if self.police.take_roadblock_request() {
            let level = self.police.level().unwrap_or(1);
            let big_suv = self.police.big_suv_chance(level, Strategy::HeavyRoadblock);
            self.roadblocks.heavy = Some(HeavyRequest { big_suv, remaining: self.police.roadblock_request_duration() });
            self.roadblocks.dispatcher.heavy_chosen();
        }
        self.roadblocks.age_heavy(dt);
        self.roadblocks_watch(target, pursuing);
        if self.cops.dispatch_due() {
            self.roadblocks_release();
            if pursuing && !self.cops.new_pursuits_suppressed() {
                self.roadblocks_request(view, collision, props, surfaces);
            }
        }
        self.police.set_roadblock_standing(self.roadblocks.any());
        self.police.set_roadblock_follow(self.roadblocks.forces_follow());
    }

    /// The live cars of roadblock `id` as the distance rules see them.
    fn roadblock_cars(&self, id: u32) -> Vec<Car> {
        self.cars
            .iter()
            .filter(|car| car.roadblock_group() == Some(id) && !car.is_wrecked() && car.sight_active())
            .map(|car| Car { id: car.key() as usize, position: car.physics_position() })
            .collect()
    }

    /// Damage and passing a block are independent of whether the target is hidden.
    fn roadblocks_watch(&mut self, target: Vec3, pursuing: bool) {
        for index in 0..self.roadblocks.list.len() {
            let id = self.roadblocks.list[index].id;
            let wrecked =
                self.cars.iter().filter(|car| car.roadblock_group() == Some(id) && car.is_wrecked()).count() as u32;
            let block = &mut self.roadblocks.list[index];
            block.standing.destroyed = block.standing.destroyed.max(wrecked);
            if !pursuing {
                continue;
            }
            if let Some(dodged) = block.standing.dodge(target) {
                self.roadblocks.stats.dodged += 1;
                self.note_speech(crate::audio::WorldEvent::RoadblockDodged);
                self.roadblocks.stats.spike_strips_dodged += dodged.spike_strips;
                log::info!("roadblock {id}: dodged ({} spike strips)", dodged.spike_strips);
            }
        }
    }

    /// Sample on the pursuit task, before the world aggregates sightings.
    pub(in crate::scenes::world::ai) fn sample_roadblocks(&mut self, dt: f32, target: Vec3) {
        self.roadblocks.sees_player = false;
        if self.roadblocks.list.is_empty() || self.hidden_from_cars() {
            return;
        }
        let cooling = self.police.cooldown_status() == blackbox_pursuit::CooldownStatus::CoolDown;
        let chase_min = self
            .cars
            .iter()
            .filter(|car| car.is_cop() && !car.is_roadblock() && car.sight_active())
            .map(|car| car.physics_position().distance(target))
            .chain(self.police.helicopter_motion().map(|(pos, _, _)| pos.distance(target)))
            .fold(f32::MAX, f32::min);
        let mut sees = false;
        let mut recruit = Vec::new();
        for index in 0..self.roadblocks.list.len() {
            let id = self.roadblocks.list[index].id;
            let reach = standing::reach(self.roadblock_cars(id), target);
            sees |= standing::sees_target(reach.min, chase_min);
            let block = &mut self.roadblocks.list[index];
            block.standing.watch(dt, reach.min_xz, target, cooling);
            if block.standing.is_cheating() && block.recruited == 0 {
                recruit.extend(reach.nearest.map(|key| (id, key as u32)));
            }
        }
        self.roadblocks.sees_player = sees;
        for (id, key) in recruit {
            self.recruit_from_roadblock(id, key);
        }
    }

    /// The pursuit takes one car of the roadblock into its own list (`AIPursuit` when the roadblock reports the perp
    /// cheating): the nearest one, once. It becomes an ordinary pursuit cop and one more cop to evade.
    fn recruit_from_roadblock(&mut self, id: u32, key: u32) {
        let Some(pursuit) = self.pursuit.as_ref() else { return };
        let performance = pursuit.performance();
        let Some(index) = self.cars.iter().position(|car| car.key() == key && car.roadblock_group() == Some(id)) else {
            return;
        };
        let Some(model) = self.cop_models.iter().find(|m| m.model.name.eq_ignore_ascii_case(&self.cars[index].name))
        else {
            return;
        };
        let cop = model.car;
        if !self.cars[index].recruit_to_pursuit(cop, performance, &self.network, &self.index) {
            return;
        }
        // A recruited roadblock car joins the chase like any other unit and restarts the reinforcement timer.
        let cooldown = self.police.cooldown_status() == blackbox_pursuit::CooldownStatus::CoolDown;
        if let Some(pursuit) = self.pursuit.as_mut() {
            pursuit.joined(cooldown);
            pursuit.budget.add_required();
        }
        if let Some(block) = self.roadblocks.list.iter_mut().find(|block| block.id == id) {
            block.recruited += 1;
        }
        self.roadblocks.stats.recruited += 1;
        self.police.ground_deployed(&self.cars[index].name);
        log::info!("roadblock {id}: a car joins the chase (the perp was cheating)");
    }

    /// A roadblock with no live car left is released: its props go with it (`UpdateRoadBlocks`).
    fn roadblocks_release(&mut self) {
        let cars = &self.cars;
        self.roadblocks.list.retain(|block| {
            let alive = cars.iter().any(|car| car.roadblock_group() == Some(block.id) && !car.is_wrecked());
            if !alive {
                log::info!("roadblock {}: released", block.id);
            }
            alive
        });
    }

    /// The manager's run: the heavy support request first, then the lottery (`UpdateSupportCops`, `UpdatePursuits`).
    fn roadblocks_request(
        &mut self,
        view: PlayerView,
        collision: &CollisionWorld,
        mut props: Option<&mut PropWorld>,
        surfaces: &SurfaceTable,
    ) {
        if self.world_moment {
            return;
        }
        if self.police.is_perp_in_sight()
            && let Some(heavy) = self.roadblocks.heavy.take()
        {
            let built = match self.roadblocks.any() {
                true => None,
                false => Some(self.build_roadblock(
                    Cause::Heavy { big_suv: heavy.big_suv },
                    view,
                    collision,
                    props.as_deref_mut(),
                    surfaces,
                )),
            };
            match built {
                Some(Ok(cars)) => {
                    log::info!("support: a heavy roadblock of {cars} cop cars");
                    self.police.heavy_roadblock_built();
                }
                Some(Err(e)) => {
                    log::debug!("support: no heavy roadblock yet: {e}");
                    self.roadblocks.heavy = Some(heavy);
                }
                None => {}
            }
        }
        let level = self.police.level().unwrap_or(1);
        let last_known = self
            .pursuit
            .as_ref()
            .and_then(|pursuit| pursuit.last_seen)
            .map_or(0.0, |seen| seen.position.distance(Vec3::from_array(space::to_physics(view.position))));
        let ask = Ask {
            busted: self.police.is_busted(),
            bailed: false,
            roadblock_exists: self.roadblocks.any(),
            pursuit_time: self.police.pursuit_secs(),
            min_delay: self.police.support_minimum_delay(level),
            in_sight: self.police.is_perp_in_sight(),
            last_known_distance: last_known,
        };
        let odds = self.police.roadblock_odds(level);
        let rng = &mut self.rng.roadblock;
        if !self.roadblocks.dispatcher.poll_with(&ask, &odds, || [rng.next_f32(), rng.next_f32()]) {
            return;
        }
        match self.build_roadblock(Cause::Lottery, view, collision, props, surfaces) {
            Ok(cars) => {
                log::info!("roadblock request met: {cars} cop cars");
                self.roadblocks.dispatcher.built();
            }
            Err(e) => log::debug!("roadblock request waits: {e}"),
        }
    }
}
