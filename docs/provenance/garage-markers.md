# Garage markers

For [garage part order](../specs/garage-part-order.md), PC Black Edition.

At 007A6A40 the part status separates fitted and cart textures from the lock and NEW badge.
A lock uses 5079C8F8 and NEW uses 0280164F. The text chosen through 007B5EF0 lives under a
separate group (EBC3E6B7) with its own reveal (5079C8F8) and exit (033113AC). In the installed
packages the group begins transparent. Setting just its visibility leaves the text unreadable.
007A67F0 sets the category badge. The category package provides only the shared reveal.

The main customization screen visits the unlock records at 007C3920 through 00576410. Observed
the main screen entering again on each return from a section in a PC menu recording. The record
stride is eight bytes. The counter at offset two serves the shop and backroom, six serves My Cars.
On the fourth visit the corresponding NEW level clears and the counter starts over. The two
halves are independent.

007BC3C0 requests the ten rim brands after Stock and 007BC730 requests the eight vinyl groups.
007BB560 applies the omission rule in the backroom. For ordinary lists, 007BAD10 delegates to
007B60E0 and 007B6250. The entry stays locked if the search finds no unlocked part.
