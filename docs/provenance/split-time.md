# Provenance: Split Time

Reference: the original PC game, version 1.3, read from its executable **[exe]**.

- The points, the spacing per race type, the per-row times and the two conditions: the routine at `0x005689C0`.
- The texts, the scripts, the wait for another message and the test for Off: `0x0057AB10`. Values 0 to 3 of the option
  take the same path there.
- The option is byte `0x6C` of the profile's options block, 0 for a new profile (`0x0056D660`).
- Stopping the line when another race line starts, and taking the size of the difference in a race whose clock runs down,
  are choices of the remake.
