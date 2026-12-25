//! The player's options inside a profile: the native options block, 33 dwords (`docs/formats/career-save.md`,
//! `docs/specs/player-options.md`). Only the options that belong to how a career is played are named here.

use super::layout::profile::OPTIONS;

/// Offsets inside the options block.
mod at {
    pub const MIRROR: usize = 0x15;
    pub const CAR_DAMAGE: usize = 0x16;
    pub const METRIC: usize = 0x17;
    pub const RACE_MAP: usize = 0x18;
    pub const FREE_ROAM_MAP: usize = 0x19;
    pub const GAME_MOMENTS: usize = 0x23;
    pub const GAUGES: usize = 0x5C;
    pub const RACE_INFORMATION: usize = 0x5D;
    pub const SCORE: usize = 0x5F;
    pub const LEADERBOARD: usize = 0x61;
    pub const CAMERA: usize = 0x68;
    pub const SPLIT_TIME: usize = 0x6C;
    pub const MANUAL: usize = 0x6D;
}

/// The options as the file stores them. The numbers keep the original's values; the caller gives them their meaning.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PlayerOptions {
    pub rear_view_mirror: bool,
    pub car_damage: bool,
    pub metric: bool,
    /// 0 static, 1 rotating, 2 off.
    pub race_map: u8,
    /// 0 static, 1 rotating, 2 off.
    pub free_roam_map: u8,
    pub game_moments: bool,
    pub gauges: bool,
    pub race_information: bool,
    pub score: bool,
    pub leaderboard: bool,
    /// 0 bumper, 1 hood, 2 close, 3 far, 4 super far, 5 drift, 6 pursuit.
    pub camera: u8,
    /// 0 on, 1 lap record, 2 best lap, 3 last lap, 4 off.
    pub split_time: u8,
    pub manual_transmission: bool,
}

impl PlayerOptions {
    /// What the original gives a new profile. The units follow the language of the game: imperial in English only.
    pub fn new_profile(english: bool) -> PlayerOptions {
        PlayerOptions {
            rear_view_mirror: true,
            car_damage: true,
            metric: !english,
            race_map: 1,
            free_roam_map: 0,
            game_moments: true,
            gauges: true,
            race_information: true,
            score: true,
            leaderboard: true,
            camera: 2,
            split_time: 0,
            manual_transmission: false,
        }
    }

    /// Reads the block out of a profile buffer.
    pub(super) fn read(profile: &[u8]) -> PlayerOptions {
        let byte = |at: usize| profile[OPTIONS + at];
        let on = |at: usize| byte(at) != 0;
        PlayerOptions {
            rear_view_mirror: on(at::MIRROR),
            car_damage: on(at::CAR_DAMAGE),
            metric: on(at::METRIC),
            race_map: byte(at::RACE_MAP),
            free_roam_map: byte(at::FREE_ROAM_MAP),
            game_moments: on(at::GAME_MOMENTS),
            gauges: on(at::GAUGES),
            race_information: on(at::RACE_INFORMATION),
            score: on(at::SCORE),
            leaderboard: on(at::LEADERBOARD),
            camera: byte(at::CAMERA),
            split_time: byte(at::SPLIT_TIME),
            manual_transmission: on(at::MANUAL),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::save::ProfileSave;
    use crate::save::layout::PROFILE_LEN;

    #[test]
    fn every_option_is_read_from_its_own_place() {
        let read = |changes: &[(usize, u8)]| {
            let mut buffer = vec![0u8; PROFILE_LEN];
            changes.iter().for_each(|(at, value)| buffer[OPTIONS + at] = *value);
            ProfileSave::from_profile_buffer(&buffer).unwrap().player_options()
        };
        let none = read(&[]);
        assert_eq!(read(&[(0x15, 1)]), PlayerOptions { rear_view_mirror: true, ..none });
        assert_eq!(read(&[(0x16, 1)]), PlayerOptions { car_damage: true, ..none });
        assert_eq!(read(&[(0x17, 1)]), PlayerOptions { metric: true, ..none });
        assert_eq!(read(&[(0x18, 2)]), PlayerOptions { race_map: 2, ..none });
        assert_eq!(read(&[(0x19, 1)]), PlayerOptions { free_roam_map: 1, ..none });
        assert_eq!(read(&[(0x23, 1)]), PlayerOptions { game_moments: true, ..none });
        assert_eq!(read(&[(0x5C, 1)]), PlayerOptions { gauges: true, ..none });
        assert_eq!(read(&[(0x5D, 1)]), PlayerOptions { race_information: true, ..none });
        assert_eq!(read(&[(0x5F, 1)]), PlayerOptions { score: true, ..none });
        assert_eq!(read(&[(0x61, 1)]), PlayerOptions { leaderboard: true, ..none });
        assert_eq!(read(&[(0x68, 3)]), PlayerOptions { camera: 3, ..none });
        assert_eq!(read(&[(0x6C, 4)]), PlayerOptions { split_time: 4, ..none });
        assert_eq!(read(&[(0x6D, 1)]), PlayerOptions { manual_transmission: true, ..none });
    }
}
