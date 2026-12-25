//! What the garage's pages show, as data for a theme that lays them out itself (`MenuStyle::Shop`): how each row stands
//! with the car, and, on the selected one, the money and what is known of the part. The inbox and the lists of races
//! (`MenuStyle::Tracks`) are pages of the same kind: rows with marks, filters over them and a card about the selected one.

use super::{CarFact, MenuIcon};

/// A row of a garage page: a page of parts, or a part. The entry's label is its name.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PartRow {
    /// Whether it is a part to choose, not a page to open: its row then stands on a slat.
    pub part: bool,
    pub mark: PartMark,
    /// Whether the career has just unlocked it, or something on its page.
    pub new: bool,
    /// What it costs, at the end of a row of the cart.
    pub price: String,
    /// The colour of a swatch of a paint page.
    pub colour: Option<[u8; 3]>,
    /// What the page says while the row is selected. Only the selected row has it.
    pub card: Option<Box<PartCard>>,
}

/// How a part stands with the car.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum PartMark {
    #[default]
    None,
    /// The car has it.
    Installed,
    /// It is in the cart, not paid for yet.
    InCart,
    /// The career has not unlocked it.
    Locked,
    /// The event was won.
    Won,
}

/// What a garage page says besides its rows.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PartCard {
    /// The heading of the card: the part, or the car. An empty one is no card.
    pub name: String,
    /// What is known of the part, a sentence each.
    pub lines: Vec<String>,
    /// Why it cannot be had: what unlocks it, or what refuses it.
    pub refusal: Option<String>,
    /// The bars with the part fitted, `[top speed, handling, acceleration]`, and those of the car as it is.
    pub ratings: Option<[f32; 3]>,
    pub installed: Option<[f32; 3]>,
    /// The price and what the old part brings back.
    pub price: Vec<CarFact>,
    /// The money: the cash, and what the cart comes to.
    pub wallet: Vec<CarFact>,
    /// What left and right step through (families of spoilers, sizes of rims, colours of decals), and which one is open.
    pub filters: Vec<String>,
    pub filter: usize,
    /// The map of a race, once it is loaded, and the part of it in view.
    pub map: Option<MenuIcon>,
    /// The lines of a page of the rap sheet.
    pub table: Table,
}

/// A small table: what is counted, and one or two figures about it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Table {
    /// The names of the columns, empty when the rows speak for themselves.
    pub columns: [String; 3],
    pub rows: Vec<TableRow>,
}

/// A row of a [`Table`]: what it is about, and its figures at the middle and at the end. An empty string is an empty cell.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct TableRow {
    pub cells: [String; 3],
    /// Whether the row is the player's own.
    pub mine: bool,
}
