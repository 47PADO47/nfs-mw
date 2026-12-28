# Free-roam presentation and menu returns

* Breakers use the pursuit particle group without a checkpoint mesh. Use the
  same marker identity, chase gate and retirement as the map. The world effect
  follows its installed range. A cutscene suppresses the effect. [PC, install]
* Free-roam cameras only judge an armed, unfinished marker. A successful
  crossing opens the photo, starts the slowdown and cuts to DefaultSpeed
  after 0.75 seconds. The entrance starts at 1.5 seconds. Continue drops the
  shot, releases control and saves. Keep the existing race finish separate.
  See [finish effects](race-finish-effects.md) and [milestones](career-milestones.md).
* [ours] A speed photo has no replacement music track. Keep the existing music
  transport. A chase track which could not start or ended early must not
  later evict an already playing song when that pursuit ends. A normal chase
  still observes its music return delay.
* The message package sends list-in when its exit begins and panel-in at
  the end of the half-second exit. Returning control to the inbox must not
  restart its reveal. Keep its header and suppress the list while reading.
  Keep a fallback when a message closes without its authored exit. [install]
* Reload the root pause menu after the tuning package exits. The original
  pause page has already played its leave. Saving and resuming directly must
  skip this extra entrance. [PC, install]

See [the entry prompt](world-markers.md) for the D-pad.
