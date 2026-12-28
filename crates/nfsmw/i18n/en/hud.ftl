### hud

## The race card's result line (hud/race_card.rs)

hud-result-won = You won
# $place is the place written as an ordinal (2nd, 3rd).
hud-result-placed = You finished { $place }
hud-result-lost = Race lost
hud-result-challenge-complete = Challenge complete
hud-result-challenge-failed = Challenge failed
# The points of a speed-trap race, a whole number.
hud-race-points = Speed { $points }

## The end-of-pursuit card (hud/pursuit_end.rs)

hud-pursuit-escaped = You escaped
hud-pursuit-busted = Busted
hud-pursuit-cops-wrecked = Cops wrecked: { $n }
# $time is the chase's length (01:15.50).
hud-pursuit-time = Time: { $time }

## The radio's cards (hud/radio.rs, hud/trax.rs): shown in capitals after the time or the album.

hud-radio-paused = Paused

## The entry prompts of the world (scenes/world/entry.rs)

hud-entry-auto-shop = Auto shop
hud-entry-safe-house = Safe house
hud-entry-car-lot = Car lot
hud-entry-race = Race
hud-entry-interior = Interior
hud-entry-go-in = Press Enter to go in
hud-entry-leave = Press Enter to leave
hud-entry-race-locked = Race locked
hud-entry-not-open = Not open yet

## The Remastered pursuit panel (ui/theme/remastered/pursuit): shown in capitals.

hud-pursuit-time-label = Pursuit time
hud-pursuit-called = Called
hud-pursuit-damaged = Damaged
hud-pursuit-wrecked = Wrecked
# The side of the meter where the player is getting away (the other side is the game's BUSTED).
hud-pursuit-escaping = Escaping

## The Custom HUD's telemetry cluster (ui/theme/custom/cluster): short labels, shown as written.

# The speed units beside the speed digits.
hud-cluster-kmh = KM/H
hud-cluster-mph = MPH
# The gear box: reverse and neutral (forward gears are their number).
hud-cluster-gear-reverse = R
hud-cluster-gear-neutral = N
# The advanced row. $rpm is whole rpm; $psi and $g are numbers with one decimal; $load is a whole percentage.
hud-cluster-rpm = { $rpm } rpm
hud-cluster-psi = { $psi } psi
hud-cluster-load = { $load }%
hud-cluster-lateral-g = { $g } g

## The Custom HUD's notifications (hud/notify/catalog.rs)

# An infraction new to the chase, in the game's own words
hud-notify-infraction = { $name }
# Under the newest one: how many different ones the chase has so far
hud-notify-infraction-count = Infractions: { $count }
hud-notify-roadblock = Roadblock reported
hud-notify-roadblock-detail = Dispatch has a roadblock up
hud-notify-helicopter = Helicopter tracking you
hud-notify-contact-lost = Visual contact lost
hud-notify-contact-lost-detail = Stay out of sight
hud-notify-busted = Busted
hud-notify-wrong-way = Wrong way
hud-notify-wrong-way-detail = Back to the start
# $lap is the lap just begun and $laps the laps of the race.
hud-notify-lap = Lap { $lap }/{ $laps }
hud-notify-near-miss = Near miss
# $speed is the speed in whole units, $unit the game's word for them (KM/H, MPH).
# $bounty is the milestone the bounty passed.
hud-notify-bounty = Bounty { $bounty }
hud-notify-tire = Tire punctured
hud-notify-heavy-damage = Heavy damage
hud-notify-vehicle-critical = Vehicle disabled

## The Custom map's route line (ui/theme/custom/map/cue.rs): the distance to the next turn, and to the end.

hud-map-distance-metres = { $n } m
hud-map-distance-feet = { $n } ft
hud-map-distance-miles = { $n } mi
hud-map-waypoint = WAYPOINT  { $distance }

## The Custom HUD's contextual layouts (ui/theme/custom: free_roam, race, pursuit, condition, words). Headings are
## shown in capitals.

# The caption while the player roams the city.
hud-mode-free-roam = Free roam

# What Interact does on the entry card, after the key that does it.
hud-entry-action-go-in = Go in
hud-entry-action-leave = Leave
# A message has just arrived on the phone, over the key that opens the inbox and what it does.
hud-letter = New message
hud-letter-read = Read
# The heading of a discovery chip for a place that is not a race.
hud-discovery-nearby = Nearby
# The free-roam extras line: $cash and $bounty are whole numbers with digit grouping, $distance a distance with its unit.
hud-extras-cash = ${ $cash }
hud-extras-bounty = Bounty { $bounty }
# Distances: $value is a number, already rounded.
hud-distance-m = { $value } m
hud-distance-km = { $value } km
hud-distance-ft = { $value } ft
hud-distance-mi = { $value } mi
hud-race-type-sprint = Sprint
hud-race-type-circuit = Circuit
hud-race-type-drag = Drag
hud-race-type-knockout = Lap knockout
hud-race-type-tollbooth = Tollbooth
hud-race-type-speed-trap = Speedtrap
hud-race-type-challenge = Challenge
hud-race-type-race = Race
# The gap to the nearest rival at the latest checkpoint both passed: $seconds is unsigned, two decimals. Never a sign:
# the word says the side.
hud-gap-ahead = { $seconds } s AHEAD
hud-gap-behind = { $seconds } s BEHIND
hud-gap-level = LEVEL
# The gap's size alone, on the rival's row of the leaderboard.
hud-gap-size = { $seconds } s
# The race strip's headings.
hud-strip-lap = Lap
hud-strip-final-lap = Final lap
# A checkpoint race's gate.
hud-strip-checkpoint = CP
hud-strip-remaining = To go
hud-strip-points = Speed
hud-strip-time = Time left
hud-strip-clock = Time
hud-strip-complete = Complete
# The race intro card.
hud-intro-laps = { $laps ->
    [one] { $laps } lap
   *[other] { $laps } laps
}
hud-intro-opponents = { $n ->
    [one] { $n } opponent
   *[other] { $n } opponents
}
# The pursuit panel's status, a word beside its icon.
hud-pursuit-status-active = Pursuit
hud-pursuit-status-search = Searching
hud-pursuit-status-cooldown = Cooldown
hud-pursuit-heat = Heat
# The bounty the chase has earned so far; $bounty is a whole number with digit grouping.
hud-pursuit-bounty-earned = +{ $bounty } bounty
hud-pursuit-bounty-total = Total { $bounty }
# Where the police last saw the player, $secs whole seconds ago.
hud-pursuit-last-seen = Last seen { $secs } s ago
# $cost is a whole number with digit grouping.
hud-pursuit-cost = Cost { $cost }
# The heading of the panel's count of the cops still to evade in this wave, as the original counts them; Damaged and Wrecked stand beside it.
hud-pursuit-to-evade = To evade
hud-pursuit-bounty-label = Bounty
# The heading of the time until the backup the police called is there, which stands right after it.
hud-pursuit-backup-label = Backup in
# In its place for a moment once the backup is there.
hud-pursuit-backup-arrived = Backup arrived
# Under the count of the milestones done, such as 1/4.
hud-pursuit-goals-done = Done
# A milestone the chase has just reached; its name stands beside it.
hud-pursuit-goal-reached = Reached
hud-pursuit-hiding = Hiding
hud-pursuit-escaped-card = Escaped
hud-pursuit-busted-card = Busted
# The small line of the card that shows the speed a camera measured.
hud-camera-title = Speed camera
# The count badge of a notice or a chip that repeats: $count is how many times it came.
hud-notify-count = ×{ $count }
# The feedback lane's bounty chip: $amount is the bounty gained, already written with the language's digit grouping.
hud-feedback-bounty-gain = +{ $amount }

## The Custom HUD's world markers (ui/theme/custom/markers/draw.rs)

# $gate is the next gate's number, $gates the gates of the race, $distance the distance to it (hud-marker-metres...).
hud-marker-gate = { $gate }/{ $gates }  { $distance }
# A race start, by its career event id (10.2.1).
hud-marker-race = Race { $event }
# Distances: $m whole metres, $km kilometres to a tenth, $ft whole feet, $mi miles to a tenth.
hud-marker-metres = { $m } m
hud-marker-kilometres = { $km } km
hud-marker-feet = { $ft } ft
hud-marker-miles = { $mi } mi

# Single-player Custom Race time trials
hud-trial-vs-last = vs. Last Run
hud-trial-vs-car = vs. Best With This Car
hud-trial-car-record = New Best With This Car
hud-trial-vs-best = vs. Personal Best
hud-trial-ahead = { $value } ahead
hud-trial-behind = { $value } behind
hud-trial-record = New Personal Best
hud-trial-unsaved = Time Not Saved
hud-trial-difference = { $delta } s
trial-track-best = Track Best
trial-car-best = This Car
