# Custom HUD: the garage's pages of parts

How the Custom look draws the pages the original shows as a strip of icons: the garage's main page, the categories, the
brands of rims, the groups of vinyls, the places of decals, the parts themselves, the paint, the cart and My Cars. What the pages do is unchanged and
specified in [../garage-game-ui.md](../garage-game-ui.md), [../garage-shop.md](../garage-shop.md) and
[../garage-part-order.md](../garage-part-order.md).

The gauges and their colours keep `CustomHUD.fng`, whose sample shows the chosen gauge. Numbers keep their
package too, until they are laid out here. Add Car is a car select ([car-select.md](car-select.md)).

## 1. The data

A page publishes a `MenuList` of the style `Shop`. Every entry carries a `PartRow` (`ui/theme/part_card.rs`): whether it is
a part or a page, how the part stands with the car (installed, in the cart, locked) and whether the career has just
unlocked it. The marks of the parts come from the same tables as the original's status markers; unlike the original, every
row shows its own, not only the selected one. The selected row also carries the `PartCard`: the money, the filters, and what
is known of the part.

`ListScreen::Garage` is true under Custom only. The screens take the slot `Garage` (46); a page that publishes no list
keeps its package and takes no slot. The page is made again only when the selection, the cart, the cash or the notice
changes.

## 2. The layout

The list stands down the left like every other menu, as the garage's cameras leave the car at the right.

- **Pages** are rows with the game's icons. **Parts** are rows on slats, without icons (the original gives all parts of a page
  the same one), with their mark at the end: a tick, a cart or a padlock. A page or part that was just unlocked says "New".
- **Filters** (families of spoilers, sizes of rims, black and white decals) stand in one line over the rows, between two
  chevrons, with the open one in the accent.
- **Money** at the top right: the cash and, when the cart is not empty, what it comes to. The backroom shows the markers the
  page takes. An amount above the cash is in the danger colour.
- **The card** at the lower right: the part's name and mark, why it cannot be had, the package's description, the bars with
  the part fitted against the car as it is, and the price with the trade-in. It stands on the hints and grows upwards. The
  main page and the performance categories show the car's bars there; the other pages of pages have no card.

### Paint

A paint page is a `MenuList` of the style `Palette`: its entries have a colour and no label. The colours stand as swatches,
eight beside each other, where the other pages have their rows, under the same title, filters, money and card. The filters
are the finishes of the car's paint, or the colours of a vinyl. The selected swatch grows out of the grid in a frame of the
accent. A tick marks the colour the car has, a cart the one in the cart, in black or white, whichever reads on the colour.
The card names the colour in the game's words, or by its finish when the game has no name for it.

### The cart

The rows are what the cart changes, each with its price at its end; the card adds what the old part brings back. An item
that is taken out stays, dimmed, until the player leaves the page, and the totals follow at once. The backroom names no
prices and counts the markers of the page's section.

### My Cars

The player's cars are rows, with "Add a car" below them while there is room. The card has the selected car's name, maker
and bars. The page starts scrolling when the selection passes the middle.

### Performance tuning

A settings page: the open profile as a section's name, then the seven sliders, each a balance of five steps to either side
of a middle mark with the signed number beside it. The card at the right always has the game's help on the selected slider,
so the page has no help panel. A press of the pointer on a balance sets it there; the triggers change the profile.

### Questions

Checkout, delete, leave, not enough cash and maximum performance publish the `Dialog` list of [menus.md](menus.md), under
every look that draws lists.

## 3. Input

Up and down move the selection (the package gets Left and Right, so its sounds and its repeat stay). Left and right step
through the filters, as the triggers do. The pointer selects a page by passing over it; a part is fitted only when it is
pressed, and a second press puts it in the cart, so a pointer on its way does not change the car.

On a paint page left and right go to the next colour, up and down to the next row, and only the triggers step through the
filters. In the cart a press of the pointer takes the item out or puts it back.
