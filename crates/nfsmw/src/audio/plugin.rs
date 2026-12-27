//! The Bevy side: creates [`Audio`] and keeps its volumes in step with the settings.

use bevy_app::{App, Plugin, Update};
use bevy_ecs::prelude::*;
use bevy_time::Time;
use game_install::GameDir;

use super::cell_call;
use super::oneshot::{self, OneShotPlayer};
use super::preview_play::PreviewPlayer;
use super::{Audio, MusicInput, Volumes};
use crate::app::FrameSet;
use crate::app::Host;
use crate::settings::Settings;

pub struct AudioPlugin {
    pub dir: GameDir,
}

/// The volumes the settings ask for.
pub fn volumes_of(settings: &Settings) -> Volumes {
    Volumes {
        master: settings.master_volume.amplitude(),
        music: settings.menu_music_volume.amplitude(),
        sfx: settings.sfx_volume.amplitude(),
        engine: settings.engine_volume.amplitude(),
        hud: settings.hud_options.hud_volume,
    }
}

pub(super) fn volumes_in_context(settings: &Settings, driving: bool, preview: bool) -> Volumes {
    let mut volumes = volumes_of(settings);
    if driving && !preview {
        volumes.music = settings.game_music_volume.amplitude();
    }
    volumes
}

impl Plugin for AudioPlugin {
    fn build(&self, app: &mut App) {
        let volumes = app.world().get_resource::<Settings>().map(volumes_of).unwrap_or_default();
        let mut audio = Audio::new(self.dir.clone(), volumes);
        #[cfg(windows)]
        if let Some(settings) = app.world().get_resource::<Settings>()
            && let Some(super::OutputManager::Device(manager)) = audio.output.as_mut().map(|o| &mut o.manager)
        {
            manager.backend_mut().configure(settings.audio_output, volumes.master);
        }
        audio.set_air_support(super::chase::load_air_support());
        app.init_resource::<MusicInput>().insert_non_send(audio).add_systems(
            Update,
            (
                sync_radio.in_set(FrameSet::Prepare),
                super::radio::input::radio_input.in_set(FrameSet::Ui),
                drive_car.in_set(FrameSet::Ui),
                play_preview.in_set(FrameSet::Ui),
                play_one_shots.in_set(FrameSet::Ui),
                play_cell_calls.in_set(FrameSet::Ui),
                play_menu_sounds.after(drive_car).in_set(FrameSet::Ui),
            ),
        );
        super::speech::add_systems(app);
        super::eatrax_preview::add_systems(app);
    }
}

/// `radio = false` in the config file and `set radio off` in the console reach the radio. Only a change of the setting
/// does: the `radio on` and `radio off` commands stay in force until the setting changes again.
fn sync_radio(settings: Res<Settings>, mut audio: NonSendMut<Audio>, mut applied: Local<Option<bool>>) {
    let _trace = blackbox_trace::scope("Audio: radio settings");
    if *applied == Some(settings.radio) {
        return;
    }
    *applied = Some(settings.radio);
    audio.set_radio_wanted(settings.radio);
}

/// The sound viewer's transport: what the scene asks for plays, and its playhead is reported back. A scene without one
/// stops what it had started.
fn play_preview(host: NonSendMut<Host>, mut audio: NonSendMut<Audio>, mut player: Local<PreviewPlayer>) {
    let _trace = blackbox_trace::scope("Audio: previews");
    match host.scene.sound_preview() {
        Some(preview) => player.service(&mut audio, &preview),
        None => player.stop(),
    }
}

/// The one-shot sounds the mods asked for (`bb.audio` `play`) since the last frame.
fn play_one_shots(mut audio: NonSendMut<Audio>, mut player: Local<OneShotPlayer>) {
    let _trace = blackbox_trace::scope("Audio: one shots");
    oneshot::service(&mut audio, &mut player);
}

/// The voices of the phone calls and messages asked for since the last frame (`cell_call.rs`).
fn play_cell_calls(mut audio: NonSendMut<Audio>) {
    let _trace = blackbox_trace::scope("Audio: cell call voices");
    // A NIS skip clears the speech queue before the frame's new voices are queued.
    audio.follow_nis_speech();
    cell_call::service(&mut audio);
}

fn play_menu_sounds(mut audio: NonSendMut<Audio>, time: Res<Time>) {
    super::record::advance(time.delta_secs());
    audio.update_menu(time.delta_secs());
}

/// The scene's car plays its engine.
pub(super) fn drive_car(
    mut host: NonSendMut<Host>,
    time: Res<Time>,
    mut music: ResMut<MusicInput>,
    mut audio: NonSendMut<Audio>,
    settings: Option<Res<Settings>>,
    frontend: Option<Res<crate::frontend::Frontend>>,
) {
    let _trace = blackbox_trace::scope("Audio: car / traffic / music update");
    // A scene that went away takes its soundtrack with it, even when the next one has none.
    let scene_changed = audio.follow_scene_change(host.scene_changes);
    if scene_changed {
        *music = MusicInput::default();
    }
    let photo = frontend.as_ref().and_then(|frontend| frontend.photo_audio_state());
    audio.set_presentation_mix(photo, host.scene.clip_playing());
    let car = host.scene.car_sound();
    // Pausing keeps the game volume setting. EA Trax previews use the menu level.
    let paused = host.scene.paused();
    let driving = car.is_some() || paused;
    let hold = frontend.as_ref().is_some_and(|frontend| frontend.holds_game_audio());
    let rap_sheet = frontend.as_ref().is_some_and(|frontend| frontend.rap_sheet_open());
    let preview = frontend.is_some_and(|frontend| frontend.jukebox_active());
    if let Some(settings) = settings.as_ref() {
        let wanted = volumes_in_context(settings, driving, preview);
        #[cfg(windows)]
        {
            audio.movie_surround = settings.movie_surround;
            if let Some(super::OutputManager::Device(manager)) = audio.output.as_mut().map(|o| &mut o.manager) {
                manager.backend_mut().configure(settings.audio_output, wanted.master);
            }
        }
        if audio.volumes() != wanted {
            audio.set_volumes(wanted);
        }
    }
    audio.set_race_paused(hold);
    #[cfg(windows)]
    audio.update_surround();
    if hold {
        // Pausing hides the car state. Stopping its voices here would destroy
        // the stream positions that the mixer is holding for resume.
        audio.trace.advance(time.delta_secs());
        return;
    }
    // A presentation can cover the running world. Keep its continuous emitters across the mute.
    let retain_world = (audio.world_muted || photo.is_some()) && car.is_none() && !scene_changed;
    if !retain_world {
        audio.drive_car(car.as_ref(), time.delta_secs());
    }
    // Player 2's engine in a co-op session is a voice of its own, heard through the same listener.
    let second_car = host.scene.second_car_sound();
    if !retain_world {
        audio.drive_second_car(second_car.as_ref(), time.delta_secs());
    }
    // HUD sync samples this on the next scene frame. No voice must clear a previous voice's value.
    host.scene.note_car_visual_rpm(0, audio.car_visual_rpm(0));
    host.scene.note_car_visual_rpm(1, audio.car_visual_rpm(1));
    audio.update_common(host.scene.take_common_sounds(), time.delta_secs());
    // The NIS player asks for the stream of the scene it plays, and hears back whether the stream still plays.
    audio.update_nis(host.scene.nis_audio());
    host.scene.note_nis_audio(audio.nis_playing());
    audio.trace.advance(time.delta_secs());
    let traffic = host.scene.take_traffic_sounds();
    if let Some(state) = &car {
        audio.update_traffic(traffic, state.view);
    }
    if car.is_none() && !retain_world {
        audio.stop_traffic();
    }
    // The helicopter's rotor follows the same car: it stops with the pause (no car state) and when the car is gone.
    let heli = host.scene.rotor_frame(time.delta_secs());
    match &car {
        Some(state) => audio.update_heli(heli, state.view),
        None if !retain_world => audio.stop_heli(),
        None => {}
    }
    // The police sirens follow the same car and stop with it.
    let sirens = host.scene.siren_frame(time.delta_secs());
    match &car {
        Some(state) => audio.update_sirens(sirens, state.view),
        None if !retain_world => audio.stop_sirens(),
        None => {}
    }
    // Each petrol-station blast of this frame plays its explosion.
    let view = car.as_ref().map(|state| state.view).unwrap_or(audio.speedbreaker.view);
    audio.update_explosion(view, time.delta_secs());
    // The moment stream all moment recordings share: its clock, and the breaker markers the car comes near.
    if car.is_some() {
        audio.update_moment_stream(view, time.delta_secs());
    }
    for position in host.scene.take_explosions() {
        audio.play_explosion(position, view);
    }
    audio.update_world_effect_audio(host.scene.take_world_effect_audio(), view, time.delta_secs());
    // The sputter pops of this frame reach the scene, which lights the tail pipes for them.
    let pops = audio.take_sputter_pops();
    if pops > 0 {
        host.scene.note_sputters(pops);
    }
    // The chase of the world reaches the music and the speech; the pursuit music takes the songs' place while a chase
    // is on and for a while after it.
    let chase = host.scene.pursuit_feed();
    if !paused {
        audio.follow_roam(host.scene.roam_feed());
    }
    let speech_dt = if paused { 0.0 } else { time.delta_secs() };
    {
        let _trace = blackbox_trace::scope("Audio: chase music and speech");
        audio.follow_chase(&mut music, chase.as_ref(), host.scene.pursuit_ended(), speech_dt);
    }
    let phone_call = audio.speech.loaded().and_then(|speech| speech.line()).is_some_and(|line| line.phone_call);
    host.scene.note_speech(audio.police_speech_phase(), phone_call);
    // The dispatcher's 911 report was said: the world starts the call.
    if !paused && let Some(secs) = audio.take_911_call() {
        host.scene.start_911_call(secs);
    }
    let scene_soundtrack = host.scene.owns_soundtrack();
    let music = match settings.as_ref().is_none_or(|settings| settings.interactive_music) {
        true => music.state(),
        false => super::interactive::MusicState { pursuit: None, ..music.state() },
    };
    let songs_free = audio.update_interactive(&music, driving && !scene_soundtrack, time.delta_secs());
    audio.update_radio(
        driving,
        host.scene.radio_on_menus(),
        !songs_free || scene_soundtrack || host.scene.holds_radio() || rap_sheet,
    );
    audio.follow_clip(host.scene.as_mut());
    let view = super::AudioView { speedbreaker: car.is_some() && view.speedbreaker, ..view };
    audio.update_stream_levels(!driving || preview, view, time.delta_secs());
    let menus = host.scene.radio_on_menus() && !driving && !scene_soundtrack && !host.scene.holds_radio();
    let room = if rap_sheet { super::MenuRoom::RapSheet } else { host.scene.menu_room() };
    audio.update_menu_ambience(menus.then_some(room));
}

#[cfg(test)]
#[path = "music_volume_tests.rs"]
mod music_volume_tests;
