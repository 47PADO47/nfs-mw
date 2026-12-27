# Police targeting an opponent

An idle patrol checks players first on each of its staggered AI updates.
In a race with opponents the same patrol on the same update can then
check non-human racers, provided no other racer pursuit exists. The patrol
must see its target. A target already pursued, at heat four or above, with
an active call or a recent traffic strike, or at least 65 mph can attract
attention. The forced event heat applies to every racer. A racer pursuit
can request up to three cops, or two during a player pursuit. The same
distance, visibility, speed and time gates can bust a rival offline.
A busted racer stops competing and ranks as out. **[decomp + exe]**

The PC speed check is inclusive at 29.056772 m/s. Pursuit acceleration
uses the human player table even for a rival target. **[exe + decomp]**

The single-player host keeps one rival target and separate sight, damage and
bust accounting. Use the existing patrol sight test, race route placements
and vehicle budget. The rival's police do not fill the player's wave,
extend player sight or charge the player's bounty. A bust uses the existing
race elimination path and marks the leaderboard row as busted. **[ours]**

In an offline race with active opponents the player and rival checks
share the patrol's task. Resolve both with the post-contact poses. Other
modes retain their existing player-only patrol schedule.

The host uses event heat and recent traffic contact, without a separate
racer emergency-call simulation. It releases the rival pursuit after lost
contact grace, without a simulated search wave. The reinforcement timing and
selection are approximate. Normal race removal replaces a stopped rival
left on the road. No network or split-screen change.

### Race script calls off the chase

A scripted bailout applies to every pursuit, including one whose only
target is an opponent. Retire that target and send its assigned vehicles
away in place. A subsequent ban on new pursuits prevents reacquisition.
Keep prior bust results and the active race roster. The player's radio and
pursuit accounting still belong to the player's own chase. Ordinary lost
contact and a rival crossing the finish retain their own release rules.
