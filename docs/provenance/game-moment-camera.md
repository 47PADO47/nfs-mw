# Game Moment Camera

- **Spec:** [game moment camera](../specs/game-moment-camera.md); the breaker's cut is
  [pursuit breaker moment](pursuit-breaker-moment.md).
- **Sources:** private `speed.exe` 1.3 inspection (Ghidra) with the installed PC symbol map; the CC0 `dbalatoni13/nfsmw`
  reconstruction for names (`GOJumpCams`, `FEDatabase` gameplay settings `JumpCam`, `CameraAI`, `CameraAnchor`,
  `CameraParams`, `IPursuit`, `aud_moment_strm` keys, `eTrackPathZoneType`). No original code is included.
- **Addresses read in `speed.exe`:**
  - The option: the profile byte at `+0x47` of the user profile, toggled by `GOJumpCams::Act` `0x510090` and drawn by
    `GOJumpCams::Draw` `0x51C2A0`. It is read by the getter `0x469E30` (no in split screen and online) and directly by
    the breaker gate `0x640F00`.
  - The director: `SelectAction` `0x479900`, `Update` `0x479DE0`, `SetAction` `0x4797F0`, `TotaledStart` `0x479D80`,
    `MaybeDoTotaledCam` `0x479F20` (not gated).
  - The pursuit shot: `MaybeDoPursuitCam` `0x471BF0` from `AIPursuit` when it takes its target (`0x423DF0`), the clock
    `0x469EC0`, and `TrackCopCameraMover` (`Init` `0x475350`, `FindPursuitVehiclePosition` `0x475170`, `Update` `0x47E190`).
  - The jump shot: `EPlayerAirborne` posted by `PVehicle::OnTaskSimulate` `0x686060` and handled at `0x63A7F0`; the jump
    camera `0x479F80`; the prediction `0x471CD0` with `AerodynamicDownforce` `0x66BAE0`.
  - The crash shot: `CDActionDrive::Update` `0x472740` (the roadblock test, the speedbreaker flag, the wheels-on-ground
    flag).
  - The car camera: `TrackCarCameraMover` (constructor `0x47AA20`, `Init` `0x4745E0`, `Update` `0x47DE30`).
  - The slow motion: `CDActionDrive::SetSpecial` `0x481200` and the camera's simulation time multiplier (`+0xCC`,
    clamped by `0x6EA150`).
- **Implementation:** 2026-11-06, from the spec: `settings/game_moments.rs`, the Gameplay rows, `scenes/world/moment_cams*`.
- **Checked:** unit tests of the rules, the jump prediction, both cameras and the director; an installed test plays the
  pursuit shot beside the gas station's cops.

## Playback follow-up

PC 1.3, controlled single-player runs. Recorded the world ticks, car pose, camera samples, action timers
and sound events at takeoff and through the return. For the roadblock, supplied the hit flag on a moving
car. For the police shot, supplied a pursuit request and a visible target. The two seconds of camera movement
held the car and world clock still after the first tick. Checked the cop mover's lifetime flag (0x475350,
0x4750F0, 0x6EF150) separately from the lens multiplier. The roadblock and jump advanced at one fifth.
Their lens angles matched the distance to the look point to within two angle units at sampled frames.
All three returns began around 8516 units against a normal 14196. Reviewed the drive transition (0x484D02,
0x472B6E). Using the existing follow filter for the recovery is an approximation.
In a controlled takeoff after repositioning the player, the rewrite used the previous render pose
with the new body's velocity. Sampling the live pose avoids placing the camera at the old location.
World integration review also found that the NIS freeze bypasses the normal simulation update, including
the check for an interrupted lens. At an oblique takeoff the original predicted
a vertical acceleration of about -27.2 m/s² at 37.7 m/s, consistent with the velocity magnitude. In a
similar launch the rewrite fed around 21 m/s of longitudinal speed and predicted about -19.5 m/s².
After correction the installed takeoff lasted 189 frames at 60 Hz against 193–194 in the controlled PC runs.
The takeover check before the freeze is a rewrite integration decision.

## Drag wreck follow-up

Rechecked the PC target test (0x479F20), the two-second car request (0x479D80), selection and update
(0x479900, 0x479DE0) and the tracking mover (0x47DE30). The ordinary jump-camera option does not gate
the destroyed car request. In two observed losses, the simulation multiplier stayed at 0.20 for the shot
and then rose from 0.25, reaching about 0.61 at three real seconds. The car remained in motion. Only the
local wreck path uses this camera here. No new camera or animation assets are required.

A 4K run with a scripted player and traffic on a drag strip showed the empty free-roam gauges during
the tracking shot. The original captured taxi impacts have no driving instruments in this interval.
The director requested hiding correctly, but the world returned no state and the viewer supplied
idle instruments. Explicit hidden telemetry is an integration rule for the remake.

## Screen and sound follow-up

- **Date:** 2026-12-26. PC 1.3 executable, read for behaviour: the moment gate (0x471BF0), the pursuit moment (0x469EC0),
  its camera (0x479DE0), the return from a shot (0x484D02), the vignette target (0x74C000) and the picture brightness
  (0x74BC20). Written into the spec before the change.
- **Measured** in two hidden runs of the original with per-frame logs of the camera mode, the slow motion flag, the
  vignette and the brightness: one with a roadblock, a police and a jump shot, one with a chase that began by itself in a
  race. The slow motion flag held for 2 s after every return, the vignette rose in 1.1 to 1.4 s, the flash began 0.24 to
  0.25 s after the return and lasted 0.2 s. In the chase the pulse, the slow motion and the shot's clock began on one frame.
- The original asks for a radial blur with the pursuit look, but none of its shaders draw it. The rewrite dropped its own.
- Checked for the cop choice (0x475170): it reads the vehicle's in-pursuit flag and its time since it saw the target. Sending
  a cop away (0x423370) turns its lights off and changes its goal, and leaves that flag (0x4322C0, 0x4322D0) alone. A filmed
  chase in the rewrite, started by a patrol the heat level did not want, had returned from the cut without a shot.
