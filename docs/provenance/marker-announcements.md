# Marker announcements

For [story flow](../specs/story-flow-2.md) section 4.6. PC Black Edition.

The marker screen constructor at 007B9A80 asks 00576470 about three groups after preparing
its cards. The reads are the career NEW byte at stride eight, compared with -1. Mapped the
addresses to the existing shop table in [garage part order](../specs/garage-part-order.md).
The separate car path in 007B3C00 walks valid car records and checks the frontend unlock
rank against the current stage. It checks equality. A previously unlocked car alone does
not cause a new announcement.

The installed SafeHouseMarkers package routes each notification to a category image and a
new-item badge. Verified the four message targets against the package, including the distinction
between performance and exterior parts. This is a presentation check and grants no inventory.

The part lock check at 007A4E50 reaches 0058A8D0. Both 0058A020 and 0058A570 use
005768A0 to map the part slot. Slots 76 and 78 share case 00576902, which selects
entity 23. The separate category mark uses 24. Verified against the PC executable.

The backroom section counter at 007B0E00 uses 007A58D0 and 007A57A0. The section
for exterior parts also counts marker 13, the gauge marker. It is still spent in
the Visual section, which includes it in the shopping cart summary.
