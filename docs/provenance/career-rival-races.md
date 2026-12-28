# Provenance: the rival's races over the game

For [career-rival-races.md](../specs/career-rival-races.md). The rules were read in `speed.exe` 1.3 (Ghidra, read only): the
page's argument (2 between races, 3 at a start point), the count of races left after the photo, and the answers to Accept
and Back. Object names, layouts and pictures were checked in the installed `GLOBAL/InGameB.bun` with `nfsmw dump-screen`;
a real-install test opens the page in both places. It has not been compared with a picture of the running original.

The original PC photo handler compares the number of uncredited rival events with one for the first rival and
zero for the others. A completed career replay on a modified PC installation opened the rival page after each of
the five duel photos, including the last. The stock executable's decision supplies the rule. The replay is a
cross-check for the zero remaining case only.
