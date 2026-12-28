//! The car a car select shows, as data for a theme that lays the screen out itself (`MenuStyle::Showroom`): the car's
//! place in its list, its bars, and what the career knows of it. The entry's label is the car's name.

use super::MenuIcon;

/// One car of a car select.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct CarCard {
    /// The maker, as written for the screen. Empty when it is not known.
    pub maker: String,
    /// Which car of its list it is, from 1, and how many the list has. Both 0 for an empty list.
    pub place: usize,
    pub count: usize,
    /// The bars, `[top speed, handling, acceleration]`, each from 0 to 1.
    pub ratings: Option<[f32; 3]>,
    /// The car it is measured against, when that says something: the player's own car beside one for sale.
    pub against: Option<CarRival>,
    /// Short facts: the price, the bounty, the cash.
    pub facts: Vec<CarFact>,
    /// The impound strikes the car has, and how many it can take.
    pub strikes: Option<(u8, u8)>,
    pub heat: Option<CarHeat>,
    /// Whether the police hold the car.
    pub impounded: bool,
    /// Why the car cannot be taken yet. An empty sentence locks it without a reason.
    pub locked: Option<String>,
    /// The lists of the screen that up and down step through, and which one is open. Empty for a screen with one list.
    pub tabs: Vec<String>,
    pub tab: usize,
    /// The race that is offered with the car, for a screen that draws both (Quick Play's brief). `place` then counts the
    /// draws.
    pub race: Option<CarRace>,
}

/// The race offered with a car.
#[derive(Clone, Debug, PartialEq)]
pub struct CarRace {
    /// The picture and the name of its kind.
    pub icon: MenuIcon,
    pub kind: String,
    pub track: String,
    /// Its length, laps and opponents.
    pub facts: Vec<CarFact>,
}

/// The car another one is measured against.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct CarRival {
    pub name: String,
    pub ratings: [f32; 3],
}

/// A short fact about a car.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
pub struct CarFact {
    pub name: String,
    pub value: String,
    /// Whether it stands in the player's way: a price above the cash.
    pub short: bool,
}

/// The heat meter of a car: its level, and the ten steps to the next.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct CarHeat {
    pub level: u8,
    pub steps: [HeatStep; 10],
}

/// One step of the heat meter.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum HeatStep {
    #[default]
    Off,
    /// Heat the car is about to lose.
    Cooling,
    On,
}
