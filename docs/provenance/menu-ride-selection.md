# Front-end ride selection

27 December 2026. [Menu looks](../specs/menu-backdrop-looks.md), [My Cars](../specs/garage-game-ui.md#my-cars).
PC Black Edition 1.3, SHA-256 `80774c2e5d619b4f120b48d4462896fd504c263399d203a238769cffde1d253c`,
read with Ghidra (proprietary). Cross-checked against the CC0 [dbalatoni13/nfsmw](https://github.com/dbalatoni13/nfsmw)
reference, Frontend database and Safehouse screens. No implementation copied.

- VehicleDB, FEDatabase: 0x590D40 seeds the special ride with the career-start preset. 0x5A3B60 and 0x5996B0
  distinguish career and quick-race sources. A no-alias PC capture shows the liveried BMW at Main and Start Career.
  Standalone Free Roam and missing mod vehicles are host choices.
- MyCarsManager: 0x7B9740 disables the garage car after rebuilding the list. 0x7B3680 leaves it disabled for
  the invalid Add handle and cancels an outstanding player load when leaving a saved car for Add.
- UIQRCarSelect: 0x7C2780, 0x7B4E20 and 0x7AE350 distinguish the stock selector from an Add tile.
  The selector can display a car without writing a quick-race pick in customization mode.
- PC 0x7C2780 selects Stock for the special quick-play handle, the career-start handle or a missing
  record, and in customization mode. 0x7BF7B0 walks the stable and sorts filter 1 with the same comparison
  as the lot. 0x7B4E20 uses the head on a miss (PC code, distinct from the unfinished reference loop).
  See [car lot order](career-flow.md) for the comparison and its installed data check.
- PC 0x7ADA50 takes the empty-list path through loader cancellation and the same render gate as
  0x7A1FD0. The selector still presents its room. 0x7BE7D0 invokes the manager list rebuild on entry.
- PC 0x57FB50 looks up the default vehicle reference in the frontend defaults and takes the first
  matching stable record. 0x58FEA0 initializes eleven race modes, 0x58FF30 replaces a deleted handle.
  0x5ACB70 loads eleven player handles at file offset 0xF466, confirmed against two profile files.
  In one original PC run the Circuit selection was the twentieth custom slot, a Carrera GT.
- Two no-alias runs of the same PC executable. My Cars first showed the empty room, then the
  Lexus IS 300 (1/32), then the empty room after Back. A separate Circuit run showed the career-start
  BMW behind Quick Race, mode selection and track selection, then Stock 1/32, Lexus IS 300.
- In a separate PC run with a saved Fiat Punto the initial main menu showed the career-start BMW.
  After Resume Career, free roam and Jump to Safe House, Back returned to the career menu and
  a second Back to Main. Both kept the Punto. Consistent with 0x532890 and 0x544E50, where
  the career screen refreshes the database ride and the main menu makes no such request.

## Car name objects

28 December 2026, same PC build. Header refresh (0x7ADA50) hides the car name and shadow before
setting the logo pictures. The package lookup and hide operations (0x524850, 0x5B8550, 0x514C70)
act on an object. There is no test of its English text. In a no-alias Custom Race capture the Lexus
header shows only the pictures and the counter. In two live car lot dumps both strings named
0xD6D32016 (GUIDs 0xE283B and 0xF04B1) have bit 0 set and neither draws. In the host only the
first was hidden. Handle both copies as part of the header, as My Cars already did.

## Custom menu icons

28 December 2026. Inspected the named texture inventory and alpha coverage from the same unmodified
PC install using the menu asset reader. The Online lookup 0x20563D30 missed. A different picture,
MAIN_ICON_GO_ONLINE (0x771849A5), is a network socket. The standard PC menu does not offer
the host Online entry. The stock Options pictures are 64 px squares. The main Options picture
(0x3058FE37) shows two complete gears. The Controls picture
(0xA04A7B26) has a pair of gears behind a ring. VISUAL_PART_HUDS (0x028F88BC) supplies a gauge.
The Top 15 picture (0x2C14AC23) has a fixed number in a small window between the arrow and
the car. Its two digits fit inside columns 19 to 43 and rows 23 to 45 in the stock picture.
A higher-resolution replacement tested with the same menu preserves the layout at four times
the size. The host composes from the loaded images at runtime. No textures are included here.
