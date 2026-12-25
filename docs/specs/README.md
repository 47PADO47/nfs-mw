# Behaviour specs

Plain-language specifications of game behaviour (physics, AI, pursuit, streaming, camera, …), written
before the Rust implementation. Required wherever the only source is decompiled code; see
[licensing.md § Spec-first](../licensing.md#spec-first).

Loose prop scenery contacts: [prop-world-barriers.md](prop-world-barriers.md).

The CustomHUD plugin's gauge skins (the mod `scripts/CustomHud.asi`): [custom-hud-gauges.md](custom-hud-gauges.md), with the file
format in [../formats/custom-hud-skin.md](../formats/custom-hud-skin.md).

Player countdown follow-up: [clutch state and comparison boundaries](player-countdown-drivetrain.md).

Vehicle components (ADR 0014): [vehicle-components/](vehicle-components/README.md) (data model, resolution, manifest, runtime and worked
examples for the 2005, 2012 and RIDE 6 vehicles; the plan is [plans/vehicle-components.md](../plans/vehicle-components.md)).

Driving extensions: [performance-upgrades.md](performance-upgrades.md),
[speedbreaker.md](speedbreaker.md), [vehicle-jump-stabilizers.md](vehicle-jump-stabilizers.md),
and [vehicle-ground-reference.md](vehicle-ground-reference.md) (persistent body terrain queries).

Pursuit tuning: [pursuit-tuning.md](pursuit-tuning.md) (the Bartender file: cop cap, heat growth, bust speed, fines)
and [fairbusts-reset.md](fairbusts-reset.md) (the reset penalty of the busted timer and its file).

Police parity: [event context and heat tables](ai-pursuit-context.md),
[scripted requests and spawn placement](ai-pursuit-scripted-spawning.md),
and [optional police limits](pursuit-limit-options.md) (F8 enhancements, off by default).

Recorded reinforcement follow-up: [road interception and cursor advance](ai-pursuit-reinforcement-driving.md),
[spawn cursor and join timing](ai-pursuit-reinforcement-lifecycle.md), and
[AI performance estimation and physical acceleration](ai-pursuit-acceleration-handoff.md).
[Shared reinforcement prediction and road steering](ai-pursuit-reinforcement-prediction.md)
correct target-cache consumption, continuous pursuit offsets and bend-apex direction.
[Obstacle selection](ai-pursuit-obstacle-selection.md) covers local vehicle
neighbourhoods and roadblock traversal through junctions.
[Target offset and SUV corrections](ai-pursuit-road-followup.md) cover selectable
lane intervals, junction handoff, head-on action entry and support-pair placement.
Sustained speed follow-up: [road-action nitrous and reentry](ai-pursuit-road-nitrous.md)
and [actual-fleet catch-up acceptance](ai-pursuit-catchup-acceptance.md).
[Persistent target road tracking](ai-road-target-tracker.md) supplies one shared
free-roam primary observation to the pursuit drivers; installed chase acceptance
remains separate from its synthetic road tests.
[Physical player city acceptance](ai-pursuit-physical-target-acceptance.md) uses
the BMW's real physics while retaining the separate recorded-target stress.

Mods: [mod-manager.md](mod-manager.md) (the Mods page of the options: the listed mods, their on/off switches and when they take effect). [mod-requirements.md](mod-requirements.md) (other games, parts of the game and other mods a mod needs; the settings a manifest declares). [mod-save-data.md](mod-save-data.md) (per-profile data a mod keeps in the save: the `bb.saves` interface, the file, save and delete).

Rendering: [backface-culling.md](backface-culling.md) (which faces the original draws: texture flags, the car effect,
mirrored scenery and reflection views).

Written so far: [scenery-visibility.md](scenery-visibility.md) (exclude flags),
[scenery-lod.md](scenery-lod.md) (level of detail), [scenery-sway.md](scenery-sway.md) (trees, bushes and
boats swaying in the wind), [visible-sections.md](visible-sections.md) (which world
sections are loaded and drawn), [car-assembly.md](car-assembly.md) (stock parts, wheels, brakes, paint,
texture swaps, the car shader), [car-parts-capacity.md](car-parts-capacity.md) (how many mod cars the parts database takes) and vehicle physics: [vehicle-engine-drivetrain.md](vehicle-engine-drivetrain.md),
[vehicle-input-induction-brakes.md](vehicle-input-induction-brakes.md),
[vehicle-manual-shifting.md](vehicle-manual-shifting.md) (the transmission setting, manual mode, the limiter),
[engine-sabotage.md](engine-sabotage.md) (an engine that a race script breaks),
[vehicle-suspension-tires.md](vehicle-suspension-tires.md),
[vehicle-steering-assists-aero.md](vehicle-steering-assists-aero.md) and
[vehicle-rigid-body.md](vehicle-rigid-body.md) (and [vehicle-calibration.md](vehicle-calibration.md), the model checked against the running game); two-wheel vehicles: [vehicle-two-wheel.md](vehicle-two-wheel.md) (the dynamics) and [vehicle-two-wheel-integration.md](vehicle-two-wheel-integration.md) (the body double, the wheel rig, the input and the limits); car sound: [engine-sound.md](engine-sound.md) (files, telemetry,
engine mix), [engine-sound-ginsu.md](engine-sound-ginsu.md) (the granular synthesiser) and
[engine-sound-effects.md](engine-sound-effects.md) (shifting, turbo, nitrous, skids, collisions); the
dynamic mixer: [dynamic-mixer.md](dynamic-mixer.md) (evaluating a mixer map) and
[car-sound-mixer.md](car-sound-mixer.md) (what the car sound publishes and reads); AEMS: [aems.md](aems.md)
(running a module of a sound bank) and [engine-sound-aems.md](engine-sound-aems.md) (the engine's sample layer,
the sputters, the sweeteners); the radio: [music-graph.md](music-graph.md) (the PathFinder graph of `MW_Music.mpf`,
the song events and the play lists) and [interactive-music.md](interactive-music.md) (the pursuit sets, the game state that
drives them, the cross-fades); speech: [speech.md](speech.md) (the dispatch queue, when a line may be said,
the recordings) and [speech-sentences.md](speech-sentences.md) (which recordings say a line for its parameters); the levels of music, speech and cut-scene audio:
[stream-levels.md](stream-levels.md); [exhaust-flames.md](exhaust-flames.md) (the tail-pipe particle effects for nitrous and gear changes); the HUD minimap: [hud-minimap.md](hud-minimap.md) (the projection, the tiles around the player, the turning, the missing speed zoom) [race-minimap.md](race-minimap.md) (the map file of a running race: the event's baked route tiles, read on demand) and [hud-cop-blips.md](hud-cop-blips.md) (the police car icon: white when normal, the blue and red light bar in a pursuit), [hud-milestone-board.md](hud-milestone-board.md) (the pursuit HUD's milestone icons and progress line); the user interface: [feng-runtime.md](feng-runtime.md) (scripts, messages,
drawing), [feng-input.md](feng-input.md) (pad messages, focus, navigation) and [frontend-menus.md](frontend-menus.md)
(the screens, the option rows, the game flow).

Cameras: [camera-views.md](camera-views.md) (the seven original views, from the install's `camerainfo` data, the camera
setting's cycle and the gameplay camera's priority; the speed curve and some field meanings are still unconfirmed).

Time of day: [time-of-day.md](time-of-day.md) (the 8 lighting presets and the blend; the clock is not yet confirmed).

Weather: [weather.md](weather.md) (the rain target from the script hook and the zone map, the easing, the drop pool and wind; rain only, no thunder or lightning in this build; static analysis, not yet confirmed in game).

[Original PC collision particles](pc-collision-particles.md) specifies ordinary
textured sparks and contact glow separately from the experimental restoration.

[Post-processing](post-processing.md) specifies the optional bloom, tone mapping and FXAA passes (new design).

[Colour grading](colour-grading.md) specifies the 3D look-up table stage, the `grading_variant` kind and the 2012 cubes' selection by hour and rain (new design).

[UI themes](ui-themes.md) specifies the themeable HUD and menus: the component model, the neutral draw tree, the element slots, the Original fallback, the `UiStyle` setting and the `bb.ui` mod hook (new design, see [ADR 0008](../decisions/0008-ui-themes.md)). [UI theme menus](ui-themes-menus.md) covers the menu cell, the Original menu adapters and the slot map the frontend plugin fills in T12. [Menu sections](menu-sections.md) covers the section titles of the option pages (Gameplay, Video) and the abstract menu model they are built on ([ADR 0015](../decisions/0015-menu-sections.md)). [UI theme custom](ui-themes-custom.md) covers the Custom radio card and the retired egui radio path. [UI theme Remastered menus](ui-themes-remastered-menus.md) covers the vertical icon menus of the Remastered style. [UI theme Remastered screens](ui-themes-remastered-screens.md) covers its dialogs, key list, credits, Blacklist, minimap and radio card. [Custom HUD 2026](custom-hud/README.md) is the from-scratch rewrite of the Custom style ([ADR 0013](../decisions/0013-custom-hud.md)): tokens, OS fonts, layout, the telemetry cluster, the centred map, the race and pursuit layouts, notifications, world markers, the `[custom_hud]` settings and what is not shown. [Custom HUD scenarios](custom-hud-scenarios.md) covers the deterministic `--hud-scenario` fixtures and the HUD screenshot matrix.

[Contrast-adaptive sharpening](cas-sharpening.md) specifies a CAS pass for native resolution, from AMD's MIT algorithm as read in a ReShade pack (new design; overlaps RCAS, see the spec).

[Controller settings](controller-settings.md) specifies rewrite response options and saved rebinding.

[EAGL animation banks](eagl-animation.md) records the animation bank layout, the channel evaluators and the 14-byte key format found in `speed.exe`, and what is still unmapped (work in progress; the airliner is not yet animated).
[Controller UI](controller-ui.md) specifies device ownership, live binding prompts and menu rendering corrections.

[LAN and online server launcher](lan-server.md) records how the original `server.dll` is started and patched outside the game (MIT-licensed NFSLAN as the source, with what the stock `speed.exe` does and does not contain). Reference only; nothing is implemented. [Original race netcode](original-race-netcode.md) records the race-level messages, host and client state machines, clock slew and timing check found in `speed.exe` (reference only).

[Ground contacts](ground-contact-response.md) and [prop lifetime](prop-lifetime.md)
cover measured plane response, world probes, sinking and model cleanup.

[Native impact parity](native-impact-parity.md) covers the original contact
pipeline, authored prop attributes and the limits of installed-data coverage.

[Pursuit breakers](pursuit-breakers.md) covers named scenery fragments, area
stimuli, expanding explosions, ownership and fixed-clock cop-stop regions.
[Pursuit breaker moment](pursuit-breaker-moment.md) covers the camera cut a breaker plays: its gate, the marker it
stands on, the ICE camera track and what the world does during it.
[Game Moment Camera](game-moment-camera.md) covers the option and the shots it switches: the pursuit start, jump and
roadblock crash cameras, their triggers and their slow motion.
[Pursuit hiding spots](pursuit-hiding.md) covers the HIDDEN track zones, the latch that turns a spot into
"hidden", its effect on cops and the evade meter, and the HUD mark.
[Trailer constraints](trailer-constraints.md) covers named angular limits,
mass-weighted geometry correction and measured point-moment response.

[Contact camera shake](contact-camera-shake.md) covers acceleration triggers,
waveform, view transforms and fixed-tick presentation.

## Template

[Tire effects](tire-effects.md) describes this rewrite's procedural smoke and grounded marks,
consuming the vehicle's existing intensities. Its appearance and lifetime are new design choices.

[Tire surface dust](tire-surface-dust.md) runs the installed dry tire groups (dust, grass, sand, leaves) from the
same surface records as the wet spray of [rain-pc.md](rain-pc.md).

```markdown
# <topic>

- **Sources read:** <URL, license, files>
- **Data inputs:** <AttribSys classes and fields, chunk types>

## Behaviour
<state machines, formulas, update order, units; pseudocode where useful, never translated source>

## Constants
<only where a constant is hard-coded in the game rather than in AttribSys; say where it was observed>

## How to check it
<what to measure in the original game to confirm the implementation matches>
```

## Police and high-speed effects

[Final driving audit](vehicle-final-audit.md) records confirmed corrections and
remaining clock, geometry, context and live-comparison limits.

- [police-tactics.md](police-tactics.md): the aim of each cop (block, pit, ram) and what the rule leaves out.
- [speed-effects.md](speed-effects.md): the high-speed screen effects; the curves are in `libs/blackbox-speedfx`.

## World entries

- [world-markers.md](world-markers.md): the ground disc at each auto shop, safe house and race start, the drive-over
  zone, and the interact card with its stub entry (the destinations are not built yet).

## Career and progression

- [career.md](career.md): the overview, the loop and the open questions.
- [career-economy.md](career-economy.md) and [career-economy-flows.md](career-economy-flows.md): bounty, infractions and fines, cash, heat, rap sheet statistics, busted and the impound strikes.
- [career-blacklist.md](career-blacklist.md): the 15 rival bins as state graphs, the challenge gate, races won, regions, the final race.
- [career-milestones.md](career-milestones.md) and [career-milestones-data.md](career-milestones-data.md): the statistics, milestones and speed traps, their states and tables.
- [career-flow.md](career-flow.md) and [career-car-lot.md](career-car-lot.md): new and resumed career, safe house, autosave, car lot and car rules.
- [career-safehouse.md](career-safehouse.md) and [career-safehouse-2.md](career-safehouse-2.md): the native safe house (zones, engage, unload and reload, heat, the respawn marker).
- [menu-backdrop.md](menu-backdrop.md) and [menu-backdrop-looks.md](menu-backdrop-looks.md): the 3D picture behind the menus: the crib room and the safe house room, which car each look shows (the profile's last car, the red BMW M3 E46 GTR by default), and the original's car stand and camera poses.
- [prologue-car-and-audio.md](prologue-car-and-audio.md): why the prologue races drew no car (the forced preset on the wrong folder) and why their intro sounded quiet and far.
- [career-scripts.md](career-scripts.md) and [career-scripts-events.md](career-scripts-events.md): the compiled Lua state graphs (bins, prologue, boss races, final race, challenge ladder, speed traps).
- [career-text.md](career-text.md) and [career-text-2.md](career-text-2.md): the language table side (rivals, labels, SMS ids, popups, shop unlock tiers).
- [localization.md](localization.md): the game's language ids and files, how a language is chosen, and where every player-facing text comes from (game tables, the rewrite's catalogue, mods).
- [fe-package-footer.md](fe-package-footer.md): the in-game screens' own footers (keyboard and pad copies), the dim panel
  under screens opened over the game, the message screen's voice and scroll bar, the inbox key in free roam.
- [career-phone.md](career-phone.md): the phone: SMS inbox slots and states, delivery rules, call voice, who sends which id.
- [career-rapsheet.md](career-rapsheet.md) and [career-rapsheet-2.md](career-rapsheet-2.md): the rap sheet screens, ranks, history, end game.
- [career-reputation-overview.md](career-reputation-overview.md): the Original look's Blacklist page behind the safe house item (rival panel, options, key 2).
- [career-rep-sheets.md](career-rep-sheets.md): the race events, milestones and bounty pages behind it, the jump to an event, and the saved Blacklist progress.
- [career-rival-races.md](career-rival-races.md): the page of a rival's races between two of them and at the start point on the road.
- [career-save-screens.md](career-save-screens.md) and [career-save-screens-2.md](career-save-screens-2.md): manual save, autosave gate and triggers, the file write, load checks.
- [boot-profile-prompt.md](boot-profile-prompt.md): the profile step after the title screen: the load list of saved profiles (this build's and the original's, read only), or the create question and name prompt when none is saved; how `play` starts.
- [career-parity-menus.md](career-parity-menus.md): the start-up alias list, the main menu card, the alias manager (Create, Load, Save, Delete), the career menu, the Quick Race menu, the pause menu and the safe house menu before the world.
- [career-regions.md](career-regions.md): closed regions (barrier gates per stage), the region unlock screen, map variants.
- [coop-career.md](coop-career.md): co-op career and free roam for two local players (the design, LAN-ready): entry and exit, the shared garage and pursuit, the bust and evade rules, events, streaming and the catch-up prompt, story and pause.
- [race-barriers.md](race-barriers.md): the walls a race's `Barriers` list switches on (scenery groups, the star's
  mirror, collision, the door) and the road barrier flags.
- Layouts: [../formats/career-state.md](../formats/career-state.md) (memory) and [../formats/career-save.md](../formats/career-save.md) (file).

## Pursuit, traffic and the busted sequence

- [ai-pursuit-goals.md](ai-pursuit-goals.md): the cop goals that drive at a slot around the player: pit, ram (box-in and
  rolling block) and pull-over.
- [ai-pursuit-support.md](ai-pursuit-support.md): the support cars of a pursuit: heavy SUVs (ram, roadblock) and the cross cars.
- [ai-traffic-obstacles.md](ai-traffic-obstacles.md): what an ordinary traffic car does when a car, wreck, roadblock or the
  player is in its lane, and how it recovers when stuck.
- [traffic-race-driving.md](traffic-race-driving.md): opponents in the traffic budget, who a traffic car notices, stopped cars
- [traffic-race-population.md](traffic-race-population.md): traffic on the race's roads only, the reset at a race start, idle
  vehicles and the instance limit.
- [busted-sequence.md](busted-sequence.md): from the busted meter filling to the career screen (arrest scene, packages, choices).
- [busted-aftermath.md](busted-aftermath.md): after the ticket: the impound notices, the career car select, the release, the game over and the return to free roam.
- [career-cooling.md](career-cooling.md): the `fecooling` table, paint cooling of the car's heat and the heat meter.
- [cop-health-bars.md](cop-health-bars.md): an optional health bar above each police car that is chasing the player.

## Vehicles

- [player-launch.md](player-launch.md): configurable player race staging, launch-band strength, timed peak torque and traction assistance.
- [drag-chassis.md](drag-chassis.md): fixed grip, traction, downforce and yaw rules of every car in a drag race, and the engine of a computer driver.
- [vehicle-tire-capture-corrections.md](vehicle-tire-capture-corrections.md): near-zero patch friction and locked-wheel direction history from exact tire-call replay.
- [player-timestep.md](player-timestep.md): explicit per-car integration delta and body-probe timing, prerequisites for the shared clock.
- [shared-physics-clock.md](shared-physics-clock.md): steady 60/144 Hz offline cadence, per-tick Speedbreaker deltas and network 60-Hz isolation.
- [player-driving-parity.md](player-driving-parity.md): verified human steering-range correction,
  gameplay-profile calibration and remaining modded-PC comparison boundaries.
- [vehicle-decomp-audit.md](vehicle-decomp-audit.md): the port's vehicle physics checked against the PC decompilation, with the
  corrections it implies.

## Front end, audio and world content

- [pursuit-free-roam.md](pursuit-free-roam.md): patrol promotion, sight/search, radar, heat, soundtrack ownership, damage and roadblock integration.

- [custom-fonts.md](custom-fonts.md): optional replacement FEng fonts from a user folder, per render height, with scaling.
- [custom-hud-fonts.md](custom-hud-fonts.md): the Custom HUD's fonts read from the operating system, the fallback and tabular digits.
- [custom-hud-audio-impl.md](custom-hud-audio-impl.md): the Custom HUD's sound cues (which install trigger each plays), its volume group and its pad rumble, as built.
- [custom-hud-map-impl.md](custom-hud-map-impl.md): the Custom HUD's centred map as built: road classes, simplification, the local-set cache rule, modes, keys and fair-knowledge marks.
- [fe-shadows.md](fe-shadows.md): an optional front-end shadow pass (off by default; the original draws none).
- [hd-content-support.md](hd-content-support.md): HD font glyphs, the mouse pointer and full-motion video at the right size.
- [hd-reflections.md](hd-reflections.md): optional HD reflection options, with the original defaults.
- [custom-music.md](custom-music.md): the player's own audio folders and M3U playlists on the radio, next to the EA Trax songs.
- [mod-world-content.md](mod-world-content.md): proposed scenery packs and interiors, the concrete form of ADR 0005 for the world.

## Story mode, animation and cutscenes

[EAGL animation](eagl-animation.md) is the index of the EAGL4 animation specs: the skeleton and bind pose
([eagl-animation-skeleton.md](eagl-animation-skeleton.md)), the animation banks and their names
([eagl-animation-bank.md](eagl-animation-bank.md)), the delta codecs ([eagl-animation-codecs.md](eagl-animation-codecs.md))
and the non-delta channels ([eagl-animation-channels.md](eagl-animation-channels.md),
[eagl-animation-channels-2.md](eagl-animation-channels-2.md)). Its record is [../provenance/eagl-animation.md](../provenance/eagl-animation.md).

[NIS cutscenes](nis-scenes.md) covers what a NIS is on disk: the scene chunk, the entity records, the bundles, the
directory and the ICE camera sets. [NIS player](nis-player.md) and [NIS player, part 2](nis-player-2.md) cover how a
scene starts, is placed, timed, skipped and ended, with its characters and camera. [NIS events](nis-events.md) and
[NIS events, part 2](nis-events-2.md) cover the event sequences and the NIS audio stream. Its record is
[../provenance/nis-player.md](../provenance/nis-player.md). What the PC does with each scene event is in
[NIS events, part 3](nis-events-3.md) ([../provenance/nis-events-pc.md](../provenance/nis-events-pc.md)).

[Movie subtitles](subtitles.md) covers which file belongs to which movie, when a line shows and clears, and which
objects draw it.

[Story flow](story-flow.md) and [story flow, part 2](story-flow-2.md) are the state machines of the story mode: the race
life cycle, the prologue, the first safe house visit, text messages and calls, the rival bins and gauntlets, the arrival
sequence and the final race. Its record is [../provenance/story-flow.md](../provenance/story-flow.md).

## Multiplayer and telemetry (designs, not built)

- [multiplayer/README.md](multiplayer/README.md): LAN and online multiplayer (milestones 10 and 11): requirements, protocol,
  sync model, bandwidth, transport, integration, online phases and the security design (see its own index).
- [telemetry/README.md](telemetry/README.md): the optional telemetry server (milestone 13): channels, transport and privacy,
  control endpoints, the HTTP API and what carries over to multiplayer (see its own index).
- [player-options.md](player-options.md): the Player page and the original's switches, with
  [split-time.md](split-time.md) (the gap line of a race) and
  [career-player-options.md](career-player-options.md) (the settings a career keeps for itself).
- [custom-race.md](custom-race.md): the Custom Race chain (mode select, track list, options, car select, Showcase, transmission),
  with its record in [../provenance/custom-race.md](../provenance/custom-race.md).
- [quick-play.md](quick-play.md): the Quick Play brief (random car and race by Blacklist stage, Randomize, Accept), with its
  Ghidra record in [../provenance/quick-play.md](../provenance/quick-play.md).
- [race-mode.md](race-mode.md): race phases, checkpoints and laps, ranking, the time limit, knockout, drag and speed-trap
  races and the result; [ai-racers.md](ai-racers.md), [ai-racers-route.md](ai-racers-route.md) and
  [ai-racers-catchup.md](ai-racers-catchup.md): the opponents, their grid and route, and the catch-up;
  [racer-names.md](racer-names.md): the fixed names of the prologue's and the Blacklist's racers.
- [race-wrongway.md](race-wrongway.md): the wrong-way (`ResetsPlayer`) trigger behind a race's start, what it does and which
  races have one, with its record in [../provenance/race-wrongway.md](../provenance/race-wrongway.md).
- [race-goals.md](race-goals.md): what a racer aims at (the `Checkpoint` list, then the finish line) and the one moment a sprint
  ends, with its record in [../provenance/race-goals.md](../provenance/race-goals.md).
- [race-finish-effects.md](race-finish-effects.md): the red flares at a race's finish line and the win photo (the world seen through the
  polaroid's window from the race's replay camera), with its Ghidra record in
  [../provenance/race-finish-effects.md](../provenance/race-finish-effects.md).
- [race-restart.md](race-restart.md): when the pause menu counts a race as in progress, and what Restart resets (the clock, the
  racers, the checkpoints, the cops) without touching the career.
- [race-loss-retry.md](race-loss-retry.md): what a career race that was not won leads to (the original stays in `raceover`; the rewrite shows the results, then asks for the retry, except for the scripted ends 16.2.1 and 16.8.1), with [../provenance/race-loss-retry.md](../provenance/race-loss-retry.md).
