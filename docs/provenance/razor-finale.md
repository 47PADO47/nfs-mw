# Last rival and pursuit transitions

- The installed epic_pursuit collection and the story scripts identify the movie, heat, rolling speed,
  timing and ending cue. See [the final race](../specs/story-flow-2.md#5-the-final-race-181-machine-i).
  The resume test is a load-time decision, not a condition on the post-race activity.
- A PC capture of a completed-career replay (modified installation) shows the movie between 1.2.3 and
  1.8.1. Four independent picture comparisons at different points in the recording found the same start
  time against the movie from the clean install. The next camera request has an empty name and the win
  requests EndingNis04. This confirms replay on that installation. The first-win and incomplete-save
  branches follow installed data and control flow. A separate clean PC run with a controlled
  incomplete save resumed at the movie, started heat six, played a police camera arrest and
  offered exactly Restart and Quit to Career Main Menu. Restart went directly back to the
  rolling pursuit with the same car and a new chase clock. Quit returned to the career menu.
- The one-time car flag and selection are documented in [race play](race-play-path-parity.md). Preventing
  duplicate rival payouts is a host safeguard. Original restart menu and race ticket decisions come from
  [the bust sequence](../specs/busted-sequence.md#104-a-bust-in-a-race-the-restart-menu) and
  [race restart](../specs/race-restart.md). The door and losing trigger are described by the installed
  pursuit script. Exact loss presentation and post-quit state still need a matched play check.

### Bridge loss

In an isolated PC continuation of an incomplete profile, placed the active car in
the installed lose volume for one simulation step. Confirmed the totalled callback,
the loss text over the road and the two-item restart menu. The simulation clock
advanced from 3.80 at the callback to 6.80 at the menu. The camera stayed on the
road behind the car. This checks the transition independently of the jump physics.
The language table supplied the finish loss and DNF knockout labels.
