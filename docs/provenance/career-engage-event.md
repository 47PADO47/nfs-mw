# Road event dialog on PC

The PC 1.3 interaction handler at 0x569050 selects between a rival and a normal event.
The latter goes through 0x624810 and 0x5257F0. The constructor at 0x597DB0 populates
the installed package from race parameters, the player's node record and unit settings.
The button handler at 0x56B470 distinguishes the two buttons and treats Back as decline.
The in-game observation used a stopped car at the sprint 15.2.1 marker. Interact showed
the event screen over the in-game background. The sprint icon, track map, one lap,
5.6 km, medium police probability, 1,500 in cash and empty record values were present.

Object names and button identifiers come from the installed package. The screen uses
the existing host race-sheet data and map loader. No package or artwork is included.
