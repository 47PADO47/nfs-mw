# World texture scrolling provenance

- The installed PC track supplies texture metadata and the campus fountain
  mesh-to-texture relationship. No game data is distributed here.
- The PC retail executable's texture setup and scrolling helpers establish
  signed field interpretation, fixed-point divisors and time behavior.
- [dbalatoni13/nfsmw](https://github.com/dbalatoni13/nfsmw), CC0-1.0,
  `Ecstasy/Texture.hpp` and `Texture.cpp`, independently describe the record
  and scrolling modes. No game code is copied.
- An inventory of the PC track and the global packs found the waterfall on
  the terrain group in D56 spanning map coordinates (3573, 1067) to
  (3588, 1094). All 85 groups referencing a scrolling or frame-animated
  texture in this inventory used effect 0. The water sequence in Y0 has
  14 frames at 17 frames per second with the same scroll on every frame.
- The streaming rules are host implementation choices.
  The installed comparison in the world data tests checks the two loading
  paths against the same source records. No matched retail image is claimed.
- In a PC free-roam run facing this fountain, the texture setup at
  0x6C6B82 through 0x6C6C09 supplied both water offsets at 109 distinct
  times between 7.0 and 8.8 seconds. The signed speed and step conversions
  in 0x6BC660 and 0x6BC6A0 feed 0x4FD2C0. At 8.8 seconds the waterfall
  UV offset was (0, 0.25) and the cycling water's was (0.34375, -0.06875).
