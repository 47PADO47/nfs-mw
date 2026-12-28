# Challenge police placement

2026-12-16. [Behavioral spec](../specs/ai-pursuit-scripted-spawning.md#challenge-opening).

- The owned original-style and modded PC installs agree on the finale's ordered
  six marker placements and model. Both installations contain 37 gameplay
  collections with 214 marker references in total. The reader uses each race's
  own keys and model. The player supplies the installation at runtime.
- The challenge's pre-race script is documented in
  [career scripts](../specs/career-scripts-events.md#61-challengerace-and-milestonerace-verified).
  The CC0 [dbalatoni13/nfsmw](https://github.com/dbalatoni13/nfsmw) reconstruction
  of `AICopManager` describes request order, blocked retries, ground placement
  and pursuit attachment. Read only for behavior.
- A private modded PC 1.3 career recording contained six joins from the scripted
  placement caller in the opening of the finale. Probe errors occurred during
  the transition. As independent checks, all six horizontal positions agree
  with the corresponding ordered marker to within 1 cm, yaw agrees within
  0.01 degree, and the same six identities have the pursuit goal after the
  errors stopped. The independent race stream identifies all six by their
  vehicle and AI handles, with source keys matching the installed model.
  All six joins reported zero speed.
- The ignored installed tests `installed_challenge_cop_markers` and
  `installed_challenge_fleet_uses_the_finales_six_markers_before_reinforcements`
  exercise the public reader and headless race start, respectively. With
  original-style PC data the six observed cars matched the recording in
  order, model and initial speed. The largest horizontal difference was
  under 1 mm and the largest yaw difference under 0.003 degree. Body origins
  were about 4 cm higher. The placement adapter uses a central ground sample.
  Per-wheel seating and the exact activation spacing remain separate questions.

No executable code, captured coordinates, private logs or extracted game
resources are included in the implementation.
