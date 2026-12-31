//! A paid offer is armed at GO, never while a route is being prepared.
//! Settlement consumes its career ticket even if the save fails.
use super::*;

impl Run {
    pub(super) fn arm(&mut self, scene: &WorldScene, s: &RoadState) -> Option<()> {
        let c = self.start.as_ref()?;
        if c.stake == 0 || !self.roll.ready() {
            return Some(());
        }
        let career = &scene.career.handle;
        if !self.at_risk {
            let folder = scene.career.profiles.as_ref()?;
            career.begin_wager(folder, c.cash, c.stake, c.heat, s.heat).ok()?;
            self.at_risk = true;
        }
        career.update_wager_heat(s.heat);
        Some(())
    }

    pub(super) fn settle(&mut self, scene: &mut WorldScene, s: &mut RoadState, c: RoadOrder) -> Option<()> {
        if !self.roll.ready() {
            return None;
        }
        let start = self.start.as_ref()?;
        if start.stake != 0 {
            if !self.at_risk {
                return None;
            }
            let won = match (c.cash, c.stake) {
                (0, 0) if c.heat == 0. => None,
                (0, loss) if loss == start.stake && c.heat == start.heat => Some(false),
                (win, 0) if win == start.cash && c.heat == start.heat => Some(true),
                _ => return None,
            };
            self.at_risk = false;
            scene.career.handle.update_wager_heat(s.heat);
            match scene.career.handle.settle_wager(won) {
                Ok(Some(heat)) => {
                    s.heat = heat;
                    if c.heat > 0. {
                        scene.traffic.as_mut()?.set_live_heat(heat);
                    }
                }
                Ok(None) if won.is_none() => {}
                result => {
                    log::warn!("open road: wager not saved: {result:?}");
                    return None;
                }
            }
        } else if c.stake > 0 {
            return None;
        } else if s.career != 0 && (c.cash > 0 || c.heat > 0.) {
            let heat = (s.heat + c.heat).min(5.).max(s.heat);
            let profiles = scene.career.profiles.as_ref()?;
            let result =
                scene.career.handle.with(|career| career.save_road_reward(profiles, c.cash, 0, heat.min(5.)))?;
            if let Err(e) = result {
                log::warn!("open road: reward not saved: {e:#}");
                return None;
            }
            if c.heat > 0. {
                scene.traffic.as_mut()?.set_live_heat(heat);
            }
            s.heat = heat;
        }
        s.phase = phase::SAVED;
        Some(())
    }
}

impl WorldScene {
    pub(super) fn pay_forfeit(&mut self) {
        if let Some(heat) = self.career.handle.forfeit_wager()
            && let Some(t) = self.traffic.as_mut()
        {
            t.set_live_heat(heat);
        }
    }

    /// Called only on a deliberate exit or bust. A lost vehicle, a failed
    /// scene step, and an unavailable route release without a debit.
    pub(in crate::scenes::world) fn forfeit_road(&mut self) -> bool {
        let Some(run) = self.race_mods.run.as_ref().filter(|r| r.leg.is_some()) else { return false };
        if run.at_risk {
            self.pay_forfeit();
        }
        self.clear_road_driver();
        true
    }
}
