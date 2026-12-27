# Frame times in more scenes, 2026-12-27

Round fifteen used the same release settings as [round fourteen](../performance-audit.md), with an uncapped frame rate,
silent output and a fresh copy of the same profile per launch. The reference was revision `efb54b368`. Commands,
scripts and counters were used to check what actually happened in the scene. The table covers one short traced
window per case. The 1% low is 1000 divided by the mean interval in milliseconds of the slowest 1% of frames.
The final column names work inside the longest interval. A queue submit can include waiting on other work.

| Reference scene | Average FPS | 1% low FPS | Worst ms | Longest frame |
| --- | ---: | ---: | ---: | --- |
| Downtown, up to 49 traffic vehicles | 116.5 | 64.7 | 21.2 | Render submission 11.2 ms |
| Highway, up to 34 traffic vehicles | 139.4 | 84.6 | 15.4 | Render submission 11.9 ms |
| Heat 6, helicopter | 101.2 | 9.2 | 4331.9 | Frame preparation 4320 ms |
| Heat 5, helicopter, roadblocks and spikes | 115.4 | 31.8 | 682.4 | Load speech 672 ms |
| Gas station pursuit breaker | 148.7 | 103.5 | 12.3 | Render submission 7.0 ms |
| Crash through the station, debris | 146.6 | 106.8 | 12.4 | Render submission 7.0 ms |
| Burnout smoke | 121.2 | 94.5 | 15.0 | Queue submit 7.7 ms |
| Player nitrous with trails | 119.3 | 71.6 | 16.2 | Render submission 8.4 ms, streaming 3.2 ms |
| Five rivals using nitrous at night | 99.9 | 40.9 | 217.7 | Queue submit 208.8 ms |
| Daytime storm | 111.0 | 57.2 | 22.3 | Render submission 12.8 ms, streaming 3.7 ms |
| Fog | 124.1 | 59.1 | 20.7 | HUD mesh and textures 11.4 ms |
| Dry downtown at night | 118.6 | 68.9 | 17.9 | Render submission 10.4 ms |
| Link to Palmont | 117.6 | 71.0 | 41.4 | Frame preparation 33.2 ms |
| Dry race, Custom HUD | 134.2 | 63.3 | 19.7 | Render submission 11.4 ms, streaming 3.4 ms |
| Safehouse | 188.6 | 129.1 | 17.4 | HUD mesh and textures 10.3 ms |
| Career car selection | 179.8 | 92.9 | 15.9 | Text raster and cache 8.2 ms |
| Browsing My Cars | 178.8 | 149.7 | 13.1 | Queue submit 7.5 ms |
| Customization | 186.2 | 162.3 | 9.1 | Front end 5.2 ms |
| World map before the joined picture was ready | 143.0 | 84.7 | 37.5 | HUD mesh and textures 28.7 ms |
| Pause menu | 144.6 | 100.4 | 29.5 | Front end 18.0 ms including 7.0 ms of text |
| Parked truck collision | 140.2 | 106.2 | 11.7 | Render submission 5.1 ms, streaming 3.5 ms |

Traffic was set to 64 in both speed runs. The first reached 152 km/h and the second 174 km/h. The heat 5
drive had two roadblocks, six cars in them and a spike strip. A night capture showed the helicopter's
searchlight by the player's car. The debris drive fired the breaker and registered 1407 collision-particle
hits. All five rivals used nitrous, and a separate player run exercised the trails. The long queue submit
in the first rival run did not repeat. The second peaked at 22.4 ms, including 12.0 ms in the HUD.

The drive between cities reached 299 km/h. Streaming on the frame thread peaked at 5.4 ms. Its 41.4 ms
frame did not overlap a long background read. No large stall specific to the crossing was reproduced.

### Intermittent stalls in the chase

A private trace split the police speech path. One run took 3982 ms to read the index and event tables
and later 730 ms on a positioned read of the recordings. Radio static peaked at 0.18 ms. A texture read
on a different thread took 6957 ms across both stalls. Another run took 0.62 ms for the tables and at
most 1.75 ms for a recording read. Neither the 4320 ms preparation span nor every overlapping read can
be attributed to speech from this evidence.

One trial read the tables on a worker and warmed the file cache for the 184 MiB recording bank on the first
drive. In three alternating pairs the original first speech load took 1.50, 0.91 and 1.66 ms against
10.10, 0.76 and 0.68 ms. The longest reference stalls were in frame preparation and scripted roadblock
commands, including 5600 ms in a command while a background texture read took 7417 ms. The worker trial
also had an isolated 219 ms in prop physics. The paired runs did not establish a speech speedup,
so the extra reads were dropped. The cause of each individual stall remains uncertain.

## Ten minutes of racing

An autopilot race started at 14:00 with the day cycle enabled. The last 600 seconds contained 77,541 frames
at 129.2 FPS with a 71.5 FPS low. Only two frames exceeded 25 ms, both in minute nine. Neither was in a trace
sample, so the 29.4 and 40.4 ms intervals cannot be attributed to a particular system.

| Elapsed time | Average FPS | 1% low FPS | Worst ms |
| --- | ---: | ---: | ---: |
| First five minutes | 133.1 | 76.2 | 19.7 |
| Last five minutes | 125.4 | 68.0 | 40.4 |

Six nine-second samples gave GPU times of 7.23, 7.01, 7.16, 6.96, 7.28 and 9.04 ms. Colour, local shadows and
ray shadows rose from 2.37 to 4.11 ms combined. A fresh dusk start on the same route took 9.11 ms against
7.14 ms at 14:00. Lighting can explain much of the late drop, though the camera and traffic also varied.

Median working set rose from 6360 to 6650 MiB between minutes one and ten. Process private bytes rose from
13782 to 15685 MiB, of which only 57 MiB came after minute six. GPU allocations rose from 5357 to 6173 MiB
and the last three samples held 7488 MiB reserved. This run cannot establish longer-term memory behaviour.

## Retained changes

In each comparison the builds alternated. The FPS columns average the short runs per build. Worst is the
longest interval in any of them, including waits for a new presentation surface. The timing windows exclude
screenshots. Each change was checked on the branch that introduced it. Settings and asset selection stayed
the same. Some launches spent more time waiting for the surface than others, so the numbers support specific
frame-time reductions rather than a general FPS improvement.

| Scene | Average FPS | 1% low FPS | Worst ms |
| --- | ---: | ---: | ---: |
| Dry race, Custom HUD | 116.4 → 117.3 | 45.3 → 45.5 | 35.3 → 36.1 |
| Joined map, background preparation | 128.2 → 119.7 | 44.3 → 42.2 | 143.0 → 51.1 |
| Joined map, then the glare change | 119.7 → 120.0 | 41.7 → 47.9 | 51.1 → 37.3 |
| Pause menu, glare change | 119.9 → 120.0 | 47.1 → 47.4 | 48.8 → 35.3 |
| Heat 5, mesh preparation alone | 103.9 → 104.0 | 27.1 → 29.7 | 5628.7 → 6397.1 |
| Heat 5, reference against all changes | 112.9 → 112.6 | 53.4 → 54.5 | 37.8 → 37.1 |

### Car meshes and roadblock props

The four largest police car uploads in each run had the same vertex counts, from 180225 to 270913 across all
parts and material variants. Average CPU time in ray mesh preparation fell from 8.03 to 6.02 ms per car.
The full traffic preparation span for those cars fell from 13.48 to 11.13 ms. Their frames averaged 24.10
and 21.34 ms. Vertices already start with opaque shadow mode. When no included triangle uses alpha testing
there is no need to classify the corners or partition the triangles. A mesh with no ray triangles skips the
vertex conversion too. Alpha-tested meshes retain the shadow rules, vertex splits and stable triangle order.
Changing the loader queue or spreading the upload over later frames would risk changing which car is ready.

The worst frames in those runs came while forcing a roadblock. The same wait was seen with console output
buffered in memory. In four more runs with timers inside the command, building the roadblock itself took
at most 0.31 ms. One of those runs spent 3961 ms loading speech instead. Process I/O samples identified
two reads matching a 3290337572-byte shared section. The model loader read the whole section once to select
the spike strip and sawhorse and again to select their textures, while the texture streamer was also reading.

The model pass now skips plain texture packs, preserving the alignment of later chunks. It keeps the old
fallback for compressed sections. The texture pass reads the wanted images, palettes and animation frames
through a seekable view bounded by the section. The original overlays, first-match order and mip levels hold.
A direct check with the large texture pack took 68 ms versus 1218 ms for the previous selector. Both produced
identical geometry, textures and animation lists for the two models. The installed base assets also matched
the full shared loader.

With all changes in place, three candidate runs alternated with two reference runs. During 40 seconds
of pursuit the process read 0.62–1.06 GB against 7.45–7.82 GB. Peak working set over each launch was
6811–6901 MiB against 9300–9319 MiB. The trade was more small read operations, about 36500 against
1900. Each run recorded nine police spawns, one helicopter, two roadblocks with two and four cars,
and one spike strip. The first spawn came 0.05–0.09 simulation seconds after pursuit start in both
builds. Exact replay timing was not established. Neither build repeated the multi-second stall in this
final series. The reduction in I/O and memory is repeatable, but the disappearance of every stall is
unproven.

Car counts miss an important timing difference. A console command forced a roadblock just 0.83–0.84
simulation seconds into a fresh pursuit. Both builds placed two cars and a spike strip. Only the faster
loader had the three physical barricades ready. Placement skips those props when the kit is missing.
With traffic disabled and the command at 11.68–11.78 seconds, both builds placed all three barricades
in the same layout. The 99th percentile channel difference was 1/255 on both the barriers and the strip.
The installed heat 5 support delay was 35 seconds. Both the lottery and heavy support check that delay,
which the command bypasses. The loader change is separate because a shorter delay or slower storage could
still affect prop availability. These runs do not establish identical behaviour in every pursuit.

### HUD, map and pause

The earlier 13.8 ms HUD frame was 13.4 ms of mesh and texture presentation at 10.02 s, with 0.003 ms of
text work. In a reproduction at the same point the 512×512 grit texture alone took 9.15 ms, of which
8.71 ms was painting the noise. The HUD loader now paints it once while the UI packs load when Custom is
selected. A later style switch still works on demand. The cached image is 1 MiB. The earlier trace did
not record the texture key. Two HUD peaks of 14.17 and 12.80 ms fell to 6.19 and 5.94 ms. The longest
remaining HUD work was text rasterization.

The free-roam map now prepares one upload on a worker and issues it at the original draw. The stage and
availability of the joined picture choose the key. A rebuilt map cannot take pixels from an earlier texture.
If the worker is late, the original synchronous path draws the picture immediately. The prepared RGBA image
can use up to 144 MiB until consumed or replaced. Two joined-map presentation peaks of 122.21 and 113.93 ms
fell to 6.46 and 6.88 ms. The smaller Rockport map also benefited, with 20.81 and 19.92 ms falling to 8.22
and 8.04 ms. Early openings can show either map while the other city is being drawn. Captures showing a
loading screen or controller prompt were excluded.

Opening the map or pausing disables the world camera's sun glare. The scene reads that strength directly
before post-processing. Updating it now preserves the effect passes while still checking whether the scene
needs HDR. In two further alternating pairs the settings update fell from 18.28 to 0.017 ms on the joined
map and from 14.12 to 0.022 ms on pause. The respective transition frames went from 48.41 to 20.68 ms and
44.66 to 29.50 ms. Surface waits still reached 28 ms in some runs.

At 4K the 99th percentile of the absolute channel difference in the measured regions was at most 2/255 on
the joined map, 1/255 on the parked police car and zero on the Custom race HUD. Tests also compare the
grit and stage-map pixels byte for byte, and verify that changing glare retains the effect list.

## GPU experiments left out

The wet-night drive sampled each switch 15 times between adjacent reference intervals. The numbers below are
mean GPU savings in ms with standard error. These are differences within one instrumented shader build. A
writable storage binding can itself affect early depth testing, so these numbers cannot predict a production gain.

| Switch | GPU saving | Colour pass saving |
| --- | ---: | ---: |
| Identical work | 0.034 ± 0.042 | 0.024 ± 0.026 |
| Share lighting across the two wet-road draws | 0.105 ± 0.041 | 0.066 ± 0.036 |
| Intersect four sets of light bins | 0.033 ± 0.052 | 0.019 ± 0.041 |

The road trial cached the full-precision diffuse, specular and glint terms before reflections. The second pass
could use the result only with one writer at that pixel and an exact depth match. Otherwise it shaded normally.
The road timer alone improved by 0.107 ± 0.021 ms from 0.778 ms. At 1920×1080 internal resolution the cache
and ownership tags added 103 MiB. There was no visible displacement of reflections in matched 4K stills.
Across a 24-position wet-night camera move, median absolute channel error averaged over each frame was 0.55/255
against 0.54 for a repeat of the reference. The median error in frame differences was 0.85 against 0.84.
A whole-scene flash raised one trial frame to 6.56. Weather and droplets were live, so this cannot establish
identical temporal behaviour. The small gain alone did not justify the cost.

The lamp trial reused the grid storage for 256 bins on each of four axes (X, Y and both diagonals). Intersecting
four masks conservatively narrowed the light candidates, but performed like the unchanged control.

### What the GPU could have skipped in hindsight

One dry drive and one wet-night drive sampled four short windows apiece. Occlusion queries counted indexed
draws with zero passing samples, and the share of submitted triangles in those draws, summed over all
sampled passes. These are per-view opportunities. An object need not remain hidden on the next frame.

| Pass | Dry draws | Dry triangles | Wet draws | Wet triangles |
| --- | ---: | ---: | ---: | ---: |
| Main colour | 74.9% | 67.2% | 73.6% | 63.7% |
| Shadow maps | 35.9% | 17.4% | 39.4% | 18.5% |
| Reflection faces | 64.8% | 64.3% | 63.9% | 65.6% |

Coverage was 52 dry frames and 44 wet, with at most 1797 queries per pass against a limit of 4096. Main and
reflection counts cover the instrumented generic, normal-mapped and window draws inside the queried passes.
They exclude the separate glossy pipelines, depth prepass and later redraws. Early depth already rejects
much of the pixel work. A draw can pass and be overwritten later. These percentages do not translate to GPU time.

For the ray scene, 82.4% of 104205 dry instance submissions and 76.3% of 88735 wet submissions had no
committed hit in either shadow or reflection queries. Losing the nearest hit can expose a different one.
The result is known only after tracing, and a view change or a moving caster can make an instance matter
immediately. No safe rule for omitting these instances or draws was established.
