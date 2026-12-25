//! The traffic think, and the junction manners beside it (`ai/manners`).

use blackbox_roads::{RandomSource, TurnSide};

use super::super::manners::Scene;
use super::super::traffic::{self, CarState};
use super::accident::Accident;
use super::{AiCar, Ctx, Role};

impl AiCar {
    pub(super) fn think_traffic<R: RandomSource>(&mut self, ctx: &mut Ctx<'_, R>, state: &CarState) {
        self.accident.think();
        let mannered = self.accident == Accident::None && self.cruise.scripted_target.is_none();
        if let Some(lights) = ctx.lights.filter(|_| mannered) {
            self.manners.look(&lights, ctx.net, &mut self.nav, &state.body);
        }
        let think = traffic::think_with_delta(
            self.think_delta,
            ctx.net,
            &mut self.nav,
            state,
            traffic::neighbours(ctx.bodies, ctx.radii, ctx.me, ctx.player),
            self.blocked,
            ctx.rng,
            &self.cruise,
        );
        self.target = think.target;
        self.speed = think.speed;
        self.blocked = think.blocked;
        self.avoidable_radius = think.avoidable_radius;
        if !mannered {
            self.manners.let_go();
        } else if ctx.lights.is_some() || self.manners.governs() {
            let scene = Scene {
                lights: ctx.lights,
                body: state.body,
                bodies: ctx.bodies,
                me: ctx.me,
                player: ctx.player,
                free: think.free,
                dt: self.think_delta,
            };
            self.speed = self.manners.drive(&scene, &self.nav).unwrap_or(think.speed);
        }
        if ctx.lights.is_some() {
            self.manners.signal(&state.body, &self.nav, self.accident != Accident::None);
        }
    }

    /// The junction's pedals in place of the driver's.
    pub(super) fn mind_junction(&mut self) {
        if !matches!(self.role, Role::Traffic) || self.searching {
            return;
        }
        self.manners.step_indicator(self.step_delta);
        let speed = self.sim.driver_view().forward_speed;
        if let Some((gas, brake)) = self.manners.pedals(speed, self.step_delta) {
            self.controls.gas = gas;
            self.controls.brake = brake;
            self.controls.handbrake = 0.0;
        }
    }

    /// A light keeps the car at its line.
    pub(in crate::scenes::world::ai) fn is_held(&self) -> bool {
        self.manners.is_waiting()
    }

    /// The side the car signals, as the other drivers see it.
    pub(in crate::scenes::world::ai) fn signalled_side(&self) -> Option<TurnSide> {
        self.manners.side()
    }
}
