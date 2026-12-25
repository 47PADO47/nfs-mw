# Provenance: settings kept per career

Reference: the original PC game, version 1.3. All statements are about its behaviour and its save files.

- The player options are part of the profile: the 132-byte options block at file offset 0x5B41
  ([career-save](../formats/career-save.md)). The offsets of the named options were found from the option rows of the
  Gameplay and Player pages (each row reads and writes one byte) and checked against saves in which the player had
  changed the camera and the mirror.
- Defaults: the routine that resets a profile's options (0x0056D660). Units are imperial when the game's language number
  is 0 (English), metric for every other language. Two saves written right after a new career hold the same values.
- Starting a career in a profile that is already loaded does not reset the options.
- Values: camera 0 bumper, 1 hood, 2 close, 3 far, 4 super far, 5 drift, 6 pursuit; map modes 0 static, 1 rotate, 2 off;
  split time 0 on, 1 lap record, 2 best lap, 3 last lap, 4 off.
- Taking over the units the player already uses is a choice of the remake; the original goes by the language alone.
- Keeping the values in a file of our own, and leaving existing careers on the general settings, are choices of the
  remake.
