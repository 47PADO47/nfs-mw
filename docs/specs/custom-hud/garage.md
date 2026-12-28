# Custom HUD: the garage's pages of parts

How the Custom look draws the pages the original shows as a strip of icons: the garage's main page, the categories, the
brands of rims, the groups of vinyls, the places of decals, the parts themselves, the paint, the cart and My Cars. What the pages do is unchanged and
specified in [../garage-game-ui.md](../garage-game-ui.md), [../garage-shop.md](../garage-shop.md) and
[../garage-part-order.md](../garage-part-order.md).

Showcase uses the [inspection overlay](car-select.md#showcase) in Custom and keeps its package in Original and Remastered.
The race number is a page of parts whose rows are the values of a digit, 9 on top so that up
counts up as in the package, and whose tabs are the two digits (`garage_ui/numbers/page.rs`). The gauges are not offered (section 2). Add Car is a car select ([car-select.md](car-select.md)).

## 1. The data

A page publishes a `MenuList` of the style `Shop`. Every entry carries a `PartRow` (`ui/theme/part_card.rs`): whether it is
a part or a page, how the part stands with the car (installed, in the cart, locked) and whether the career has just
unlocked it. The marks of the parts come from the same tables as the original's status markers; unlike the original, every
row shows its own, not only the selected one. The selected row also carries the `PartCard`: the money, the tabs, and what
is known of the part.

`ListScreen::Garage` is true under Custom only. The screens take the slot `Garage` (46); a page that publishes no list
keeps its package and takes no slot. The page is made again only when the selection, the cart, the cash or the notice
changes.

## 2. The layout

The car is what these pages are about, so everything else is small and stands at the edges (`menu/garage.rs`). The camera
moves the car a little to the right (`CameraRig::make_room`, half of what the main menu asks).

- **Rows** stand down the left, two thirds the size of the other menus' and as wide as the longest name of the page, up to
  a limit past which a name is cut. A row has no ground of its own; its words have a dark edge, which keeps them readable on
  a bright car. Only the selected one stands on the slab. **Pages** have the game's icons, **parts** have none (the original
  gives all parts of a page the same one). The mark stands right after the name: a tick with "Installed", a cart with "In
  cart", or a padlock. A page or part that was just unlocked says "New".
- **Tabs** (families of spoilers, sizes of rims, colours of decals) stand between the title and the rows, see
  [menus.md](menus.md) section 2.
- **Money** at the top right: the cash and, when the cart is not empty, what it comes to. The backroom shows the markers the
  page takes. An amount above the cash is in the danger colour.
- **The corner** under the money, clear of the car, says only what the row does not: the price with the trade-in, why a part
  cannot be had, the package's description, and three small bars with the part fitted against the car as it is. The main
  page and the performance categories show the car's name and bars there; the other pages of pages say nothing.
- **Shades:** one behind the rows that runs out just past them, a thin one along the top and one along the foot, and a soft one
  behind the bars and the words in the corner, where the sky or the floor can be as bright as they are.
  The rest of the picture is as the game renders it.

### Paint

A paint page is a `MenuList` of the style `Palette`: its entries have a colour and no label. The colours stand as swatches,
eight beside each other, where the other pages have their rows, under the same title, tabs, money and corner. The tabs
are the finishes of the car's paint, or the colours of a vinyl. The selected swatch grows out of the grid in a frame of the
accent, and the grid keeps enough room above for it not to touch the tabs. A tick marks the colour the car has, a cart the
one in the cart and a small padlock one the career has not unlocked, in black or white, whichever reads on the colour. A dot
with a dark edge in the swatch's top right corner marks a colour the career has just unlocked. The corner names the colour in
the game's words, or by its finish when the game has no name for it, with NEW before the name of a new one, and says what
unlocks a locked one.

Many paints of the game share one colour and differ only in how it changes over the body: a pearl has another colour at a
grazing angle, a candy is dark to the front and glows in the shine, a chrome mirrors, a matte does not shine. A swatch shows
that with the paint's own values (`Paint::shades`, from its light material): the colour to the front runs to the one at a
grazing angle, a streak has the colour and the strength of the shine, and a mirror has a horizon. The order stays the game's.

### The gauges

The Custom HUD draws its own gauges, so a bought one changes nothing on it. Under Custom the Visual page and the backroom's
leave the **Custom Gauges** entry out, with its place among the "New" markers (`Model::lists_gauges`). A player with a gauge
marker still finds it in the backroom, the only place that takes one, with "Seen with the Original UI" under it. The look is one
setting for the menus and the HUD, so there is no Custom menu over a HUD that draws them. What was bought stays on the car
and in the save, and shows again under the other looks.

### The cart

The rows are what the cart changes, each with its price at its end; the corner adds what the old part brings back. An item
that is taken out stays, dimmed, until the player leaves the page, and the totals follow at once. The backroom names no
prices and counts the markers of the page's section.

### My Cars

The player's cars are rows, with "Add a car" below them while there is room. The corner has the selected car's name, maker
and bars. The page starts scrolling when the selection passes the middle.

### Performance tuning

A settings page: the open profile as a section's name, then the seven sliders, each a balance of five steps to either side
of a middle mark with the signed number beside it. The card at the right always has the game's help on the selected slider,
so the page has no help panel. A press of the pointer on a balance sets it there; the triggers change the profile.

### Questions

Checkout, delete, leave, not enough cash and maximum performance publish the `Dialog` list of [menus.md](menus.md), under
every look that draws lists. The tuning page's two (the changes are dropped, the save failed) run on `InGameDialog.fng`: only
the look that draws the garage's pages takes them over, the others keep that package.

## 3. Input

Up and down move the selection (the package gets Left and Right, so its sounds and its repeat stay). Left and right step
through the tabs, as the triggers do. The pointer selects a page by passing over it; a part is fitted only when it is
pressed, and a second press puts it in the cart, so a pointer on its way does not change the car.

On a paint page left and right go to the next colour, up and down to the next row, and only the triggers step through the
tabs. In the cart a press of the pointer takes the item out or puts it back.
