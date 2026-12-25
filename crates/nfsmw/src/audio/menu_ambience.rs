//! Background loop for the front end. See docs/specs/menu-ambience.md.
use super::{
    Audio,
    radio::{
        feeder,
        stream::{StreamData, StreamHandle},
    },
    volume,
};
use ea_audio::mus::{
    Mpf,
    graph::{Graph, NodeKind},
};
use game_install::GameDir;
use kira::Tween;
use std::time::Duration;

/// Where a menu stands, as far as its background sound goes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MenuRoom {
    /// The main menu and every menu in its room.
    Main,
    SafeHouse,
    /// The customization shop and its backroom.
    Shop,
    CarLot,
    /// The rap sheet's own screens, whatever room is behind them. Its event has three loops, picked by a control value
    /// that has not been read; the first one plays.
    RapSheet,
}

impl MenuRoom {
    /// The music map's event with the room's loop.
    fn event(self) -> u32 {
        match self {
            MenuRoom::SafeHouse => 0x0146_eda3,
            MenuRoom::Shop => 0x0196_e300,
            MenuRoom::Main => 0x0176_90d2,
            MenuRoom::CarLot => 0x01e6_ff17,
            MenuRoom::RapSheet => 0x0153_1659,
        }
    }
}

#[derive(Default)]
pub(super) struct Bed {
    playing: Option<(MenuRoom, StreamHandle)>,
    /// The room whose loop could not be opened, so it is not tried again every frame.
    failed: Option<MenuRoom>,
    level: Option<f32>,
}

fn open(dir: &GameDir, room: MenuRoom) -> Result<StreamData, String> {
    let bytes = dir.read("SOUND/PFDATA/MW_Music.mpf").map_err(|e| e.to_string())?;
    let graph = Graph::parse(&bytes).map_err(|e| e.to_string())?;
    let map = Mpf::parse(&bytes).map_err(|e| e.to_string())?;
    let node = graph
        .event(room.event())
        .and_then(|event| {
            event.actions.iter().filter_map(|a| a.branch_node()).find(|&index| {
                graph.nodes.get(index).is_some_and(|node| matches!(node.section, 5 | 6) && node.kind == NodeKind::Head)
            })
        })
        .ok_or("front-end ambience is missing")?;
    let chain = map.chain(&graph, node, 64).map_err(|e| e.to_string())?;
    if chain.segments.is_empty() || chain.segments.iter().any(|s| graph.nodes[s.node].part as usize != node) {
        return Err("unrecognized front-end ambience chain".into());
    }
    let file = dir.resolve("SOUND/PFDATA/MW_Music.mus").ok_or("music stream file missing")?;
    let started = feeder::start_mode(file, map.into(), chain.into(), true)?;
    Ok(StreamData { blocks: started.blocks, sample_rate: started.sample_rate })
}

impl Audio {
    /// Plays the loop of `room`, or stops the one that plays when no menu wants any.
    pub(super) fn update_menu_ambience(&mut self, room: Option<MenuRoom>) {
        let Some(room) = room else {
            self.menu_bed.playing = None;
            self.menu_bed.level = None;
            return;
        };
        let song = self.volumes.music > 0.001 && self.now_playing().is_some_and(|now| !now.paused);
        let target = self.stream_levels.menu_ambience() * if song { 0.20 } else { 1.0 };
        let Some(out) = self.output.as_mut() else { return };
        let bed = &mut self.menu_bed;
        if bed.failed == Some(room) {
            return;
        }
        if bed.level != Some(target) {
            let duration = if bed.level.is_none() { Duration::ZERO } else { Duration::from_millis(300) };
            out.ambience.set_volume(volume::decibels(target), Tween { duration, ..Default::default() });
            bed.level = Some(target);
        }
        if bed.playing.as_ref().is_some_and(|(playing, _)| *playing == room) {
            return;
        }
        match open(&self.dir, room).and_then(|data| out.ambience.play(data).map_err(|e| e.to_string())) {
            Ok(voice) => {
                voice.set_fade_out(0.18);
                bed.playing = Some((room, voice));
                log::info!("menu ambience: playing the {room:?} stream at gain {target}");
            }
            Err(error) => {
                bed.playing = None;
                bed.failed = Some(room);
                log::warn!("menu ambience unavailable: {error}");
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[ignore = "requires installed audio"]
    fn every_room_has_its_own_installed_loop() {
        let dir = GameDir::open(std::env::var_os("NFSMW_GAME_DIR").unwrap()).unwrap();
        let mut audio = Audio::replay(dir, 48000);
        audio.update_stream_levels(true, Default::default(), 1.0 / 60.0);
        for room in [MenuRoom::Main, MenuRoom::SafeHouse, MenuRoom::Shop, MenuRoom::CarLot, MenuRoom::RapSheet] {
            audio.update_menu_ambience(Some(room));
            assert_eq!(audio.menu_bed.playing.as_ref().map(|(playing, _)| *playing), Some(room));
        }
    }

    #[test]
    #[ignore = "requires installed audio"]
    fn installed_menu_ambience_plays_in_the_effects_mix_and_stops_on_exit() {
        let dir = GameDir::open(std::env::var_os("NFSMW_GAME_DIR").unwrap()).unwrap();
        let mut audio = Audio::replay(dir, 48000);
        audio.set_volumes(super::super::Volumes { music: 0.0, ..Default::default() });
        audio.update_stream_levels(true, Default::default(), 1.0 / 60.0);
        audio.update_menu_ambience(Some(MenuRoom::SafeHouse));
        assert!(audio.menu_bed.playing.is_some());
        let mut peak = 0.0_f32;
        for _ in 0..80 {
            std::thread::sleep(Duration::from_millis(1));
            audio.update_menu_ambience(Some(MenuRoom::SafeHouse));
            for s in audio.render_replay(800) {
                peak = peak.max(s.abs());
            }
        }
        eprintln!("menu ambience gain {:?} peak {peak}", audio.menu_bed.level);
        assert!(peak > 0.0001 && peak < 1.0);
        assert!(audio.menu_bed.playing.as_ref().unwrap().1.position_secs() > 0.5);
        audio.update_menu_ambience(None);
        for _ in 0..24 {
            audio.render_replay(800);
        }
        assert!(audio.render_replay(800).iter().all(|v| v.abs() < 0.00001));
    }
}
