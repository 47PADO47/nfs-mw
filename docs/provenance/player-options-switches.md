# Provenance: the Player, Gameplay and Audio switches

Reference: the original PC game, version 1.3, read from its executable **[exe]**. Labels are from the option rows.

- **Gauges, Race Information, Score, Leaderboard:** the HUD's routine that builds the mask of shown elements
  (`0x0057CA60`) clears the elements of a switch that is off. Gauges covers the speedometer and tachometer, the turbo
  gauge, the drag tachometer, the nitrous meter and the speedbreaker meter, not the map or the pursuit board.
- **Car Damage:** the test at `0x0068CD40`. Off, the damage steps of a hit are not raised, the damage level of a zone reads
  as 0 and the lamps read as whole. Impact effects and the physics of the crash do not look at the option. It applies to
  every car.
- **Interactive Music:** off, a pursuit does not start the pursuit music and the songs go on.
- **EA Trax:** off, the licensed songs do not play.
- All are on in a new profile (`0x0056D660`).
- **Over Bright** (the original's advanced video page) is not offered: it sets the strength of the original's own glow
  pass, and this renderer has its own bloom with its own controls.
