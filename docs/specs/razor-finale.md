# The last rival race and the pursuit

See [evidence](../provenance/razor-finale.md), [story flow](story-flow-2.md) section 5,
[restart](race-restart.md) and [arrest](busted-sequence.md) section 10.4.

| Entry | After winning 1.2.3 | After crossing the 1.8.1 win trigger |
| --- | --- | --- |
| First victory | Follow the post-race activity to the final pursuit. Play its intro movie before the rolling start. | Play the ending scene at the win marker. Complete the career after the scene. |
| Completed career, new rival run | Same movie and rolling start. Keep the currently selected car if the special setup was already given. | Same ending scene. Keep completed progress. |
| Incomplete career, returning to the finale | Loading a save with 1.2.3 won and completion clear goes directly to 1.8.1. Use the same entry sequence. | Same ending scene. |
| Restart of the current pursuit | Return to the road past the intro. | Same ending scene on a win. |

**[data and scripts]** Storyfmv_her136 is the movie in the intro fields of the pursuit. The following
empty camera cue hands over to driving. The pursuit needs no ordinary race engine or countdown. It
runs at forced heat 6 and starts at speed 40. EndingNis04 is requested by the successful crossing,
independently of the earlier movie. The game checks the special car award separately from career resume.

**[host]** Keep the first-win rewards path. Previously won legs of the last rival series do not pay
again. A repeated final win does not give the BMW, advance a bin or issue markers a second time.
Do not reset completion or change the resume check to make a movie play. A replay before completion
is not a separate unlocked menu route in the normal campaign.

## Failure and restart

**[PC]** After a police bust, finish the arrest sequence and show the race restart menu, with Restart
and Quit to Career Main Menu. No ticket, payment or paid-ticket impound strike. Do not bank the failed
chase's pending bounty. This event uses the restart menu even when the profile was previously completed.
A normal pursuit challenge judges its own result instead. Restart reuses the race setup, clears the chase,
prepares the car again and starts a fresh event clock. Close the bridge door and clear the barrier route.
The pending special setup is subject to the same one-time check on restart. A quit leaves the existing
resume rule in force. The lose box totals the racer before a successful crossing. It is separate from
a police arrest and does not issue a ticket.

## Loss before the bridge

**[PC]** Entering the loss volume before winning totals the racer. The camera detaches,
the pursuit HUD remains up and the game displays the lost and knocked-out messages.
After three simulation seconds, show the same two choices as after an arrest. No arrest
movie or ordinary challenge result intervenes. Keep the event restartable through the
delay and menu. Do not apply a race result or mark the career complete.

**[host]** Keep the chase view from the moment of failure. Disable driving for the
remaining shot, restore it when the session is released, and use the restart menu
request once. The existing camera look and vehicle disable approximate the detached
camera and physical response.
