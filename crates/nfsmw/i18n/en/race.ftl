### race

## The banners over a race (scenes/world/race/flow.rs)

# A speed trap passed: $speed in whole km/h, $unit the game's word for it (KM/H).
race-banner-speed-trap = +{ $speed } { $unit }

## Racers' names when nothing else names them (scenes/world/race/report.rs, start.rs)

race-racer-fallback = Racer { $n }
# The player in a race's results without a loaded profile.
race-player-fallback = player

## The pursuit milestones on the rewards screen (scenes/world/career/rewards.rs)

# In title case, as the game's own lines beside them. $time is minutes and seconds (05:00).
race-milestone-chase-for = Chase for { $time }
race-milestone-escape-within = Escape Within { $time }
race-milestone-bounty = { $n } Bounty in One Chase
race-milestone-cops-destroyed = { $n ->
    [one] { $n } Police Car Destroyed
   *[other] { $n } Police Cars Destroyed
}
race-milestone-cost-to-state = { $n } Cost to State
race-milestone-roadblocks = { $n ->
    [one] { $n } Roadblock Dodged
   *[other] { $n } Roadblocks Dodged
}
race-milestone-cops-hit = { $n ->
    [one] { $n } Police Car Hit
   *[other] { $n } Police Cars Hit
}
race-milestone-infractions = { $n ->
    [one] { $n } Infraction in One Chase
   *[other] { $n } Infractions in One Chase
}
race-milestone-spike-strips = { $n ->
    [one] { $n } Spike Strip Dodged
   *[other] { $n } Spike Strips Dodged
}

## The Blacklist's rivals in the Remastered look (ui/theme/remastered/menu): shown in capitals.

race-rival-complete = Complete
race-rival-in-progress = In progress
race-rival-locked = Locked
race-rival-status = Status
race-rival-alias = Alias
race-rival-car = Car
race-rival-strength = Strength

## The races of Palmont (palmont.rs), which only a player with NFS: Carbon has, and its entry in the region filter

race-region-palmont = Palmont
race-track-palmont-2-1-1 = Boardwalk Loop
race-track-palmont-3-3-1 = Downtown Loop
race-track-palmont-4-2-2 = Hillside Dash

## The one text message of Palmont, on the first drive into the city

palmont-text-sender = Mike
palmont-text-subject = Races
palmont-text-body = Yo dude, heard you're back in town. There's some races going on around here, check your map.
