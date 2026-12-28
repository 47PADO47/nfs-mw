# Scripted drag traffic evidence

The PC v1.3 gameplay database supplies 197 traffic triggers across 11 drag events. Lists on
the parent races include 194 of them. Three in 2.7.1 use a fixed character. The reference
and modified PC installations agreed on all the inspected trigger fields.

I inspected the basic race pre-race state entry and race trigger entry handlers in the
installed gameplay data. The randomization is on the character list once before racing. Only
a player entry consumes a trigger, and no trigger is processed twice. The spawn passes the
selected character, the firing trigger, its target marker and its initial speed. The script
skips randomization online and on LAN. These rules are separate from optional crossing scenes.

The PC binding at `00604D40` reads position and direction. The character spawn at
`00601320` converts mph by 0.44703. Its setup at `005FD820` acquires the marker,
seeds the velocity and requests a fixed traffic speed. The traffic handler at `00406A90`
accepts the addressed request. The rigid-body trigger test at `007669F0` uses the
predicted centre and the expanded radius. Only the resulting rules are implemented here.

Three recorded attempts of 1.7.3 on a modified PC install place cars at the first 12,
first 12 and all 27 listed locations. The same opening marker saw different models. Its
30 mph cars move at about 13.4 m/s. Two other vehicles in the last run did not match
these markers. Their positions do not support claiming the separate set pieces work.

The PC spawn helper calls the rigorous ground lookup at 00789870. It tries the ordinary ground
first, then searches the larger vertical interval. The corresponding missed placement in each of
three replays put the car body roughly 2.6 m above the marker on the recorded road.

The PC traffic action begins at 00420180. It sets traffic navigation and traffic lane selection,
requests a valid lane and advances to an initial 30 m look-ahead. 00411A70 measures the target
direction from the body. The fixed-speed branch of 00411820 skips following and curvature limits,
then still caps acceleration as for other non-police traffic.

## Crossing in event 1.7.3

The installed event has a separate character with a spawn marker and two nested plane triggers.
The basic race trigger-entry handler 28 checks the entrant, spawns that character at 30 mph towards
the finish, then sends a stimulus on reaching the second plane. Other handlers target a local marker
or set different speeds. Limit this rule to its event. Resolve the character's current vehicle
and trailer through the installed data. The ordinary traffic choreography does not own this truck.

One PC career run on a modified installation showed the tractor and trailer joining together at
13.41 m/s on the first plane, followed by braking at the second and a stop. The vehicle response
to the stimulus is inferred from that observation. The host sweeps an expanded gate through a
physics step to approximate the vehicle contact. Exact braking and tyre paths
remain unconfirmed. Compare both bodies and the player on the same simulation clock.
