# Tyre marks from nearby vehicles

## PC behaviour

The tyre effects update also runs for other cars. For a car outside the local views,
a recent visible submission and a camera distance of at most 80 metres gate the
grounded wheel effects. A slipping wheel may leave marks. The car need not be a racer.
Ending a strip and clearing previously drawn road marks are different operations.
Restart clears the whole set.

## Host mapping

Use the main view and a conservative test of the vehicle bounds against its frustum.
Only live physics tyres qualify. A remote approximation or a cutscene override has
no reliable road contact. Use the same projected wheel contact, material, skid intensity,
width, lifetime and style as a driven car. The original and host slip inputs have not
been calibrated against the same slide.

Keep one strip endpoint per actor identity and wheel. Disconnect missing samples, so
a car which moves off camera, leaves, or gets reordered cannot bridge to another car.
Completed marks remain in the shared bounded road buffer, aged once by the lead drive,
including after their car disappears. Reset, section unloading and disabling marks
also discard the relevant endpoints. Smoke does not control marking.

See [PC observations](../provenance/actor-tyre-marks.md).
