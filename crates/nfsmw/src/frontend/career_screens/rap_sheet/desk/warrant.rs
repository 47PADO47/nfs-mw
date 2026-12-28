//! The last page of the rap sheet (`RapSheetMain_ENDGAME.fng`, `docs/specs/career-rapsheet-2.md` section 3) for a look that
//! lays the rap sheet out itself: the record is gone through once more, page by page, down to a seventh row, the warrant,
//! which goes from the city to the whole country. Nothing is chosen on it: the page tells itself, at the pace of the
//! original's.

use super::sheets::{WARRANT_ICON, bare, facts, line, main, row, summary, with_icon, word};
use crate::career::Career;
use crate::frontend::career_screens::rap_sheet::pages::common::label_value;
use crate::ui::theme::{MenuEntry, MenuList, PartCard, Table, TableRow};

/// The texts of the page, by the hash of their labels: "> WARRANT", "ISSUES POLICE WARRANT", "CURRENT VEHICLE: BLUE BMW M3
/// GTR", "LAST SEEN: NORTH OUT OF ROCKPORT", "DETAILS: ...", "ISSUE LEVEL:" and "NATIONAL WARRANT ISSUED. ...".
const WARRANT: u32 = 0x5311_A529;
const HEADING: u32 = 0x7162_78E4;
const FACTS: [u32; 3] = [0x5933_C020, 0x7FB0_B3FE, 0xA5EE_C5B0];
const ISSUE_LEVEL: u32 = 0x75C9_7062;
const ISSUED: u32 = 0xB575_DC7B;
/// The levels, in the order the warrant goes through them: "> CITYWIDE", "> STATE", "> NATIONAL".
const LEVELS: [u32; 3] = [0xAD28_84CC, 0x764F_FE2B, 0x6B04_EE40];

/// What the page shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    /// The page of the record with this row.
    Page(usize),
    /// Who the warrant is for.
    Named,
    /// The warrant is out at this level.
    Level(usize),
    /// The warrant is out in the whole country.
    Issued,
}

/// The seconds each step comes at, from the package's scripts. When the mark starts down the rows, the first pause, follows
/// from a chain of texts and is an estimate.
const STEPS: [(f32, Step); 11] = [
    (0.0, Step::Page(0)),
    (2.3, Step::Page(1)),
    (3.1, Step::Page(2)),
    (3.6, Step::Page(3)),
    (4.1, Step::Page(4)),
    (4.6, Step::Page(5)),
    (5.1, Step::Named),
    (9.5, Step::Level(0)),
    (15.9, Step::Level(1)),
    (19.1, Step::Level(2)),
    (26.7, Step::Issued),
];
/// The second the page ends by itself.
pub const END: f32 = 32.1;

/// What the page shows `age` seconds after it opened.
pub fn step_at(age: f32) -> Step {
    STEPS.iter().rev().find(|(from, _)| age >= *from).map_or(Step::Page(0), |(_, step)| *step)
}

/// The page at `step`.
pub fn page(career: &Career, step: Step) -> MenuList {
    let card = match step {
        Step::Page(at) => {
            let mut list = main(career, at);
            list.entries.push(last(None));
            return list;
        }
        Step::Named => warrant(career, None),
        Step::Level(level) => warrant(career, Some(level)),
        Step::Issued => issued(career),
    };
    let mut list = main(career, usize::MAX);
    list.entries.push(last(Some(card)));
    list.selected = list.entries.len() - 1;
    list
}

/// The seventh row.
fn last(card: Option<PartCard>) -> MenuEntry {
    with_icon(row(bare(&word(WARRANT)), String::new(), card), WARRANT_ICON)
}

/// The warrant, and the levels it goes through once it is out at `level`.
fn warrant(career: &Career, level: Option<usize>) -> PartCard {
    let of_level = |(i, label): (usize, &u32)| TableRow {
        mine: Some(i) == level,
        ..line(bare(&word(*label)), String::new(), String::new())
    };
    let table = level.map(|_| Table {
        columns: [bare(word(ISSUE_LEVEL).trim_end().trim_end_matches(':')), String::new(), String::new()],
        rows: LEVELS.iter().enumerate().map(of_level).collect(),
    });
    let known = FACTS.map(|label| one_line(&word(label)));
    PartCard {
        name: word(HEADING),
        lines: std::iter::once(label_value("RAP_PLAYER_NAME", &career.alias)).chain(known).collect(),
        price: facts(career),
        table: table.unwrap_or_default(),
        ..PartCard::default()
    }
}

/// The end of it: the warrant is national, over the record it is for.
fn issued(career: &Career) -> PartCard {
    let text = word(ISSUED);
    let mut lines = text.split(BREAKS).map(|line| line.trim().to_owned()).filter(|line| !line.is_empty());
    let name = lines.next().unwrap_or_default().trim_end_matches('.').to_owned();
    PartCard { name, lines: lines.collect(), ..summary(career) }
}

/// How the game's texts break a line.
const BREAKS: [char; 2] = ['^', '\n'];

/// A text the package breaks for its own width, in one line.
fn one_line(text: &str) -> String {
    let words = text.split(|c: char| c.is_whitespace() || BREAKS.contains(&c));
    words.filter(|word| !word.is_empty()).collect::<Vec<_>>().join(" ")
}

#[cfg(test)]
mod tests {
    use super::super::sheets::tests::{card, career};
    use super::*;

    #[test]
    fn the_page_goes_down_the_record_to_the_warrant() {
        let at = |age| step_at(age);
        assert_eq!([0.0, 2.5, 5.0].map(at), [Step::Page(0), Step::Page(1), Step::Page(5)]);
        assert_eq!([6.0, 10.0, 16.0, 20.0].map(at), [Step::Named, Step::Level(0), Step::Level(1), Step::Level(2)]);
        assert_eq!([27.0, END].map(at), [Step::Issued; 2]);
        assert!(STEPS.windows(2).all(|pair| pair[0].0 < pair[1].0), "in order");
    }

    #[test]
    fn every_step_reads_its_own_row_aloud() {
        let career = career();
        for (_, step) in STEPS {
            let list = page(&career, step);
            let row = match step {
                Step::Page(row) => row,
                _ => 6,
            };
            assert_eq!((list.entries.len(), list.selected), (7, row), "{step:?}");
            assert!(card(&list, row).is_some(), "{step:?} has a sheet");
            assert_eq!((0..7).filter(|&row| card(&list, row).is_some()).count(), 1, "{step:?}");
        }
    }

    #[test]
    fn the_warrant_names_the_player_and_marks_the_level_it_is_out_at() {
        let career = career();
        let sheet = |step| card(&page(&career, step), 6).cloned().expect("a sheet");
        let named = sheet(Step::Named);
        assert!(named.lines[0].contains("Rick"), "{:?}", named.lines);
        assert!(named.table.rows.is_empty(), "no level yet");
        let marks = |level| sheet(Step::Level(level)).table.rows.iter().map(|row| row.mine).collect::<Vec<_>>();
        assert_eq!(marks(0), [true, false, false]);
        assert_eq!(marks(2), [false, false, true]);
    }

    #[test]
    fn a_text_broken_for_the_package_is_one_line() {
        assert_eq!(one_line("DETAILS: ^SHOULD BE \nCAUGHT."), "DETAILS: SHOULD BE CAUGHT.");
    }
}
