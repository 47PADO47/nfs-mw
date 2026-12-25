//! The races of Palmont (`docs/specs/carbon-races.md`) driven to the finish by six opponents among light traffic, each
//! followed in turn so that the physics of its car run.

use super::installed_tests::run_custom_race_setting;

#[test]
#[ignore = "needs both games (set NFSMW_GAME_DIR and NFSC_GAME_DIR); follows rivals through Palmont"]
fn installed_palmont_circuit_by_the_docks_is_finished_by_every_opponent() {
    run_custom_race_setting(true, true, "palmont.2.1.1", false);
}

#[test]
#[ignore = "needs both games (set NFSMW_GAME_DIR and NFSC_GAME_DIR); follows rivals through Palmont"]
fn installed_palmont_circuit_downtown_is_finished_by_every_opponent() {
    run_custom_race_setting(true, true, "palmont.3.3.1", false);
}

#[test]
#[ignore = "needs both games (set NFSMW_GAME_DIR and NFSC_GAME_DIR); follows rivals through Palmont"]
fn installed_palmont_sprint_uphill_is_finished_by_every_opponent() {
    run_custom_race_setting(true, true, "palmont.4.2.2", false);
}
