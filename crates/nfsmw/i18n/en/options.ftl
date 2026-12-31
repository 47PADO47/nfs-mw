### options
### The rows of the option screens the original has no label for (`frontend/options*.rs`, `input_options.rs`,
### `hd_options.rs`, `mod_options.rs`), and the values several rows share. On, Off and Auto are the original's own labels.
### The Video page's rows are in `options-graphics.ftl`.

## Values several rows share

options-off = Off
options-auto = Auto
# What Auto takes on this PC, such as "Auto (DLSS)".
options-auto-picked = Auto ({ $choice })
options-movie-surround = Movie Surround
options-movie-automatic = Automatic
options-about-movie-surround = Play imported Xbox movies in 5.1 when Windows is set to surround. Choose Off for PC stereo if dialogue sounds faint.
options-low = Low
options-medium = Medium
options-high = High
options-ultra = Ultra
# The graphics preset for a weak PC.
options-preset-performance = Performance
options-maximum = Maximum
options-balanced = Balanced
options-standard = Standard
options-custom = Custom
options-original = Original
options-original-pc = Original PC
options-enhanced = Enhanced
options-remastered = Remastered
# A row whose setting the running renderer cannot do.
options-unavailable = Unavailable

## Section titles
# The title of a group of rows on an option page, centred between the rows (`frontend/options_sections.rs`). The first group of a
# page has no title. Experimental rows are the rewrite's own additions that are off by default or still being tuned.
options-section-experimental = Experimental
# The sections of the Video page and the Advanced Graphics page.
options-section-upscaling = Upscaling
options-section-ray-tracing = Ray Tracing
options-section-more = More
options-section-picture = Picture
options-section-effects = Effects
options-section-display = Display
options-section-extras = Extras
# The rider rows of the Gameplay page (the gear, the riding styles, the fingers on the levers): RIDE 6's bikes and riders.
options-section-ride6 = RIDE 6

## Audio

# The speech volume row: the police dispatch's radio lines (the setting `speech_volume`).
options-police-dispatch-volume = Police Dispatch

## Gameplay

options-hud-layout = HUD placement
options-show-hud = Show HUD
options-hud-layout-centered = Centered
options-hud-style = Interface style
# The third-party CustomHUD plugin's gauge skin (`custom_hud_skin`): drawn when the install has the plugin.
options-custom-hud-skin = Gauge pack
options-hud-theme = HUD theme
options-nitrous-variant = Nitrous variant
options-nitrous-variant-original = Original
options-tire-smoke-variant = Tire smoke variant
options-tire-smoke-variant-original = Original
# The collision sparks of the Original PC spark style, and the line sparks of the Restored (Experimental) style. The restored
# variant is the sparks only: the wind contrail and the speed streaks have no variant.
options-collision-spark-variant = Collision spark variant (Original PC)
options-collision-spark-variant-original = Original
options-xenon-spark-variant = Restored spark variant (sparks only)
options-xenon-spark-variant-original = Original
# The wind of the speed: the game's own is the 2005 wind module; a mod may add loops that play with the car's speed.
options-wind-variant = Wind variant
options-wind-variant-original = Original
# The trees of the world: the game's own are the models of the 2005 game; a mod may replace their models and textures.
options-trees-variant = Trees
options-trees-variant-original = Original
# The colour grading of the finished picture: the game has none of its own, so the one value is Off; a mod adds looks. This row is on the
# Video page.
options-grading-variant = Color Grading
options-grading-variant-original = Off
options-traffic-lights = Traffic Lights
options-turn-signals = Indicators
options-rider-gear = Rider Gear
# One riding style per class of bike (RIDE 6's riding style page pictures road, motard and off-road bikes), and the fingers on the levers.
options-riding-style-road = Riding Style: Road
options-riding-style-motard = Riding Style: Motard
options-riding-style-offroad = Riding Style: Offroad
options-brake-fingers = Brake Fingers
options-clutch-fingers = Clutch Fingers
options-riding-style-balanced = Balanced
options-riding-style-shoulders-out = Shoulders Out
options-riding-style-old-school = Old School
options-cop-health-bars = Cop Health Bars
# Steer a car or a bike while it is in the air (stick or keys to pitch and roll, Q and E or the other stick to spin, the mouse); off by default.
options-air-control = Air Control
# The kinds of moment the Game Moment Camera plays (the row itself is the game's own label).
options-game-moment-breakers = Moments: Pursuit Breakers
options-game-moment-pursuit = Moments: Pursuit Start
options-game-moment-jumps = Moments: Jumps
options-game-moment-crashes = Moments: Roadblock Crashes
# The row that picks the game's language; each language is listed by its own name (`languages.ftl`).
options-language = Language

## Player

options-camera-chase = Chase
options-camera-dynamic-fov = Dynamic FOV
options-camera-drift = Drift
options-camera-pursuit = Pursuit

## Controls

options-deadzone-mode = Deadzone Mode
options-deadzone-rescaled = Rescaled
options-deadzone-cutoff = Cutoff
options-steering-deadzone = Steering Deadzone
options-camera-deadzone = Camera Deadzone
options-trigger-deadzone = Trigger Deadzone
options-steering-sensitivity = Steering Sensitivity
options-camera-sensitivity = Camera Sensitivity
options-mouse-sensitivity = Mouse Sensitivity
options-invert-camera-y = Invert Camera Y

## Discord

options-discord-presence = Discord Rich Presence
options-discord-time-played = Show Time Played
options-discord-join = Let Friends Join

## Mods page

# The UI theme row, and what it shows while no mod theme is chosen.
options-mods-ui-theme = UI theme
options-mods-built-in-style = Built-in style
# What a mod's button row shows where a toggle shows its value.
options-mods-press = Press
# A mod's switch when the next start changes what this run did. $id is the mod's id.
options-mods-restart-to-unload = { $id } (restart to unload)
options-mods-restart-to-load = { $id } (restart to load)
# A mod that is on, but that the game left out. $reason says why.
options-mods-left-out = { $id } ({ $reason })


options-game-music-volume = Game Music Volume

## Custom Race

# Our own rows below the original's: the time of day and the weather of the one race.
options-time-trial = Time Trial
options-time-trial-help = Race alone at noon in clear weather. Beat your best time for this car and lap count.
options-ghost = Ghost
options-ghost-best = Personal Best
options-ghost-car = Best With This Car
options-ghost-last = Last Run
options-ghost-help = Personal Best and Last Run include all cars. Off hides the ghost and keeps personal best splits.
options-race-time = Time of Day
options-race-weather = Weather
# Of either row: as the world has it.
options-race-sky-default = Default
options-race-time-dawn = Dawn
options-race-time-day = Day
options-race-time-noon = Noon
options-race-time-sunset = Sunset
options-race-time-night = Night
options-race-weather-clear = Clear
options-race-weather-cloudy = Cloudy
options-race-weather-overcast = Overcast
options-race-weather-light-rain = Light Rain
options-race-weather-heavy-rain = Heavy Rain
options-race-weather-storm = Storm
options-race-weather-fog = Fog
options-race-weather-after-rain = After the Rain
options-race-weather-windy = Windy

## Startup and saving

options-boot-to-menu = Boot to main menu
options-ug2-bonus = Underground 2 Bonus
options-autosave = Autosave
options-autosave-save-failed = Could not save the Autosave setting. Your previous setting is still active.

# The Free Roam world row of the Gameplay options (docs/specs/second-world.md).
options-world = Free Roam World
options-world-city = Rockport
# The marks the tyres leave, the splashes of the rain on the road and how the rain wets the road: the game's own look is
# "Original"; a mod may add values.
options-skid-marks-variant = Skid marks variant
options-skid-marks-variant-original = Original
options-rain-splash-variant = Rain splash variant
options-rain-splash-variant-original = Original
options-wet-road-variant = Wet road variant
options-wet-road-variant-original = Original
options-layout-wide = Wide
options-split-layout = Split-screen layout
options-accent = Accent color
options-accent-amber = Amber
options-accent-gold = Gold
options-section-map = Map
options-section-driving = Driving
options-section-accessibility = Accessibility

options-audio-output = Output
options-output-automatic = Automatic
options-output-stereo = Stereo
options-output-surround = Surround
options-output-spatial = Windows Spatial
options-about-audio-output = Automatic follows Windows spatial sound and speaker setup. Surround uses discrete speakers. Stereo keeps all sound in the front pair.
options-speaker-test = Speaker Test
options-music-folder = Open Music Folder
options-choose-music = Link Music Folder
options-forget-music = Unlink Music Folder
options-choose = Choose
options-unlink = Unlink
options-use-folder = Use This Folder
options-parent-folder = Go Up
options-folder-wait = Reading Folders
options-folder-error = Folder Unavailable
options-folder-next = Next Page
options-folder-prev = Previous Page
options-drives = Drives
options-folder-cancel = Cancel
options-about-music-folder = Drop MP3, Ogg, FLAC, WAV or SPS files here. Open EA Trax to see your songs.
options-about-choose-music = Choose another folder to include in My Music alongside your profile folder.
options-about-forget-music = Remove the extra folder from EA Trax. Your files and song settings stay intact.
options-about-speaker-test = Use left or right to hear a short tone on the named speaker. Start with low volume.
speaker-select = Select speaker
speaker-front-left = Front left
speaker-front-right = Front right
speaker-centre = Center
speaker-bass = Subwoofer
speaker-back-left = Rear left
speaker-back-right = Rear right
speaker-side-left = Side left
speaker-side-right = Side right
speaker-top-front-left = Top front left
speaker-top-front-right = Top front right
speaker-top-back-left = Top rear left
speaker-top-back-right = Top rear right
