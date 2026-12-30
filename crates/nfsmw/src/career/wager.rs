//! A live open-road wager belongs to the current career and car.
//! Nothing is debited or serialized at GO. A normal exit can forfeit
//! the wager, but a crash leaves no pending debt on disk.
use super::{CareerHandle, ProfileDir};
use anyhow::{Context, Result, ensure};

pub(super) struct Wager {
    profiles: ProfileDir,
    car: u32,
    prize: u32,
    stake: u32,
    heat: f32,
    live: f32,
}

impl CareerHandle {
    pub(crate) fn begin_wager(
        &self,
        profiles: &ProfileDir,
        prize: u32,
        stake: u32,
        heat: f32,
        live: f32,
    ) -> Result<()> {
        let mut p = self.lock();
        ensure!(p.playing && p.wager.is_none(), "no available career");
        let career = p.career.as_ref().context("missing profile")?;
        let car = career.settings.car_handle;
        ensure!(career.stable.career_index_for_handle(car).is_some(), "missing car");
        ensure!(stake > 0 && stake <= career.cash(), "insufficient funds");
        ensure!((0.0..=4.0).contains(&heat) && live.is_finite(), "invalid heat");
        p.wager = Some(Wager { profiles: profiles.clone(), car, prize, stake, heat, live });
        Ok(())
    }

    pub(crate) fn cancel_wager(&self) {
        self.lock().wager = None;
    }

    pub(crate) fn update_wager_heat(&self, live: f32) {
        if let Some(wager) = &mut self.lock().wager {
            wager.live = live;
        }
    }

    /// Take once, even on a failed write. A subsequent scene close must
    /// never retry a failed payment or turn a draw into a loss.
    pub(crate) fn settle_wager(&self, won: Option<bool>) -> Result<Option<f32>> {
        let mut p = self.lock();
        let Some(wager) = p.wager.take() else { return Ok(None) };
        let Some(win) = won else { return Ok(None) };
        let career = p.career.as_mut().context("missing profile")?;
        ensure!(career.settings.car_handle == wager.car, "different car");
        let heat = (wager.live + wager.heat).min(5.).max(wager.live);
        let (credit, debit) = match win {
            true => (wager.prize, 0),
            false => (0, wager.stake),
        };
        career.save_road_reward(&wager.profiles, credit, debit, heat.min(5.))?;
        Ok(Some(heat))
    }

    pub(crate) fn forfeit_wager(&self) -> Option<f32> {
        let outcome = {
            let profile = self.lock();
            let wager = profile.wager.as_ref()?;
            match crate::modding::road_feed::pending_finish() {
                Some(c) if c.cash == wager.prize && c.heat == wager.heat => Some(true),
                Some(c) if c.stake != wager.stake || c.heat != wager.heat => None,
                _ => Some(false),
            }
        };
        match self.settle_wager(outcome) {
            Ok(heat) => {
                if heat.is_some() {
                    log::warn!("open road: wager settled on exit, won={outcome:?}");
                }
                heat
            }
            Err(e) => {
                log::warn!("open road: could not save forfeit: {e:#}");
                None
            }
        }
    }
}
