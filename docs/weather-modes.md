# Weather modes

World > Weather (F5), the home page (F7) or `set weather <mode>`. The choice is kept with the settings.

| Mode | What it does |
| --- | --- |
| Original | The game's own weather by place, from its maps. The default. |
| Continuous | One weather for the whole city that goes over into the next every 3 to 8 minutes. |
| Clear, Cloudy, Overcast, Light rain, Heavy rain, Storm, Fog, After the rain, Windy | That weather, everywhere. |

- Changes are gradual. Clouds gather before rain and stay until it has passed. Continuous takes a minute or more, and
  only goes to neighbouring kinds: a storm builds up through rain.
- Except in Original, roads take about half a minute to get wet and some minutes to dry. Light rain leaves them damp
  with few puddles.
- Fog lies on the ground: thickest at the coast, where one sees about 220 m, and thinner on the hills, about 330 m. What is
  near stays clearer than in even fog, so the road ahead can be read at speed. It is grey by day, warm towards a low sun,
  and at night the colour of the night sky, lighter at the horizon than overhead. Street lamps have a soft halo in it and
  headlights a short beam. It softens the sun and its shadows, and stays out of tunnels. Only the enhanced sky fades with
  it; the original's painted sky does not. Police and racers see as far as ever.
- After the rain, the sun comes through broken clouds over a drying road: puddles stay in its low spots, drops on the cars,
  and a low, thin haze lies over wet asphalt in the sun, none in shade or at night. No rain falls. In Continuous it only follows
  light rain, and the last of the water goes in about three minutes once the weather moves on.
- In windy weather, leaves and now and then a scrap of paper blow over the road. They lie still until a gust comes over,
  which also bends the trees and bushes that sway in the original, one after the other. Tyre smoke and dust
  drift along; the smoke of a mod's variant keeps its own way. A storm has most of this wind and heavy rain
  some, but wet leaves stick to the road. With Smoke Quality on Standard fewer than half the leaves are drawn. Wind has no effect on how a car drives.
- Continuous brings fog mostly between half past four and half past eight in the morning, and rarely at other hours.
- Trees dim along with the ground under clouds: the extra light that the enhanced sky and ground light gives leaves goes
  with the sun. In Original and in clear weather they keep it.
- A custom race can have a time and a weather of its own ([specs/custom-race.md](specs/custom-race.md), section 4).
- Career races and story scenes that set rain or an overcast keep their own, and fog makes room for them. Where a
  scene sets or gives back its overcast, the change is a cut: clouds, rain, fog, wind and the wet road are at once what
  they would grow to.
- The rows for clouds, rain and road below the choice still hold one thing by hand. Choosing a mode releases them.
- `environment settle` skips the change and shows the new weather at once, for tests and pictures.
- Continuous starts with the weather there is when it is chosen, and at the start of a session with clouds.
