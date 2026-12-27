# Speaker and spatial output [decision]

This is an optional presentation of the existing [voice and wet mix](car-audio-output.md).
It specifies a new speaker layout policy. It makes no claim to reproduce a console mixer.

## Choosing an output

In either Audio menu choose Output. The saved setting is `mode` in the
`[audio_output]` table. Missing or invalid values select `automatic`.

| Choice | Windows behaviour |
| --- | --- |
| Automatic | Follow Windows spatial sound if enabled. Otherwise use the configured speaker layout. When a receiver omits the physical-speaker property, retain half the centre power in the front pair to protect dialogue. |
| Stereo | Keep the stereo mix and silence extra channels. Use this for a stereo TV advertised as surround. |
| Surround | Keep the configured 5.1 or 7.1 channels discrete. Fall back to stereo for headphones, conflicting physical layouts and unknown formats. |
| Windows Spatial | Ask the active Windows spatial provider for a bed and moving objects. Fall back to configured speakers, then stereo. |

Spatial sound configuration belongs to Windows. The game neither selects an encoder
nor installs a provider. The provider can render to compatible home cinema equipment
or headphones. The option requests spatial processing and does not guarantee a
particular output codec. Other platforms keep Kira's CPAL stereo output.

Start at low volume. In Speaker Test, left and right step through the currently
available channels and play a half-second tone on the named speaker. The test
respects master volume. The subwoofer gets 60 Hz. Other channels get 480 Hz.
This tests logical channels before receiver processing, including any bass management.

## Routing

| Source | Destination |
| --- | --- |
| Player motor, shifts, turbo and tyres | Front pair |
| Traffic, rivals, sirens, impacts and rotor | Actual full-circle bearing after the authored distance and filter controls |
| Menu, HUD and stereo music | Front pair |
| Speech and police radio | Centre |
| Rain and processed reflections | Front and surround pairs. Uncovered rain and tunnel or overpass reflections can use height |
| Six-channel scenes | Left, centre, right, surrounds and LFE routed by role |
| Films | The [movie choice](../formats/video.md) can supply discrete 5.1. The PC track stays current for fallback |

Use Windows order FL FR FC LFE BL BR then SL SR. On 5.1 the last pair can
be named side or back. On 7.1 put 5.1 surrounds on the side pair.
Do not synthesize an LFE copy from full-range game effects.

The angular ring uses 0°, ±30° and ±110° for 5.1, and 0°, ±30°, ±90°
and ±150° for 7.1. Adjacent cosine and sine weights have unit squared sum.
Interpolate direction over 128 frames and normalize throughout. A stereo
point recording keeps its side component on an orthogonal vector.
The PC voice gain and wet ramps still take 16 samples.

## Signal path

One renderer produces all channels on the same thread. Stereo uses
`Renderer::process` directly. For a wide device, each internal block owns
scratch lanes for the active group and the main mix. Filtered voices divert
dry samples there instead of leaving a second stereo copy. Other sounds
keep their stereo signal. A child track effect replaces its stereo sum with
unity only during the wide render. Kira applies its volume and pause envelopes
to that unity signal. The parent effect consumes it as a per-sample gain
for the whole group and returns silence. Apply the same technique around
master volume after adding the single wet return. No envelope is estimated
from a game frame. All scratch storage is outside the voice loop.

The Windows device worker uses shared WASAPI or an event-driven
[spatial object stream](https://learn.microsoft.com/en-us/windows/win32/coreaudio/render-spatial-sound-using-spatial-audio-objects).
The latter supports a 7.1 bed, four optional height channels and up to eight
moving objects. New sounds start on the bed while the worker ranks them for
the next update. Prefer rotor, visible lightning, sirens, vehicles and other
point sounds in that order. Peak level breaks ties, with 20% preference for
a continuing object. Losing an object returns the source to the bed in the
same update. Positions use right, up and back as positive axes. Use actual
rotor elevation and the cloud endpoint of a known strike. Timer-only thunder
has no invented elevation.

The worker checks the default device, bounds waits for audio progress,
and retries after endpoint loss. Keep advancing the graph in silence between
unsuccessful opens. Changing rates notifies the same renderer and resets
the wet processor for reconfiguration. A hardware interruption can still be
audible. The game loop never waits for a device to return.

## Verification

The `audio::multichannel` tests compare stereo samples, exercise all 65,536
bearings, switch layouts, move sources through front and rear, exhaust
object slots and render a synthetic chase. A separate ignored test renders
installed chase banks and a tunnel patch into memory. The two ignored device
probes submit zeros only. Listener checks are still needed for localization,
balance, room acoustics and the actual receiver display.
