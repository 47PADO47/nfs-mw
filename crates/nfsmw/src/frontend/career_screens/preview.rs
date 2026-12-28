//! The career that `view-screen --safehouse` shows a screen with. A new career is still in the prologue, where the career
//! screens have no rival to show, so it is moved to where the screen opens in the game.

use nfsmw_career::blacklist::{KIND_CASH_BONUS, KIND_PINK_SLIP, Reward};
use nfsmw_career::settings::FIRST_RIVAL_STAGE;

use super::markers::KIND_JAIL_FREE;
use crate::career::Career;
use crate::frontend::ids::screen;

/// The first stage with a region text (`docs/specs/career-regions.md` section 7).
const REGION_STAGE: u8 = 12;
/// The stage with the markers of the first beaten rival.
const MARKER_STAGE: u8 = FIRST_RIVAL_STAGE - 1;

/// Makes `career`, a new one, ready to show the screen `name`.
pub fn prepare(name: &str, career: &mut Career) {
    let is = |screen: &str| name.eq_ignore_ascii_case(screen);
    let markers_shown = is(screen::SAFEHOUSE_MARKERS);
    let stage = match (is(screen::SAFEHOUSE_REGION_UNLOCK), markers_shown) {
        (true, _) => REGION_STAGE,
        (_, true) => MARKER_STAGE,
        (..) => FIRST_RIVAL_STAGE,
    };
    let entered = career.blacklist.enter_bin(stage);
    career.award_bins(&entered);
    career.blacklist.apply_to_settings(&mut career.settings);
    if !markers_shown {
        return;
    }
    for reward in markers() {
        if let Err(left) = career.popups.push(reward) {
            log::warn!("the preview's marker {left:?} has no place in the queue");
        }
    }
}

/// One marker of each group: a car, cash, a way out of a bust, and three groups of parts.
fn markers() -> [Reward; 6] {
    let part = |number| Reward { part: Some(number), ..Reward::default() };
    let kind = |kind| Reward { kind: Some(kind), ..Reward::default() };
    [
        Reward { preset: Some("BL15".into()), ..kind(KIND_PINK_SLIP) },
        Reward { value: 10_000, ..kind(KIND_CASH_BONUS) },
        kind(KIND_JAIL_FREE),
        part(1),
        part(9),
        part(14),
    ]
}

#[cfg(test)]
mod tests {
    use super::super::markers::category_of;
    use super::*;

    #[test]
    fn every_preview_marker_is_offered() {
        assert!(markers().iter().all(|reward| category_of(reward).is_some()));
    }

    #[test]
    fn the_region_page_has_a_text_at_its_stage() {
        assert!(nfsmw_career::regions::region_unlock_screen(REGION_STAGE).is_some());
    }
}
