### menus

## Menu entries and headings the original has no name for (frontend/icon_menu/vertical.rs, frontend/widget_menu.rs).

# The option category with the sensitivity and camera rows, beside the key list's Controls.
menus-control-options = Control Options
# The pause menu's entry that ends a co-op session.
menus-end-coop = End Co-op
# The option category of the installed mods' settings.
menus-mods = Mods
# The word on the loading screens of the Custom look, in capitals.
menus-loading = Loading
# The start screen, while the graphics card's programs are made after an update: $built of $known are ready.
menus-preparing-shaders = Preparing shaders, { $built } of { $known }. This happens once after an update.
# The option category of the Custom HUD's options.
menus-hud = HUD
# The safe house's entry for one Blacklist rival's stage; $stage is its number, 15 down to 1.
menus-blacklist-stage = Blacklist { $stage }

## The lists of races and the inbox in the Custom look (ui/theme/custom/menu/tracks.rs, letter.rs), in capitals.

# A challenge that was won.
menus-won = Won
# The inbox without a message on the open tab.
menus-inbox-empty = No messages.
# On the rap sheet: a total of the fines, and whether a ranking counts one pursuit or the whole career.
menus-rap-fines-paid = FINES PAID
# The race a marker on the road offers: the answers where the game has no words for them, and a race never driven.
menus-event-accept = Accept
menus-event-decline = Decline
menus-event-no-time = No time yet
menus-rap-one-pursuit = One pursuit
menus-rap-career = Career
# The track list of a region without a race of the kind that was chosen.
menus-tracks-empty = No races here.

## One line about each entry of the icon menus, at the foot of the page in the Custom look (frontend/icon_about.rs):
## what the entry opens, or why it is greyed out. Short, a single sentence.

menus-about-career = Fifteen rivals, one list. Take your place at the top.
menus-about-challenge = Set events with a car and a target of their own.
menus-about-quick-race = A single race, picked for you or built by you.
menus-about-my-cars = Paint, tune and collect your own cars.
menus-about-tuning = Set the handling and the engine for the road ahead.
menus-about-lan = Host or join a race on your own network.
menus-about-alias = Create, load, save or delete a player profile.
menus-about-options = Graphics, sound, controls and the HUD.
menus-about-online-locked = Not available. Use LAN to race other players.
menus-about-alias-create = Start a new player profile.
menus-about-alias-load = Continue from a saved career.
menus-about-alias-save = Write the current profile to disk.
menus-about-alias-delete = Remove a saved profile for good.
menus-about-career-resume = Pick up where you left off.
menus-about-career-coop = A second player joins your career on this screen.
menus-about-career-new = Start over from the first race. Saved careers are kept.
menus-about-quick-play = A random car, a random track. Go.
menus-about-custom-race = Choose the kind of race, the track, the car and the rules.
menus-about-split-screen = Two players on one screen.
menus-about-circuit = Laps against the field. First over the line wins.
menus-about-sprint = From one side of town to the other.
menus-about-drag = A straight line, perfect shifts and no mistakes.
menus-about-tollbooth = Reach every booth before the clock runs out.
menus-about-knockout = The last car of every lap is out.
menus-about-speed-trap = The highest total speed through the cameras wins.
menus-about-controls = Every key and button, and what it does.
menus-about-control-options = Steering, sensitivity, camera and vibration.
menus-about-trax = Choose which songs play, where and in what order.
menus-about-credits = The people who made it.
menus-about-audio = Music, engine, voice and effects volume.
menus-about-video = Display, detail and the look of the image.
menus-about-gameplay = Interface style, driving aids and game rules.
menus-about-player = Transmission, camera, speed units and gauges.
menus-about-hud = Adjust the map, driving information, colors and text size.
menus-about-discord = What Discord shows your friends.
menus-about-mods = Settings of the installed mods.
menus-about-restart = Back to the start line.
menus-about-jump = Go straight to the nearest safe house.
menus-about-free-roam = Give up this race and drive on.
menus-about-jump-locked = You cannot get away to a safe house right now.
menus-about-end-coop = Player 2 leaves the career.
menus-about-end-coop-locked = Player 2 has to finish the race or the chase first.
menus-about-quit = Leave the city and go back to the menu.
menus-about-leave-house = Back to the streets of Rockport.
menus-about-blacklist = Who is next, and what it takes to face them.
menus-about-car-select = Choose the car you drive.
menus-about-rap-sheet = Your record with the police: bounty, busts and infractions.
menus-about-rap-sheet-locked = Nothing on you yet. Get chased first.
menus-about-save = Save your career.

## The Remastered main menu (ui/theme/remastered/menu/mod.rs): the tagline's two lines, shown in capitals.

menus-tagline-first = Race your way
menus-tagline-second = to the top

## The EA Trax jukebox (frontend/jukebox.rs).

menus-jukebox-filter = Source
menus-jukebox-all = All Songs
menus-jukebox-mine = My Music
menus-jukebox-group = Play Entire Group
menus-jukebox-on = On
menus-jukebox-some = Some
menus-jukebox-no-songs = No EA Trax songs in this install
# The Remastered list's line about the playlist.
menus-jukebox-order-random = Random order
menus-jukebox-order-sequential = Sequential order
# The same while Re-Order is on; $order is one of the two lines above.
menus-jukebox-reordering = { $order }, re-order on

## Outside the game's window (discord/presence.rs, app/pacing.rs, frontend/flow_coop.rs, out_of_memory.rs).

# The line Discord shows under the application's name.
menus-presence-playing = Playing NFS: Most Wanted
# The line while the player is seated in a LAN game.
menus-presence-lan = In a LAN game
# The game's name, the window's title until the first refresh.
menus-game-title = Need for Speed Most Wanted
# Shown in a window of its own after the game had to close.
menus-out-of-graphics-memory = Your graphics card ran out of memory, so the game had to close. A lower graphics preset, a lower resolution or closing other programs can help.
menus-out-of-memory = Your PC ran out of memory, so the game had to close. Closing other programs or a lower graphics preset can help.
# The window's title, refreshed each second: the game's name, then $scene (the scene's name), $renderer (the graphics
# backend), $fps (the frames of the last second), and $status the scene's own status (empty, or starting with " - ").
menus-window-title = { menus-game-title } - { $scene } - { $renderer } - { $fps } fps{ $status }
# Player 1's name in a co-op session when no career profile is loaded.
menus-player-fallback = Player
