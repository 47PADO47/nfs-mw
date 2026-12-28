# Parked car ground contact

[PC, install] A parked car is a scenery placement. A physical one has
a matching object spawner. Decorative cars may share a single solid
whose vertices already include the placements. The stock transforms can
leave tyres under or above the visible deck. One church car park has a
minivan buried to the hubs next to a correctly seated sedan.

[Enhancement] At stream time, measure the four tyre bottoms of parked
models. Use visible terrain and parking decks near their authored height,
with drivable collision as a fallback for individually placed cars.
Motionless cars can sit on lots outside road collision. Ignore shadows,
walls and faraway decks. Require four consistent samples. Preserve the
authored pose when the discrepancy is small or support is uncertain.

Fit one rigid correction per car. Keep the centre's horizontal position
and preserve the car's facing and scale. The same change must reach the
collision body before it is registered, all detail levels, reflections
and visibility bounds. For a decorative row, only move a whole isolated
car. Leave ambiguous groups intact. Never re-seat moving vehicles or a
prop after impact.

[Evidence and limits](../provenance/parked-cars.md)
