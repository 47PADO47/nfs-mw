# Gameplay audio during pause

## Pause during scene startup

The pause menu holds gameplay transports, including a movie soundtrack
and any pending in-engine voice. Its own feedback remains available.
A photo hold and a menu hold share ownership of the stream pause.
For a take still decoding, subtract the interval when the picture
could not advance from its late-start offset. Discard a superseded
request before starting the completed take. A restart from pause
retires the prior session's sound even when the world stays loaded.
Stop a discarded police line immediately on a held track so its fade
cannot play when the next session resumes the track.
See [pause evidence](../provenance/frontend-audio.md#pause-pending-streams-and-focus).

## Focus loss

The PC holds its streams on loss of application focus [exe]. In the
offline driving scene, keep the picture and its gameplay audio on the
same clock while a visible window is deactivated. Resume on focus
return without opening a menu or clearing a manual pause. Holding the
offline world with the audio is a host choice. Hidden runs and worlds
that must keep ticking under a menu are excluded.

## Sound across covered frames

A loading screen, the time card, an opaque story fade, a movie cut or an
in-engine scene still waiting for its first picture can cover a running
world. Keep the engine and world effects silent until the last cover
clears. Do not treat a cover as a playing movie. The outgoing movie
must stop on that same frame, and the incoming voice, card cue and
menu sounds stay independent. A visible in-engine scene still uses its
own engine and road-noise cues. Apply the hold before the next audio
block, including when a pause ends under another cover [host rule].
