# Levels of the streamed sounds

Songs, pursuit music, radio speech, cut-scene audio and the moment recordings play outside the AEMS voices. The game
still takes their levels from the dynamic mixer ([dynamic-mixer.md](dynamic-mixer.md)), so a cue and a song meet at the
balance the map authors. Playing a stream at full level buries every cue and world effect.

## 1. Authored levels **[exe] [install]**

Object 1 of state 1 holds the music, object 1 of state 0 the speech, object 5 of state 0 the cut-scene stream. With
every volume option at full and nothing else happening:

| Stream | Output | Authored | Plays at |
|---|---|---|---|
| Song in the menus | music 0 | -11.33 dB | 27 % |
| Song in a game | music 1 | -5.99 dB | 50 % |
| Pursuit music | music 3 | -1.00 dB | 88 % |
| Speech, dispatcher (voice 2) | speech 10 | -2.00 dB | 79/127 |
| Speech, voice 1 | speech 11 | -5.77 dB | 51/127 |
| Speech, voices 3 to 8 | speech 3 to 8 | -5.77 dB, voice 5 -7.99 dB | 51/127, 39/127 |
| Phone calls and unnamed voices | speech 14 | -5.77 dB | 51/127 |
| Static around a radio line | speech 13 | -2.00 dB | 15-bit |
| Cut scene before a race | cut scene 1 | -6.00 dB | 81/127 |
| Cut scene of an arrest | cut scene 2 | -5.44 dB | 86/127 |

Music outputs 4 and 5 hold the menu and the game ambience, which the rewrite does not play.

Each kind converts its 15-bit output its own way:

- Music: whole percent, `(q * 100) >> 15`, of the stream's level.
- Speech: the same percent, used as a 7-bit voice level (`percent / 127`). A full line is therefore 2 dB under full.
  The scheduled phone call with bucket mask 2 and line mask 64 (call 95)
  doubles its 15-bit level, capped at 32767, before percentage conversion.
  Apply the same selector to a replay of the call.
- Cut scenes and moments: `q >> 8` limited to 100 and read as a percentage, then `percent * 127 / 100` as a 7-bit voice
  level. An output of about -2 dB or more plays at full. Reading `q >> 8` as `n / 127` is 2 dB too quiet.

## 2. What moves them **[install]**

| Cause | Music | Other |
|---|---|---|
| A line of the police radio sounds | -5.55 dB times the event's `Clarity` / 10 | |
| A phone call sounds | -8.22 dB, over about a second | cut scenes -6.44 dB |
| A pursuit breaker's own recording starts (`pursuit_breaker_moments`) | -18.0 dB for about a second, back over 3 s | |

The envelopes are the map's. "Sounds" is the busy test of the speech channel, which includes the silence an event
enforces after its line.

## 3. Channels on stereo output **[exe]**

- A mono voice straight ahead gets the square root of one half on each side. This holds for the engine synthesiser and
  for a mono speech line as it does for an effect.
- A stereo recording has its channels at 90 degrees left and right: each plays in full on its side.
- A six-channel recording (the cut-scene takes) is in the order left, centre, right, left rear, right rear, bass. Left and
  left rear play in full on the left, right and right rear on the right, centre and bass at the square root of one half
  on both. Four channels are two stereo pairs.

## 4. This rewrite

`crates/nfsmw/src/audio/stream_levels.rs` evaluates both states once a frame. The songs and the pursuit music each have a
track inside the music group. The jukebox preview uses the menu output. The Speedbreaker filter stays on the group.

### Volume options **[exe] [install]**

Keep the saved percentages. With single-precision fractions M (master) and C (category), compute
K = curve(1, trunc(M × 32767)) × float32(1 / 32767). Retain extra precision in the products.
State 0 controller 0 receives trunc((1 − C × M × K) × 32767) at inputs 0–5 in the order menu music,
game music, speech, effects, engine, engine. Full gives 1, zero gives 32767. Music uses shape 4,
the others shape 8. The first five controls have a −100 dB swing. The same inputs scale events,
including the radio duck. Evaluate them in every active map before adding presets, limiting and
quantizing. Apply the result once, before output layout selection. Keep the master override for
movies (§6) and the custom HUD independent of these controls. For mod effects and engine samples
without an authored channel, apply the corresponding shape 8 gain relative to full on a separate
track. Without a readable map, keep the world and engine controls on their output groups and
use the linear music fallback.

| Master / category | Music control (dB) | Other control (dB) | Menu / game / pursuit (%) | Dispatch (/127) | Common / FE (Q15) |
|---|---:|---:|---|---:|---|
| Defaults | −3.20 | −0.01 | 18 / 34 / 61 | 79 | 6359 / 5596 |
| 100 / 100 | −0.01 | −0.01 | 27 / 50 / 88 | 79 | 6359 / 5596 |
| 100 / 50 | −10.71 | −6.02 | 7 / 14 / 25 | 39 | 3183 / 2801 |
| 50 / 100 | −16.50 | −9.06 | 4 / 7 / 13 | 27 | 2243 / 1973 |
| 50 / 50 | −28.37 | −15.07 | 1 / 1 / 3 | 13 | 1122 / 988 |
| Either zero | −84.29 | −84.29 | 0 / 0 / 0 | 0 | 0 / 0 |

These are isolated outputs at rest. The pursuit submix includes state 0 control 18, a +2.88 dB
boost scaled by control 19 (game music). At zero speech input, its unscaled result is −0.02 dB
after the Q15 round trip. Retain the scaled residual before converting to whole percent.

The last row falls below the Q15 cutoff. Engine and effects retain their individual dynamic bases,
distance and event terms. A control value alone does not measure the loudness of a running car.

## 5. Shared vehicle and speech levels

The installed map routes global events 1 (speech), 10 (speech effects), 14 (phone),
15 (phone effects) and 33 (pursuit breaker) to different combinations of outputs.
Use the same envelope positions and gains for the active player cars, rival engines,
ambient vehicles, sirens and rotor when their own maps consume these events.
A voice entering part-way through a line inherits its current attenuation. Each map
decides which events actually affect its channels. **[ours]** The vehicle updates
receive the latest complete stream frame, before the next stream evaluation.

The jump and roadblock tracking shots select sound camera 3. Main controller 0 input 9 stays high
through the shot, then releases. Event 9 lowers game and pursuit music by about 6 dB. The vehicle
mixers share the same controller's events, including 16. The police zoom retains the driving mix.
The breaker track uses ICE camera 4 and its recording retains its separate reduction **[verified]**.

A pursuit's shot pulses main object 4 input 1 once, which runs three events that quiet the driving sounds: 3 (-21.55 dB)
and 30 (-16.66 dB) lower, 4 (+4.66 dB) raises. They rise in a few ticks, hold for about 2.8 s and release within a second
**[install]**. The vehicle mixers share them, so the engine is nearly silent while the world stands still.

### Driving music

The active song sets music object 1 input 6 to 32767. Pursuit music uses input 7.
Clear both when silent. Share the five resulting state 1 events with the vehicle
mixers alongside the existing state 0 events. The map controls the fade. **[install]**

| Event | Trigger | Level | Outputs |
|---|---|---|---|
| 0 | song | -20.66 dB | weather wind |
| 1 | song | -13.55 dB | wind, asphalt and wet road noise |
| 2 | pursuit | -20.22 dB | wind, weather wind |
| 3 | pursuit | -13.11 dB | road noise |
| 4 | pursuit | +1.55 dB | speech and siren |

In the PC drive with music, wind and asphalt were about 4.8 times quieter.
The siren has a separate volume output from the police engine. **[install + live]**

Still open are menu and game ambience, some state fades, the panning and distance of
speech, and the low-pass of a line. A positioned six-channel recording would be folded before it is panned; the game pans
each channel. A PC energy meter confirmed audible menu cues and quiet gameplay pauses. Individual sources have not been compared by ear.

## 6. Movies **[exe] [live]**

The sound of a prerecorded movie does not pass the dynamic mixer. The game looks its level up by the start of the file's
name, in any case, and sets it once when the movie starts, as a linear gain of `level / 127`:

| Movie | Level | Gain |
|---|---|---|
| `attract_movie` | 90 | -3.0 dB |
| the six tutorials (`drag`, `sprint`, `tollbooth`, `bounty`, `pursuit`, `speedtrap`) | 85 | -3.5 dB |
| `ealogo` | 80 | -4.0 dB |
| `intro_movie`, `psa` | 75 | -4.6 dB |
| `blacklist_01` to `blacklist_15` | 65 | -5.8 dB |
| the story's cutscenes (`storyfmv_...`) | 127 | full |
| any other | 127 | full |

No volume option takes part: the master, music and effects sliders leave a movie as it is.

In this rewrite (`movie/level.rs`, `audio/scene_sound.rs`) a movie has a track beside the volume groups. **[ours]** The
master volume still applies, so that a player who turned the whole game down or off does not get a movie at full level.
