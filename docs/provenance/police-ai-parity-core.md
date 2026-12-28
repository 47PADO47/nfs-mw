# Police integration correction provenance

## Vehicle timing and helicopter sight

The PC vehicle constructors at `0x43b1c0` and `0x43b340` establish the shared
fixed task. The scheduler at `0x6ecd90` and target observer at `0x419c30`
were exercised with synthetic normal, slowed and mixed steps. The pursuit
update at `0x443ba0` groups the helicopter wait with the spawn and roadblock
timers. The helicopter update at `0x42adb0` invokes the pursuit vehicle
update at `0x42ac90`. Isolated runs of its sight path with synthetic ray
answers confirmed the quarter-second remainder and signed observation age.
The minimap at `0x579e00` reads that age through `0x432410` and includes
equality at 0.25 s. See the [visibility](../specs/ai-pursuit-visibility-clocks.md),
[cone](../specs/hud-cop-blips.md) and [flight](../specs/ai-helicopter.md)
specifications. These checks cover individual rules. They do not measure
vehicle spawn phase or an entire chase.

## Engagement and roadblocks

The PC pursuit branches at `0x44423a` and `0x444319` were exercised with
synthetic support, cooldown and hiding flags. The support branch separates
the engagement mark from the backup count. The hiding branch skips the
roadblock query and its arrest-distance result. The query at `0x42bd00`
also owns the marker and recruitment checks. These behaviors are recorded
in the [map](../specs/hud-cop-blips.md) and
[roadblock](../specs/ai-pursuit-roadblocks.md) specifications.

## Driver feedback

Two stock PC recordings at 60 Hz provided 15,169 and 21,494 uninterrupted
six-sample ground pursuit windows with forward travel and actual and
requested speeds of at least 20 m/s. Replaying the documented
[pedal controller](../specs/ai-driver-control-pid.md) with the current
speed gave mean absolute pedal errors of 0.0037 and 0.0020. Substituting
the previous speed gave 0.1131 and 0.0859. The measurements constrain the
pedals. Using the same body view for steering follows the existing shared
driver update and was not measured independently.

The PC road action reads the same vehicle speed as the pedal controller
(`0x42a0b0`) at entry (`0x42f0a6`) and on update (`0x428c9d`).
The vehicle writes signed velocity length at `0x669230`. The table input
selection at `0x428cdd` precedes the acceleration lookup at `0x428d0b`.
See [driver speed](../specs/ai-driver-speed-skill.md) section 4.

## Earlier integration work

Spec: [police-ai-parity-core](../specs/police-ai-parity-core.md), written before
implementation. Date: 2026-10-23.

Sources are the existing behavior specifications and their recorded original
sources: `ai-pursuit`, `ai-pursuit-formations`, `ai-pursuit-heat`, `ai-helicopter`,
and `cop-siren-audio`. The CC0 reconstruction is credited in NOTICE. No original
code is translated or copied. Height-sheet normal conversion is ordinary plane
geometry over the already documented format, not an extracted asset.

The PC task registration wrapper, constructor and runner were read through Ghidra
after confirming executable identity. The runner confirms fractional update
rates, fixed elapsed delta divided by rate and the variable elapsed-time bank.
It contradicts the unsolved reconstruction's variable-task argument. Private
native evidence remains outside this repository; no decompiled text is included.

The same identity-checked PC executable's cop-manager constructor at
`0x0043c8b0` initializes maximum cars, platform car budget and maximum active
cars to eight; both helicopter limits to one; and the patrol-limit field to
two. Its clamp and development overrides corroborate the reconstruction's
starting limits. This does not prove that a modded executable retains them.

Validation is recorded in the implementation's final report. Synthetic and
installed-data checks do not establish original-game gameplay or listening
parity. Existing uncertain thresholds and helicopter side steering are not made
verified by these adapter corrections. The fixed-timeline replacement for
presentation scheduling remains an intentional deterministic-host difference.
