# Sequenced scenery sound evidence

Spec: [scenery effect audio](../specs/scenery-effect-audio.md).

The installed tollbooth_seq responds to WORLD_DETACHED with a zero-instance
EPlayObjectEffect naming sfx_tollbooth_brk. The effect's AudioFX_DEFAULT points
to an audioevent collection, DESCRIPTION EVENT and SMOKABLE, with three
STITCH_LEVEL_0 entries, full authored Volumes, AudioCullDist 30 and an identity
AudioQuadratic. The normal physical tollbooth profile independently retains
400 kg mass, 15000 N s breakaway and NO_CAR_EFFECT. Installed contact regression
reports positive callbacks from both endpoints; those inputs were not retuned.

The CC0 dbalatoni13/nfsmw WorldConn.cpp World_OneShotEffect independently
processes AudioQuadratic, AudioCullDist and ChooseAudioAttributes, then creates
Sound::AudioEvent even if the visual emitter is absent. The matched PC image's
effect callbacks and wrapper layout were previously inspected for prop particle
and collision audio work; executable identity is recorded in prop-lifetime.md.

The rewrite previously queued ObjectEffect particles without any audio request.
Its collision link reader alone does not cover standalone audioevent effects.
Implementation follows the spec with an independent world one-shot queue and
the existing authored stitch decoder, playback module and spatial mixer.
Installed tests exercise a real tollbooth placement and its sequence through
that queue to headless PCM, with missing-effect and inaudible controls. This is
offline pipeline evidence; no live original-game listening comparison is claimed.

Stream sweeteners: the CC0 dbalatoni13/nfsmw `SFXObj_Collision.cpp` collision
object walks `StreamSweetner` from the last record to the first, keeping the
last one whose threshold the intensity reaches (the first in list order), when
the event is described `EVENT` or matches its car gate, and sends a moment-stream
event at the contact point unless world data is streaming. An installed census
of all 131 `audioimpact` collections found sweeteners on six car/wall impacts
and two `EVENT`+`SMOKABLE` sounds, one of them the tollbooth break (the
`tollbooth` moment, threshold 0). The record layout was read from those installed
values. Installed tests decode and play the tollbooth moment through replay PCM;
no live listening comparison is claimed. The retrigger rule (two seconds, with
`tollbooth` and `window` exempt) and the single shared moment stream follow the
same reference's `SFXObj_MomentStrm.cpp`; a read-only look at the PC 1.3
executable's `ShouldStreamPlay` found the same two exempt keys. The description
bit names (primary target, `TWO_CAR`, `EVENT`) come from the reference's
`SoundCollision.hpp/.cpp`; the `EMomentStrm` event fields from its generated
event header. A private passive capture of the original game (no game code or
data retained) confirmed the behaviour: hard player car crashes streamed
`car2car` (twice per crash, once per car's event), a booth chain restarted
`tollbooth` on each booth, and the log pile breaker's sequence streamed
`logs_drop`.

Shared moment stream: admission, commit, hold/release and the per-frame queue
follow the reference's `SFXObj_MomentStrm` (`ShouldStreamPlay`,
`CommitStreamReq`, `ReceiveMoment`, `UpdateParams`, the marker-to-moment table
and the 20 m queue radius); `CARSFX_Rain` and the breaker receiver show thunder
and the starting sting use the same stream. Marker positions reuse the existing
`TrackPositionMarkers` reader. The capture showed the arbitration: the starting
sting refused `car2car` requests, `logs_drop` replaced the sting, a gate moment
was queued near its marker (distance-checked requests), replaced a playing
`tollbooth` crash, and `unpause` released it without a new request. Installed
tests compare the installed priorities with those observations. The race-status
gate and a second player's queue are not modelled.

Moments without a place, and the engine moments (2026-12-16): the same reference's `CommitStreamReq` marks a request
within one metre of the origin, and `UpdateParams` then copies the first player's car position every frame and skips
the 120 m test. The PC 1.3 binary (SHA-256 80774c2e…) has the same copy and the same skipped test at `0x004F0CF0`.
Its camera shots, thunder, starting sting and engine moments all send the zero vector. The engine moments are in the
engine controller's update at `0x004BC420`, with one latch for both states, and the totalled one in its handler at
`0x004B3BD0`, which sends the car's place. Static reading only: no run of the original was compared. The reference
also makes `car2car` and `collision` follow the other car of the crash.

Moving impacts (2026-12-16). In the same CC0 reference, `SoundCollision`
checks both sides for the camera's primary target. `ReceiveMoment` retains
the body handle for these two keys. `UpdateParams` refreshes the position
when the body is available before testing range. The PC 1.3 reference at
`0x004F0CF0` also handles the body after the player-position case. In one
modded career recording 66 `car2car` commits came in 36 groups. Thirty
were pairs with the same body handle within 10 ms. Two were immediately
superseded by `totalled`. For the other 28 pairs the second selected
sample matched the speaker recording better than the first in every case.
The game's exact variation sequence is still open. Closest-car identity in
the recording is inferred when there is one clear candidate near the hit.
Runtime playback uses the supplied contact identity directly.

For 23 matched impacts longer than a second with an unambiguous other
vehicle, compare the same take and recorded poses at 60 Hz with the source
fixed and moving. Estimate the cue in the speaker mix by projecting stereo
sample differences onto the take's sign pattern. Compare the resulting
200 ms envelopes by cosine similarity, independent of overall volume.
Moving the source improved 22 of 23 matches. The median rose from 0.786 to
0.983. In 14 cases only the fixed source crossed the 120 m limit. Across
these cases the last block above −50 dBFS RMS moved later by a median
1.02 s. These offline comparisons test the spatial model with a known
take. They do not establish overall mix levels or automatic take selection.

Final pursuit entrance (2026-12-16). One player-recorded PC 1.3 career session
(modded executable SHA-256 bde12bdd…) recorded a zero-position commit of
`fly_in_camera` 0.17 ms before the race clock started. The intro request
0.492 s earlier had no scene. The stream sample at byte 3,529,728 was the
only one committed at that transition. The PC 1.3 reference (80774c2e…)
also posts this key from the Challenge cinematic camera branch at
`0x00604A50`. The two installs' NIS audio banks, index and mixer map match.
This identifies the sound edge independently of the visible camera.
An installed headless test checks one such post on the first successful
chase step. The two-second stereo signature matched the recorded cue
72.5 ms after the commit. This lag includes the audio output path.

## Pursuit openings, engine failures and the camera

The installed pre-race exit for pursuit challenges requests the same Challenge camera
as the final pursuit. Checked the inherited handler on 35 Challenge Series entries and
the finale. PC 00604A50 and 00604B29 request the fly-in cue. At 004BC610–004BC682
the engine-failure sound has a zero position, while the wreck has a world point.

The shutter at 004EBE9A and 004EC106 reads slot zero of the common SFX object. The
installed mixer maps agree on a base of −900 and preset of −288 hundredths of a dB.
At 007181DE the pursuit radio uses the float at 008A0298 to convert speed before
testing the first report threshold. This applies only to the spoken speed report.
