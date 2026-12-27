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
