# Custom HUD: the car selects

How the Custom look draws the four screens that run on `Car_Select.fng`. What the screens do is unchanged and specified
elsewhere: [../busted-aftermath.md](../busted-aftermath.md) (the career's), [../career-car-lot.md](../career-car-lot.md),
[../custom-race.md](../custom-race.md) and the garage's Add Car. This file is about how they look and are pointed at.

## 1. The data

A screen publishes a `MenuList` of the style `Showroom` with one entry: the car's written name (`car_names.rs`) with a
`CarCard` (`ui/theme/car_card.rs`). The card holds the maker, the car's place in its list, the three bars, and what the
screen knows besides:

| Screen | Facts | Also |
|---|---|---|
| Career car select | bounty and fines, or the release cost and the cash of a car the police hold; the markers that could help, when the player has any | strikes, heat, the stamp |
| Car lot | the price (in the danger colour above the cash) and the cash | the lock's sentence; the bars are measured against the car the player drives. The cars for sale are the only list, as in the original; own cars are sold in the career car select |
| Custom race | the rival a Blacklist car belongs to | the five lists; the lock's sentence; the empty list's sentence |
| Add Car | | why a car cannot be added |

`ListScreen::Cars` is true under Custom only. The package keeps running underneath, with its sounds and its leave
messages, and is not drawn.

## 2. The layout

The car has the middle of the picture. Only the foot and the head of the screen are darkened, and the left side when there
are lists.

- **Head, left:** the title. Under it the lists as tabs ([menus.md](menus.md) section 2) when the screen has more than one:
  the shoulder buttons step through them, and up and down as in the original.
- **Sides:** an arrow at each side when there is more than one car. Left and right step through the cars. The arrow that was
  pressed jumps and lights up.
- **Foot, left:** the car's place ("3 / 14") and its maker, the name in the stencil, and the facts in a row. The name comes
  in from the side the player went, also when the list goes round.
- **Foot, right:** the bars in the original's order (top speed, acceleration, handling), 24 cells each. They run from the
  last car's values to this one's. Measured against another car, the cells between the two are green where the shown car is
  better and red where it is worse, with a mark at the other car's end.
- **The hints** are the original's. The lot where a career buys its first car has no way back, so it offers Accept and
  Showcase alone; the package moves its Back button off the screen there.
- **A locked car** is named in a dimmer white, with a "locked" tag and the sentence above the name.
- **A car the police hold** has the stamp across it, which comes down a moment after the car is shown.

Everything scales with the text size and stays in the content box on a wide window. With motion reduction nothing slides,
runs or jumps.

## 3. Quick Play's brief

`Quick_Race_Brief.fng` ([../quick-play.md](../quick-play.md)) draws a car and a race together, so its page is this one with
the race beside the car (`CarCard::race`, `ListScreen::Brief`, `frontend/quick_play/page.rs`, `menu/brief.rs`):

- **Under the title:** the picture of the kind of race, its name, the track's name, and the length, the laps and the
  opponents.
- **The foot** as above, without a place: there is no list to step through, and no arrows.
- Another draw brings the race and the car in again. The hints are the original's, in the order of every
  Custom page: Accept, Randomize, Back.

## 4. The pointer

A press on an arrow steps, a press on a list opens it (`showroom::row_at`, `frontend/car_card.rs`). The pointer passing over
a part does nothing, since it would change the car on its way to something else. The hints at the foot are pressed as on
every menu.

## Showcase

**[host]** In Custom, the garage, the car lot and Custom Race share a view of the car with just the
maker and model at the lower left and the binding-aware View Car, Zoom and Back controls at the foot.
The car fills the stage. There are no browser rows, list arrows, counter, ratings or package brackets.
The original interface and a mod theme keep their authored layouts. The garage can show the current
unsaved preview, including during career customization. The lot retains its selected row and room.
