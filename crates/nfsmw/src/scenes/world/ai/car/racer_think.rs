//! A racer car's think: the stuck test, the reverse manoeuvre it starts, and the race think (`ai/racer.rs`).
//! Spec: `docs/specs/ai-driver-control.md` section 7.1, `docs/specs/ai-racers-route.md` ("Getting unstuck").

use blackbox_driver::VehicleView;
use blackbox_roads::RandomSource;

use super::{AiCar, Ctx, RECOVERY_SECONDS, Role, shift};
use crate::scenes::world::ai::{racer, traffic};

impl AiCar {
    pub(super) fn think_racer<R: RandomSource>(
        &mut self,
        ctx: &mut Ctx<'_, R>,
        state: &traffic::CarState,
        view: &VehicleView,
    ) {
        let Role::Racer(racer) = &mut self.role else { return };
        let pressing = self.controls.gas >= 0.5;
        let reversing = self.driver.reverse_override_left() > 0.0;
        // A stand-in is not driven, so it cannot be stuck.
        let stuck = !racer.held
            && !self.stand_in.active
            && racer.stuck.update(
                self.think_delta,
                pressing,
                reversing,
                false,
                state.body.position,
                view.forward_speed,
            );
        if stuck {
            log::info!("race: {} is stuck, reversing", self.name);
            let gear = self.driver.start_reverse_override(RECOVERY_SECONDS, view.gear_is_reverse);
            racer.reset_cursor(ctx.net, ctx.index, &mut self.nav, state, true);
            racer.begin_unstuck();
            shift(&mut self.sim, Some(gear));
        }
        if racer.unstucking() {
            // While the car backs up the race think does not run: cursor, trail, speed governor and nitrous timer
            // stay frozen, and the driver asks for the recovery speed (`stepping.rs`).
            if self.driver.reverse_override_left() > 0.0 {
                return;
            }
            racer.begin_action(ctx.net, ctx.index, &mut self.nav, state);
        }
        let neighbours = traffic::neighbours(ctx.bodies, ctx.radii, ctx.me, ctx.player);
        let think = racer.think(
            ctx,
            &mut self.nav,
            state,
            neighbours,
            (self.steps + self.stagger).is_multiple_of(4),
            racer::TankView {
                slope_forward_y: if self.stand_in.active { 0.0 } else { view.forward.y },
                tank: self.sim.telemetry().nos,
                held: self.controls.nos,
            },
        );
        self.target = think.target;
        self.speed = think.speed;
    }
}
