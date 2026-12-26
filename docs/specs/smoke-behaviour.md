# How tyre smoke behaves around cars and at night

Written before implementation, 2026-12-25. Own design on top of `tire-effects.md`
and `high-quality-smoke.md`; it applies to Standard and High. A mod's smoke variant
keeps its own behaviour. Observed in recordings of the original: a standing burnout
lays thin, see-through smoke low behind the driven wheels, no brighter than the road
it hangs over, and the windows stay clear. These are observations, not measured values.

- A spinning tyre of a standing car throws its puffs back along the road (1.5 to 2.5 m/s,
  less for a tyre that slides sideways, gone at 9 m/s of road speed). The throw dies in
  the air; the rise starts low (0.15 m/s) and grows to 0.55 to 0.9 m/s. A standing car's
  puffs have half the opacity of a moving one's.
- Below 1.5 m/s a wheel that turns backwards while the car is not in reverse is turned by the
  brake that holds it, as the front wheels of a standing burnout can be for a moment. It lays
  no smoke. The wheel itself and its marks are unchanged.
- Every car within 40 m of the player, and the player's own, has a box from its body
  dimensions. A puff keeps three quarters of its radius away from it. It is pushed to the
  nearest side or end, at most 3 m/s, never up through the roof. A puff that would still
  hang in the cabin fades out until it is clear.
- By day the colour is unchanged. At night it keeps half to two thirds of it, bluer
  than by day and a little lighter than the road, plus nearby
  street lamps, red behind a car's tail lamps and warm white ahead of its head lamps,
  never above the day colour. Smoke colour options are lit the same way.
- High fades old puffs over a longer distance where they meet the scene (0.3 m when born
  to 0.7 m), so no hard line shows at a wheel or pillar.

Not covered: the shade of buildings by day, walls and other scenery, trailers. The work
is one box test per puff and car in each step; particle counts and budgets are unchanged
and the result stays deterministic for fixed steps.
