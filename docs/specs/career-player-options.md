# Settings kept per career

The original stores its player options in the profile, so every career has its own camera, transmission, units, map
modes and so on, and a new profile starts on fixed defaults whatever another profile uses. The remake has one set of
player settings in the config file. This spec lays the career's own values over that set.

## Which settings

Camera, Transmission, Rearview Mirror, Units, Free Roam Map Mode, Race Map Mode, Game Moment Camera (with the kinds the
remake adds to it), Gauges, Race Information, Split Time, Score, Leaderboard and Car Damage. Audio, controls, graphics and display settings stay general, and so do all settings the original
does not have.

## Defaults of a new career

| Setting | Value |
|---|---|
| Camera | Close |
| Transmission | Automatic |
| Rearview Mirror | On |
| Units | The units in use when the career is made. For a player who has set nothing yet: Imperial when the game is in English, else Metric |
| Free Roam Map Mode | Static |
| Race Map Mode | Rotate |
| Game Moment Camera | On |
| Gauges, Race Information, Split Time, Score, Leaderboard, Car Damage | On |

Evidence: [provenance](../provenance/career-player-options.md).

## The file

`<career folder>/<alias>/options.toml`, next to the profile file, in the form of the config file and with the same keys
(`camera_mode`, `transmission`, `rear_view_mirror`, `speed_units`, `free_roam_map_mode`, `race_map_mode`,
`[game_moments]`, `[player_options]`). Other keys in it do nothing.

- It is written when a career or alias is created, replacing a file a deleted career of the same name left.
- It is also written when a save of the original game is loaded and the remake has no copy of that career yet: the values
  then come from the options block of the save. The original's folder is never written, and nothing of the save reaches the general settings.
- A career that exists without the file is not given one. It uses the general settings, and changes made while playing it
  go to the config file as before.
- A file that is not valid TOML counts as missing and is left as it is. One bad value counts as missing by itself.
- Deleting the career deletes the file. A build that does not know the file leaves it alone: the profile list only looks
  for the profile file.

## While the career is played

The values are laid over the general settings from the frame the career starts to be played (`CareerHandle::is_active`)
and the general ones are put back in the frame it is left, so the main menu, quick races, the challenge series and free
roam outside a career use the general settings. Order of the sources: command line, environment, the career's file,
config file. A value set by the first two is neither changed nor stored.

Every change to one of these settings while the career is played goes to its file, whichever menu, key or console command
made it. None of them reaches the config file.
