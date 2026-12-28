# PC racer matching and adaptive results

The PC executable was identified by SHA-256
`80774c2e5d619b4f120b48d4462896fd504c263399d203a238769cffde1d253c`.
This note records observations and formula inputs. No original implementation is shipped.

- The PC grid setup at `0x0061DBE0` finds candidates from the maximum driver
  ratings (`0x0060D580`). The caller requests three. The selection at
  `0x0061D8E0` raises each upper bound by 0.2, intersects the ranges
  (`0x00684610`), filters via the vehicle flag `0x6DF0ABFE`, shuffles with
  full-range swaps and cycles the returned list. Exact random sequence and
  original enumeration order are unverified in the remake.
- The racer factory and vehicle upgrade matcher are described in
  [race play path](race-play-path-parity.md). Two PC runs of the first
  Blacklist sprint with a stock Punto requested [1, 1, 1] for the three AI
  cars, a GTI, A4 and Punto. All three matches succeeded. The player received
  no request. The measured AI peak powers were 608.23, 707.61 and 538.08 hp.
  The player's was 175.65 hp. The race action still limited all three to
  73.65 m/s and the same two grip values as the player, with no usable nitrous.
- `0x00408E30` reads character skill and applies the two tables.
  `0x005DC1A0` synchronizes the signed profile word and `0x005DC180`
  returns it only in career context. The same two runs read zero for each
  character, 26869 in the profile and 0.82000184 in the race. Each computed
  base skill was 0.41000092. The corresponding saved word was at file
  offset `0x403D`. The loader at `0x005AC950` and setter at `0x005DB470`
  confirm the setting offset and signed scale.
- The result calculation at `0x005FF2E0` is used at finish, finalization,
  knockout, restart and player vehicle loss. Its ramps return zero to one.
  The surrounding limits of minus one and one belong to the result clamp.
  The race-parameter getter at `0x005FC320` reads `NoPostRaceScreen`.
  In the captured close win the nearest rival was at 98.833 percent over
  5556.17 metres. The bonus stayed 26869. The finish handler set the latch,
  and subsequent finalization did not write the value again. Other branches
  are based on PC code until independently measured.

See [the resulting specification](../specs/career-racer-matching.md).

In a stock career circuit with a Punto the three normalized player readings
were 0, 0.046875 and 0.075. The eligible set before shuffling contained A4,
A3, TT, GTI, Cobalt SS, Punto and IS300. The 6821.78 metre circuit had the
player at 98.197815 percent when an opponent finished first. The stored
word changed from 26869 to 19695, as predicted by the loss branch. Later
finish and finalization calls left it alone. A six-opponent PC quick race
chose GTI, CTS and Cayman S and then repeated those three in the same order.
The eligibility list included the road M3 GTR, independent of car-lot sales.
