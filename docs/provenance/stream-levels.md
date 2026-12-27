# Stream levels

- **Spec:** [specs/stream-levels.md](../specs/stream-levels.md)
- **Date:** 2026-12-16.
- **Sources read for the spec:** [dbalatoni13/nfsmw](https://github.com/dbalatoni13/nfsmw) (CC0-1.0), under
  `src/Speed/Indep/Src/EAXSound/`: `CARSFX/SFXObj_Pathfinder.cpp`, `CARSFX/SFXObj_Speech.cpp`,
  `CARSFX/SFXObj_NISStream.cpp`, `CARSFX/SFXObj_MomentStrm.cpp`, `Stream/GameSpeech.cpp`, `Stream/NISSFXModule.cpp`.
  Read for behaviour; no code copied.
- **Checked in the PC 1.3 executable** (SHA-256 `80774c2e5d619b4f120b48d4462896fd504c263399d203a238769cffde1d253c`), for
  behaviour only: the music's choice of output and its percent, the speaker table and the percent of speech, the
  conversion of the cut-scene and moment stream, the stereo speaker table and the channel layouts.
- **Install data:** `SOUND/MIXMAPS/MAPOUTPUT.mxb` (the levels and envelopes), `SOUND/STREAMS/NISAudio.*` (the channel
  counts and order), the `speech` and `aud_moment_strm` collections.
- **Implemented:** `crates/nfsmw/src/audio/stream_levels.rs`, `pcm.rs`, `output.rs`, `engine.rs`, the speech sink and the
  users of the moment stream.
- **Checked by:** unit tests of the conversions, the fold and the speech channel; ignored tests over an install for the
  levels at rest, the reductions, the rendered song, the moments and the channel order.
- **Limits:** no recording of the original was compared, and nobody has listened to the result.

### Shared channels

Inspected the installed mixer graph's main-state event inputs and consumers.
The speech and phone attenuation paths feed the player, other vehicles, ambient
traffic and police tracks. Some effects use a separate event for the same trigger.
The rewrite passes the existing stream evaluation to the independent vehicle
mixers, following the same event transfer already used for Speedbreaker.

The PC speaker-volume lookup for the unnamed speaker checks event 204
and the first two scheduled data words before handing the result to the
percentage converter. Only the phone selector for group 1 and line 6
gets the saturated twofold gain. The career phone table maps this to
message 95. Replaying a message uses the same selector in the rewrite.

### Movies

- **Date:** 2026-12-24.
- **Checked in the PC 1.3 executable** (the hash above), for behaviour only: the table of levels by file name, how a name
  is matched, the one place the level is set, its conversion to a gain, and that no option is read on the way.
- **Implemented:** `crates/nfsmw/src/movie/level.rs`, `audio/scene_sound.rs`. Written from the facts in the spec.
- **Known difference:** the master volume moves a movie here.

## Game moment camera

PC 1.3 camera publication (0x4D5CE0), sound camera selection (0x4D5D40) and master controller
(0x4B5BF6), with the CC0 reference's SndCamera and SFXCTL_MasterVol for names. Logged the sound
camera through controlled jump, roadblock and police shots. Both car shots transitioned from 0 to 3
and back. The cop shot stayed at 0. Checked main events 9, 12, 13 and 16 and their consumers
in the installed mixer map. This measures event timing and routing, not a comparison by ear.

The visual pulse (2026-12-26): message producer (0x469EC0) and the common object's inputs read in the PC executable,
events 3, 4 and 30 and their envelopes read from the installed mixer map. The game's own mix, recorded in a chase that
began by itself, stayed near -20 dB during the shot, with the rush at -13 to -15 dB before it and about -10 dB afterwards.

## PC option transfer, 2026-12-27

Same PC 1.3 image as above. Checked defaults (0056D5E0), the option writers
(0050F160 through 0050F570), controller publication (004B59F0), control evaluation
(004F4270), gain conversion (004E4120) and stream quantization (004F6FB5 and
004BAD20). Replayed the option and control arithmetic offline over all pairs of
integer percentages with synthetic settings. Checked the first five controls in
the standard, drag and both two-player maps. Calculated the isolated slot values
using installed bases and presets, with unrelated inputs neutral. This measures
settings transfer independently of source material, the playback device and
gameplay events. No executable code, tables or assets are included.
