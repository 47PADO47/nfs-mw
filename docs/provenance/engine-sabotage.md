# Engine sabotage: provenance

- Date: 2026-12-25.
- Spec: [engine sabotage](../specs/engine-sabotage.md).
- Reference: PC v1.3 executable, SHA-256 `80774c2e5d619b4f120b48d4462896fd504c263399d203a238769cffde1d253c`, read for
  behaviour only. The engine step at `006af740` holds the countdown and the swing; its two constants are read from the
  data section (`008933d4` = 0.5 and `008abe6c` = 75.398, which is `24 * pi`).
- `Game.Fade` (`00605500`) turns the fade screen on with its transition flag false, which is why `16.2.1` cuts to black.
- `EBailPursuit` (`0062ac30`) and `E911Call` (`0061ff30`) were read in the same executable for story-flow 2.4.
- Timing: recorded unattended runs of the original, from the trigger the player crosses to the fade and to the movie
  that follows. All runs of a race agree within 0.3 s.
- No decompiled code is included in this repository.
