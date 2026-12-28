# Front-end ambience

Play the room's ambience event from the installed music map while a front-end menu owns
the soundtrack. Follow the event's section-six target and stream it in a loop. The
decoder stays off the mixer thread. Avoid starting it on the road, in a movie or
when a scene holds the radio. Keep a single voice across adjacent menus of one
room, change it with the room and stop it on leaving. A missing map or stream must not block startup or the jukebox.

| Room | Event in the music map |
|---|---|
| main menu and every menu in its room | `0x017690D2` **[runtime]** |
| safe house | `0x0146EDA3` **[runtime]** |
| customization shop and its backroom | `0x0196E300` **[exe]** |
| car lot | `0x01E6FF17` **[exe]** |
| the rap sheet's screens, whatever room is behind them | `0x01531659` **[runtime]** |

The rap sheet plays its ambience with the songs on as well: the song stops while its
screens are open **[exe]**. Its event has three loops in section five, each behind a
control value of 1, 2 or 3 **[data]**. What sets that value is not read; the first loop
plays **[ours]**.

Use the menu ambience output of the music mixer (slot four) with the effects and
master volume controls. The original switches to ambience when licensed music
is unavailable. Here a quiet bed remains under active songs at one fifth of the
fallback level. This blend and the transition fades are project choices.
