//! Which parts of the HUD package are shown. The package holds every element of the in-game HUD; the game turns
//! each on or off by feature. Here an element is on when the state it shows exists in this build: the speedometer
//! and the tachometer always, the nitrous and turbo gauges when the car has the hardware, the pursuit board and its
//! cool-down bar during a chase, the bounty row with the board. Race groups and heat arcs show their bound state;
//! the minimap shows when the scene has a map position for it.

use blackbox_feng::{ObjectRef, PackageId, Runtime, fe_hash_upper};

use super::leaderboard::{self, Kind};
use super::leaders::ROWS;
use super::minimap::{ARROW, BACKING, GROUP};

/// The speedometer group and the group of the tachometer (needle, face, gear, shift light, redline).
pub(super) const SPEEDOMETER: [u32; 1] = [0x941f_ff09];
pub(super) const TACHOMETER: [u32; 1] = [0x5164_d4ea];
/// The drag tachometer of `HUD_Drag.fng` (the needle, the 10000 rpm lines, the gear digit). Not in the race HUD.
pub(super) const DRAG_TACHOMETER: [u32; 1] = [0x157c_5b37];
/// The turbo gauge's group: its needle sits inside it. The name is the one the package uses.
pub(super) const TURBO_GROUP: &str = "TURBO_GROUP";
/// The nitrous gauge: its group (frame and icon) and the bar, a multi image next to the group.
pub(super) const NITROUS: [u32; 2] = [0x87c3_8e97, 0xedfb_6d37];
/// The rear-view mirror's backing, with the detector grille integrated under it.
const MIRROR: [u32; 1] = [0x9ee0_6631];
/// The standalone backing and detector objects. Authored scripts select the mirror/standalone poses.
const RADAR: [u32; 2] = [0x839e_7d77, 0x0627_43f5];
/// The radar's laser (`Radar_Icon.tga`): it shows over the base radar while the detector has a target.
const LASER: [u32; 1] = [0x6ccb_bbf1];
/// The pursuit board (`PursuitBoardGroup`): the backing, the timer and the bounty row. Shown while a chase runs.
pub(super) const PURSUIT_BOARD: [u32; 2] = [0xde89_e070, 0x7b42_2ba3];
/// The cops group (`0xe0b1430b`): the cops icon with its count, and the taken-out icon with the wrecked count. It shows
/// with the board, as the cops it counts are the chase's.
pub(super) const PURSUIT_COPS: [u32; 1] = [0xe0b1_430b];
/// The cool-down bar (`Cooldown_Meter_Group`): its track and fill. It sits inside the radar's group in the package,
/// so [`Layout::update`] decides it on its own flag. Shown once the player has started to get away.
pub(super) const COOLDOWN: [u32; 1] = [0x84a2_26ec];
/// The bounty row (`BOUNTY >` and the chase's pending bounty). It sits inside the pursuit board's group and shows with
/// it in every chase, as the game's board plays its appear on every update of a chase.
pub(super) const BOUNTY_ROW: [u32; 1] = [0x8674_e6d4];
/// The rings around the infraction icon (`hud/infractions.rs`): the icon's appear and leave fade them.
const INFRACTION_RINGS: u32 = 0x3345_911d;

/// What the layout shows this frame, one flag per feature.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Shown {
    /// A world with no map (a second world): the minimap, the heat ring and flame and the detector's disc stay hidden even where
    /// the package's layout puts them under a group that shows (the PC layout's heat group and arcs are inside the tachometer's).
    pub mapless: bool,
    /// The player hid the gauges: the tachometer and the meters do not show.
    pub no_gauges: bool,
    /// The player hid the speedometer: with the gauges, or with the race readout on the drag strip.
    pub no_speedometer: bool,
    pub radar: bool,
    pub heat: bool,
    pub nitrous: bool,
    pub turbo: bool,
    pub speedbreaker: bool,
    pub minimap: bool,
    pub laser: bool,
    pub mirror: bool,
    pub pursuit: bool,
    pub cooldown: bool,
    /// A race runs: the race information group (place, clock) shows.
    pub race: bool,
    pub trial: bool,
    /// A countdown step is up: the `321_GO_GROUP` shows.
    pub countdown: bool,
    /// A line of the generic message group is up.
    pub message: bool,
    /// The leaderboard's rows that show (0 hides the board): `LeaderBoardGroup` and its first rows (`hud/leaderboard.rs`).
    pub leaders: u8,
    /// The milestone board shows: a free-roam chase in the career (`hud/milestone_board.rs`).
    pub milestones: bool,
    /// The cost-to-state flasher is up or plays out (`hud/cost_to_state.rs`).
    pub cost_to_state: bool,
    /// The career's total bounty flasher is up or plays out (`hud/total_bounty.rs`).
    pub total_bounty: bool,
}

/// The elements and where they sit in the package.
pub struct Layout {
    package: PackageId,
    /// The parent of each object, as an index.
    parent: Vec<Option<usize>>,
    speedometer: Vec<usize>,
    tachometer: Vec<usize>,
    speedbreaker: Vec<usize>,
    nitrous: Vec<usize>,
    turbo: Vec<usize>,
    /// The group of the minimap's pieces, its backing disc and the player's arrow.
    minimap: Vec<usize>,
    mirror: Vec<usize>,
    radar: Vec<usize>,
    heat: Vec<usize>,
    /// The laser over the radar, shown while the detector has a target.
    laser: Vec<usize>,
    pursuit: Vec<usize>,
    pursuit_cops: Vec<usize>,
    cooldown: Vec<usize>,
    /// The milestone board's group.
    milestones: Vec<usize>,
    /// The cost-to-state flasher's group.
    cost_to_state: Vec<usize>,
    /// The total bounty flasher's group.
    total_bounty: Vec<usize>,
    /// The infraction notifier: the icon and its rings, the count, the header and the four rows. Always in the layout:
    /// each part rests at zero alpha in its own `HIDE` script until a new infraction plays it.
    infractions: Vec<usize>,
    race: Vec<usize>,
    race_lap: Vec<usize>,
    position: Vec<usize>,
    countdown: Vec<usize>,
    message: Vec<usize>,
    /// The leaderboard's group, the objects of each row, and the online headset icons (held hidden: no online game).
    leaders: Vec<usize>,
    leader_rows: Vec<Vec<usize>>,
    leader_icons: Vec<usize>,
    applied: Option<Shown>,
    /// The objects of the gauges that do not show while the player hides them.
    gauges_off: Vec<usize>,
}

impl Layout {
    pub fn new(rt: &Runtime, package: PackageId) -> Self {
        let objects = rt.package(package).map(|p| p.objects.clone()).unwrap_or_default();
        let index_of: std::collections::HashMap<u32, usize> =
            objects.iter().enumerate().map(|(i, o)| (o.guid, i)).collect();
        let parent = objects
            .iter()
            .enumerate()
            .map(|(i, o)| o.parent.and_then(|g| index_of.get(&g).copied()).filter(|p| *p != i))
            .collect();
        let find = |hashes: &[u32]| -> Vec<usize> {
            hashes.iter().filter_map(|h| rt.find(package, *h)).map(|o| o.index).collect()
        };
        let mut tachometer = find(&[TACHOMETER[0], DRAG_TACHOMETER[0]]);
        if rt.find(package, DRAG_TACHOMETER[0]).is_some() {
            // These are siblings of the countdown, outside the group containing the dial.
            tachometer.extend(find(&[super::drag::LIGHT, super::drag::HOT_LIGHT, super::gauges::PERFECT_SHIFT]));
        }
        Self {
            package,
            parent,
            speedometer: find(&SPEEDOMETER),
            tachometer,
            speedbreaker: find(&[
                fe_hash_upper(super::speedbreaker::GROUP),
                fe_hash_upper(super::speedbreaker::ICON),
                fe_hash_upper(super::speedbreaker::MASK),
                super::speedbreaker::LINEAR_GROUP,
            ]),
            nitrous: find(&NITROUS),
            turbo: find(&[fe_hash_upper(TURBO_GROUP)]),
            // The helicopter's icon is a group in the package's icon group, which nothing else shows: it is a minimap
            // root so that its picture and blades show with it once its blip unhides the group.
            minimap: find(&[
                fe_hash_upper(GROUP),
                fe_hash_upper(BACKING),
                fe_hash_upper(ARROW),
                fe_hash_upper(super::blip_styles::HELICOPTER_GROUP),
            ]),
            mirror: find(&MIRROR),
            radar: find(&RADAR),
            heat: find(&[0xC46A_80A9, 0xB0F6_3386]),
            laser: find(&LASER),
            pursuit: find(&PURSUIT_BOARD),
            pursuit_cops: find(&PURSUIT_COPS),
            cooldown: find(&COOLDOWN),
            milestones: find(&super::milestone_board::BOARD),
            cost_to_state: find(&[fe_hash_upper(super::cost_to_state::GROUP)]),
            total_bounty: find(&[super::total_bounty::GROUP]),
            infractions: find(&infraction_roots()),
            race: find(&super::race::root_hashes()),
            position: find(&super::race::position_hashes()),
            race_lap: find(&[super::race::lap_hash()]),
            countdown: find(&[super::race::count_hash()]),
            message: find(&super::race::message_roots()),
            leaders: find(&[leaderboard::GROUP]),
            leader_rows: (0..ROWS)
                .map(|k| {
                    let row = [Kind::Data, Kind::Place, Kind::Backing].map(|kind| leaderboard::row_hashes(kind)[k]);
                    find(&row)
                })
                .collect(),
            leader_icons: find(&leaderboard::row_hashes(Kind::Icon)),
            applied: None,
            gauges_off: Vec::new(),
        }
    }

    /// Shows the speedometer and the tachometer (unless the player hid them) and the features asked for, and hides everything else in the package.
    /// Nothing happens while the request is the one already applied.
    pub fn update(&mut self, rt: &mut Runtime, want: Shown) {
        if self.applied == Some(want) {
            return;
        }
        self.applied = Some(want);
        let mut shown = vec![false; self.parent.len()];
        let mut roots: Vec<usize> = Vec::new();
        if !want.no_gauges {
            roots.extend(&self.tachometer);
            roots.extend(&self.speedbreaker);
        }
        if !want.no_speedometer {
            roots.extend(&self.speedometer);
        }
        roots.extend(&self.infractions);
        if want.mirror {
            roots.extend(&self.mirror);
        }
        if want.radar {
            roots.extend(&self.radar);
        }
        if want.heat {
            roots.extend(&self.heat);
        }
        if want.race {
            roots.extend(&self.race);
        }
        if want.countdown {
            roots.extend(&self.countdown);
        }
        if want.message {
            roots.extend(&self.message);
        }
        if want.leaders > 0 {
            roots.extend(&self.leaders);
        }
        if want.nitrous {
            roots.extend(&self.nitrous);
        }
        if want.turbo {
            roots.extend(&self.turbo);
        }
        if want.speedbreaker {
            roots.extend(&self.speedbreaker);
        }
        if want.minimap {
            roots.extend(&self.minimap);
        }
        if want.laser {
            roots.extend(&self.laser);
        }
        if want.pursuit {
            roots.extend(&self.pursuit);
            roots.extend(&self.pursuit_cops);
            // Both meter roots stay eligible through their authored crossfade.
            roots.extend(&self.cooldown);
        }
        if want.cooldown {
            roots.extend(&self.cooldown);
        }
        if want.milestones {
            roots.extend(&self.milestones);
        }
        if want.cost_to_state {
            roots.extend(&self.cost_to_state);
        }
        if want.total_bounty {
            roots.extend(&self.total_bounty);
        }
        for root in roots {
            // The root's ancestors have to show for it to show; everything under it shows with it.
            let mut up = Some(root);
            for _ in 0..self.parent.len() {
                let Some(i) = up else { break };
                shown[i] = true;
                up = self.parent[i];
            }
            for (i, slot) in shown.iter_mut().enumerate() {
                *slot |= self.is_under(i, root);
            }
        }
        if want.mapless {
            for &root in self.heat.iter().chain(&self.radar).chain(&self.minimap) {
                for (i, slot) in shown.iter_mut().enumerate() {
                    *slot &= !self.is_under(i, root);
                }
            }
        }
        if want.no_speedometer {
            for (i, slot) in shown.iter_mut().enumerate() {
                *slot &= !self.is_under_any(i, &self.speedometer);
            }
        }
        // The parts without a bound feed stay hidden under whatever shows around them.
        for (i, slot) in shown.iter_mut().enumerate() {
            // The lap group is the tollbooth milestone group (not bound); a lap count shows in the progress group.
            let race_part = self.is_under_any(i, &self.race_lap)
                || (want.trial && self.is_under_any(i, &self.position))
                || (!want.countdown && self.is_under_any(i, &self.countdown));
            // The rows past the racers are hidden, and the online headsets always (there is no online game).
            let unused_row = self
                .leader_rows
                .iter()
                .enumerate()
                .any(|(k, row)| k >= usize::from(want.leaders) && self.is_under_any(i, row));
            if race_part || unused_row || self.is_under_any(i, &self.leader_icons) {
                *slot = false;
            }
        }
        let gauges = [&self.speedometer, &self.tachometer, &self.speedbreaker, &self.nitrous, &self.turbo];
        self.gauges_off = match want.no_gauges || want.no_speedometer {
            true => (0..shown.len())
                .filter(|&i| !shown[i] && gauges.iter().any(|roots| self.is_under_any(i, roots)))
                .collect(),
            false => Vec::new(),
        };
        for (index, shown) in shown.into_iter().enumerate() {
            rt.set_hidden(ObjectRef { package: self.package, index }, !shown);
        }
    }

    /// A radar or leave script can otherwise show the old board after a race starts.
    pub fn hide_chase_board(&self, rt: &mut Runtime) {
        for &index in self.pursuit.iter().chain(&self.pursuit_cops).chain(&self.cooldown).chain(&self.milestones) {
            rt.set_hidden(ObjectRef { package: self.package, index }, true);
        }
    }

    /// Hides the gauges the player switched off again, after the package's scripts ran for the frame.
    pub fn keep_gauges_hidden(&self, rt: &mut Runtime) {
        for &index in &self.gauges_off {
            rt.set_hidden(ObjectRef { package: self.package, index }, true);
        }
    }

    /// Hides the minimap, the heat ring and the detector for good (a world with no map). Called after the package's scripts ran for
    /// the frame: an authored script that shows one of them again (the heat arcs' own, the detector's appear) is overruled.
    pub fn hide_mapless(&self, rt: &mut Runtime) {
        for &index in self.heat.iter().chain(&self.radar).chain(&self.minimap) {
            rt.set_hidden(ObjectRef { package: self.package, index }, true);
        }
    }

    /// `i` is `root` or lies below it.
    fn is_under(&self, mut i: usize, root: usize) -> bool {
        for _ in 0..self.parent.len() {
            if i == root {
                return true;
            }
            let Some(p) = self.parent[i] else { return false };
            i = p;
        }
        false
    }

    fn is_under_any(&self, i: usize, roots: &[usize]) -> bool {
        roots.iter().any(|root| self.is_under(i, *root))
    }
}

/// The name hashes of the infraction notifier's parts.
fn infraction_roots() -> Vec<u32> {
    use super::infractions::{COUNT, HEADER, ICON};
    let rows = (1..=4).map(|n| fe_hash_upper(&format!("INFRACTION_GROUP_{n}")));
    [ICON, COUNT, HEADER]
        .into_iter()
        .map(fe_hash_upper)
        .chain(rows)
        .chain([INFRACTION_RINGS, fe_hash_upper("EventIcon")])
        .collect()
}
