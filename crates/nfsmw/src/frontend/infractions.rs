//! The infractions screen (`Infractions.fng`): the ticket the player gets after a bust in free roam, with the fines due
//! and the two ways to pay (`docs/specs/busted-sequence.md` sections 6.3 and 7). The flow opens it with the chase's
//! [`Ticket`] (`Screens::open_with`). A payment sends `Command::PayBust`; the bust takes it and the game goes back to
//! free roam. In career mode the ticket also shows the car's infractions from earlier chases, the cash and the stock of Get
//! Out of Jail Free markers. The career's first ticket gives four markers and explains the two payments.
//!
//! A look that draws the results itself (`Cx::screen_list_look`) shows the ticket as a page of its own: the total, a line
//! for each offence with its fine, and the two payments. The package keeps the focus and the presses in both.

use blackbox_feng::ids::{PAD_LEFT, PAD_RIGHT};
use blackbox_pursuit::Infraction;
use blackbox_text::label_hash;
use nfsmw_career::economy::fine_of_counters;
use nfsmw_career::economy::infractions_screen::{FIRST_VISIT_MARKERS, first_visit};
use nfsmw_career::economy::markers::MarkerKind;

use super::confirm::{Alert, Look};
use super::ids::INIT_COMPLETE;
use super::logic::{Command, Cx, Footer, ListScreen, Pick, ScreenLogic};
use super::pursuit_pages::{self, Line, Mark};
use crate::career::Career;
use crate::i18n::{self, fmt::grouped, t};
use crate::ui::theme::{Headline, MenuEntry, MenuList, MenuValue};
use crate::ui::{Text, UiAssets};

/// Objects of `Infractions.fng` by name hash (its dump, `nfsmw dump-screen`). The ticket's values: this chase's infraction
/// count and fines, the unserved count and fines (0 outside career mode), and the total due.
const VIOLATION: u32 = 0x72ec_6e9c;
const PURSUIT_COUNT: u32 = 0xb967_f64d;
const PURSUIT_FINES: u32 = 0xbd66_334a;
const UNSERVED_COUNT: u32 = 0x5344_f2a6;
const UNSERVED_FINES: u32 = 0xa4c7_9522;
const TOTAL: u32 = 0x854a_f1f4;
/// The cash in hand, with its caption, and the two objects with the number of markers.
const CASH: u32 = 0x1930_b057;
const CASH_CAPTION: u32 = 0x31b0_d166;
const MARKER_COUNTS: [u32; 2] = [0x5b87_5870, 0xea8a_ecd9];
/// The "Pay with Marker" text, the marker's picture and its count, grey while the player has no marker.
const MARKER_OBJECTS: [u32; 3] = [0xf936_3f30, 0x6b69_73c1, 0x39f1_1e5c];
/// Their script for a payment that is not possible.
const GREY: u32 = 0x0016_3c76;
/// What the first ticket of a career tells: settle every infraction, with cash or with a marker.
const FIRST_VISIT_HELP: u32 = 0x9c14_b5f1;
/// The two payment buttons, by GUID: the holders take the focus and send the press. Cash is on the right, Marker on the
/// left (the package's left and right moves).
const CASH_HOLDER: u32 = 0x000f_72c2;
const MARKER_HOLDER: u32 = 0x000f_70e8;
// The package posts nothing to the game when a payment button is pressed: its two game responses only forward the
// pad's left and right moves (`PAD_LEFT`, `PAD_RIGHT`). The press is the button's own `BUTTON_PRESSED` (the original
// handler tells the buttons apart by their name hashes `0xb8a7c6cc` for Marker and `0xb8a7c6cd` for Cash, which belong
// to the holders above), so the logic listens for it through `ScreenLogic::pressed`.

/// The language labels of the violation line's header (`MW_VIOLATION_HEADER`) and of no offence (`COMMON_NONE`).
const VIOLATION_HEADER: u32 = 0xD3B0_5B5F;
const NONE: u32 = 0x8CDC_3937;

/// The chase's bill: each infraction with its fine (in HUD order) and the markers the player has. In career mode it also
/// carries the car's infractions from earlier chases with their fines, and the cash; outside it those read 0 and `None`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Ticket {
    pub lines: Vec<(Infraction, u32)>,
    /// Get Out of Jail Free markers in stock.
    pub markers: u32,
    /// The car's unserved infractions of earlier chases, counted (every kind's count, not the kinds).
    pub unserved_count: u32,
    /// The fine of those infractions, saturating.
    pub unserved_fines: u32,
    /// The cash in hand; `None` outside career mode.
    pub cash: Option<u32>,
    /// The career's first ticket: it opens with the help on top.
    pub first: bool,
}

impl Ticket {
    /// A ticket for `nfsmw view-screen`: a career's, with three offences and fines from earlier chases.
    pub fn sample() -> Ticket {
        Ticket {
            lines: vec![
                (Infraction::Speeding, 150),
                (Infraction::RecklessDriving, 500),
                (Infraction::ResistingArrest, 750),
            ],
            markers: 2,
            unserved_count: 4,
            unserved_fines: 1_850,
            cash: Some(24_500),
            first: false,
        }
    }

    /// Opens the ticket of a bust in career mode (`docs/specs/career-economy-flows.md` 6.1): the first one of a career
    /// gives four markers to a player who holds none. The chase is on the car's record already, so its lines come off the
    /// record's infractions. A car with no career record owes nothing for earlier chases.
    pub fn open_in_career(lines: &[(Infraction, u32)], career: &mut Career) -> Ticket {
        let first = first_visit(&mut career.settings);
        if first && career.markers.count(MarkerKind::JailFree) == 0 {
            career.markers.add(MarkerKind::JailFree, u32::from(FIRST_VISIT_MARKERS));
        }
        let chase = Ticket { lines: lines.to_vec(), ..Ticket::default() };
        let settings = &career.settings;
        let (unserved_count, unserved_fines) = match career.stable.career_for_handle(settings.car_handle) {
            Some(record) => {
                let fines = u32::try_from(fine_of_counters(&record.unserved)).unwrap_or(u32::MAX);
                (record.unserved_total(), fines)
            }
            None => (0, 0),
        };
        Ticket {
            markers: career.markers.count(MarkerKind::JailFree),
            unserved_count: unserved_count.saturating_sub(u32::try_from(lines.len()).unwrap_or(u32::MAX)),
            unserved_fines: unserved_fines.saturating_sub(chase.fines()),
            cash: Some(settings.cash),
            first,
            ..chase
        }
    }

    /// The fines of every line, saturating.
    pub fn fines(&self) -> u32 {
        self.lines.iter().fold(0u32, |sum, (_, fine)| sum.saturating_add(*fine))
    }

    /// The total on the bill, which cash pays: this chase's fines and those of earlier chases.
    pub fn total_due(&self) -> u32 {
        self.fines().saturating_add(self.unserved_fines)
    }

    /// The line on the ticket that names the offences after the "Violation:" header, or says none, in the language's
    /// own words.
    fn violation_text(&self) -> String {
        let header = i18n::game_or_error(VIOLATION_HEADER);
        let names: Vec<String> = self.lines.iter().map(|(offence, _)| i18n::game_or_error(label(*offence))).collect();
        violation_line(&header, &names, &i18n::game_or_error(NONE))
    }
}

/// The header followed by the offences, comma separated, or by `none` when there is no offence.
fn violation_line(header: &str, names: &[String], none: &str) -> String {
    if names.is_empty() {
        return format!("{header} {none}");
    }
    format!("{header} {}", names.join(", "))
}

/// The language label of the infraction's name, the pursuit HUD's and the busted screens' `INFRACTION_*`
/// (`docs/specs/career-text.md` section 6.3; mask `0x01` is `INFRACTION_SPEEDING`, mask `0x02` `INFRACTION_RACING`).
pub fn label(infraction: Infraction) -> u32 {
    let key = match infraction {
        Infraction::Speeding => "INFRACTION_SPEEDING",
        Infraction::Racing => "INFRACTION_RACING",
        Infraction::RecklessDriving => "INFRACTION_RECKLESS_DRIVING",
        Infraction::Assault => "INFRACTION_ASSULTING_OFFICER",
        Infraction::HitAndRun => "INFRACTION_HITNRUN",
        Infraction::DamageToProperty => "INFRACTION_PROPERTY_DAMAGE",
        Infraction::ResistingArrest => "INFRACTION_RESISTING_ARREST",
        Infraction::OffRoad => "INFRACTION_OFFROAD",
    };
    label_hash(key)
}

/// An amount as the ticket shows it, grouped by thousands ("20,000" in English).
fn amount(value: u32) -> String {
    grouped(i64::from(value))
}

/// Shows a [`Ticket`] and answers the payment buttons.
pub struct InfractionsLogic {
    ticket: Ticket,
    /// Whether the marker has the focus, else the cash.
    marker: bool,
    /// Whether the look in use draws the ticket itself.
    listed: bool,
}

impl InfractionsLogic {
    pub fn new(ticket: Ticket) -> Self {
        Self { ticket, marker: false, listed: false }
    }

    /// Makes the button of a payment the current one.
    fn choose(&mut self, cx: &mut Cx, marker: bool) {
        self.marker = marker;
        let holder = match marker {
            true => MARKER_HOLDER,
            false => CASH_HOLDER,
        };
        focus(cx, holder);
    }

    /// The ticket's lines: each offence with its fine, and the fines of earlier chases as one.
    fn lines(&self) -> Vec<Line> {
        let line = |label: String, fine: u32| Line { label, value: Some(amount(fine)), mark: Mark::None };
        let offences =
            self.ticket.lines.iter().map(|(offence, fine)| line(i18n::game_or_error(label(*offence)), *fine));
        let unserved = (self.ticket.unserved_count > 0)
            .then(|| line(t!("results-ticket-unserved", n = self.ticket.unserved_count), self.ticket.unserved_fines));
        offences.chain(unserved).collect()
    }

    /// The two payments, in the package's order: the marker at the left, the cash at the right.
    fn payments(&self) -> [MenuEntry; 2] {
        let entry = |label: String, text: String, enabled: bool| MenuEntry {
            value: MenuValue::Choice { text, arrows: false },
            ..MenuEntry::plain(label, enabled)
        };
        let stock = self.ticket.markers;
        [
            entry(t!("results-ticket-pay-marker"), t!("results-ticket-markers", n = stock), stock > 0),
            entry(t!("results-ticket-pay-cash"), amount(self.ticket.total_due()), true),
        ]
    }

    /// What is due, large, with this chase's part of it and the cash in hand.
    fn headline(&self) -> Headline {
        let chase = (t!("results-ticket-chase"), amount(self.ticket.fines()));
        let cash = self.ticket.cash.map(|cash| (t!("results-ticket-cash"), amount(cash)));
        Headline {
            figure: amount(self.ticket.total_due()),
            facts: std::iter::once(chase).chain(cash).collect(),
            ..Headline::default()
        }
    }

    fn fill(&self, cx: &mut Cx) {
        let count = self.ticket.lines.len().to_string();
        let fines = amount(self.ticket.fines());
        set_text(cx, VIOLATION, &self.ticket.violation_text());
        set_text(cx, PURSUIT_COUNT, &count);
        set_text(cx, PURSUIT_FINES, &fines);
        set_text(cx, UNSERVED_COUNT, &self.ticket.unserved_count.to_string());
        set_text(cx, UNSERVED_FINES, &amount(self.ticket.unserved_fines));
        set_text(cx, TOTAL, &amount(self.ticket.total_due()));
        for name in MARKER_COUNTS {
            set_text(cx, name, &self.ticket.markers.to_string());
        }
        if let Some(cash) = self.ticket.cash {
            return set_text(cx, CASH, &amount(cash));
        }
        // Free roam without a career has no cash to show.
        for object in [CASH, CASH_CAPTION].into_iter().filter_map(|name| cx.object(name)).collect::<Vec<_>>() {
            cx.rt.set_hidden(object, true);
        }
    }

    /// The screen's entrance is over: the focus goes to Cash, or on a career's first ticket to Marker under the help.
    fn entered(&mut self, cx: &mut Cx) {
        if !std::mem::take(&mut self.ticket.first) {
            return self.choose(cx, false);
        }
        self.choose(cx, true);
        cx.send(Command::Alert(Alert::looking(Look::Attention, Text::Game(FIRST_VISIT_HELP)).answered_ok()));
    }

    /// Moves the focus to Marker, when the player has one.
    fn focus_marker(&mut self, cx: &mut Cx) {
        if self.ticket.markers == 0 {
            return;
        }
        self.choose(cx, true);
    }

    /// A payment with the pressed button. A marker with none in stock does nothing.
    fn pay(&self, cx: &mut Cx, marker: bool) {
        if marker && self.ticket.markers == 0 {
            return;
        }
        cx.send(Command::PayBust { marker });
    }
}

fn set_text(cx: &mut Cx, name: u32, text: &str) {
    let Some(o) = cx.object(name) else { return };
    cx.rt.set_text(o, text);
}

/// Makes a holder the current button.
fn focus(cx: &mut Cx, guid: u32) {
    let Some(o) = cx.guid(guid) else { return };
    cx.rt.focus_button(o);
}

/// Keeps an object grey: a focus that leaves the button gives its text the normal colours again.
fn grey(cx: &mut Cx, name: u32) {
    let Some(o) = cx.object(name) else { return };
    if cx.rt.script_of(o) != Some(GREY) {
        cx.rt.run_script(o, GREY);
    }
}

impl ScreenLogic for InfractionsLogic {
    fn start(&mut self, cx: &mut Cx) {
        self.listed = cx.screen_list_look(ListScreen::Results);
        self.fill(cx);
        // A look that draws the ticket shows a choice from its first frame, so it starts on the one the entrance ends on.
        self.choose(cx, self.listed && self.ticket.first);
    }

    fn vertical(&self) -> bool {
        self.listed
    }

    fn footer(&self) -> Footer {
        match self.listed {
            true => Footer::Ticket,
            false => Footer::Standard,
        }
    }

    fn list(&self, _assets: &UiAssets) -> Option<MenuList> {
        if !self.listed {
            return None;
        }
        let entries = self.lines().into_iter().map(|line| line.entry(false)).chain(self.payments());
        let mut list = pursuit_pages::list_of(t!("results-ticket-title"), self.headline(), entries);
        list.selected = list.entries.len() - if self.marker { 2 } else { 1 };
        Some(list)
    }

    fn pick_row(&mut self, cx: &mut Cx, row: usize, pick: Pick) {
        // The headline comes before the lines, and the marker's payment after them.
        let marker = row == self.lines().len() + 1;
        match marker {
            true => self.focus_marker(cx),
            false => self.choose(cx, false),
        }
        if matches!(pick, Pick::Press(..)) {
            self.pay(cx, marker);
        }
    }

    fn message(&mut self, cx: &mut Cx, message: u32) {
        match message {
            INIT_COMPLETE => self.entered(cx),
            PAD_LEFT => self.focus_marker(cx),
            PAD_RIGHT => self.choose(cx, false),
            _ => {}
        }
    }

    fn pressed(&mut self, cx: &mut Cx, button: u32) {
        match button {
            CASH_HOLDER => self.pay(cx, false),
            MARKER_HOLDER => self.pay(cx, true),
            _ => {}
        }
    }

    fn tick(&mut self, cx: &mut Cx, _dt: f32) {
        self.listed = cx.screen_list_look(ListScreen::Results);
        if self.ticket.markers > 0 {
            return;
        }
        for name in MARKER_OBJECTS {
            grey(cx, name);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn amounts_have_a_comma_every_three_digits() {
        assert_eq!(amount(0), "0");
        assert_eq!(amount(999), "999");
        assert_eq!(amount(1000), "1,000");
        assert_eq!(amount(80_000), "80,000");
        assert_eq!(amount(1_234_567), "1,234,567");
    }

    #[test]
    fn the_ticket_totals_its_lines_and_names_them() {
        let lines = vec![(Infraction::Speeding, 150), (Infraction::OffRoad, 75)];
        let ticket = Ticket { lines, ..Ticket::default() };
        assert_eq!(ticket.fines(), 225);
        let names = ["Fast".to_owned(), "Off the road".to_owned()];
        assert_eq!(violation_line("Ticket:", &names, "-"), "Ticket: Fast, Off the road");
    }

    #[test]
    fn career_ticket_bills_the_unserved_fines_and_the_cash() {
        let lines = [(Infraction::Speeding, 150)];
        let ticket = Ticket { unserved_count: 3, unserved_fines: 1_250, cash: Some(4_000), ..Ticket::default() };
        assert_eq!(ticket.total_due(), 1_250, "cash pays the fines of earlier chases");
        assert_eq!(ticket.fines(), 0, "the chase has no lines here");
        let both = Ticket { lines: lines.to_vec(), ..ticket };
        assert_eq!(both.total_due(), 1_400, "and this chase's");
        let plain = Ticket { lines: lines.to_vec(), ..Ticket::default() };
        assert_eq!(plain.total_due(), 150, "outside career mode the bill is the chase's fines");
    }

    #[test]
    fn a_look_that_draws_the_ticket_gets_every_figure_and_both_payments() {
        let mut logic = InfractionsLogic::new(Ticket::sample());
        assert_eq!(logic.lines().len(), 4, "three offences and the unserved ones");
        let headline = logic.headline();
        assert_eq!((headline.figure.as_str(), headline.facts.len()), ("3,250", 2));
        let [marker, cash] = logic.payments();
        assert!(marker.enabled && cash.enabled);
        assert_eq!(cash.value, MenuValue::Choice { text: "3,250".into(), arrows: false });
        logic.ticket.markers = 0;
        assert!(!logic.payments()[0].enabled, "no marker to pay with");
    }

    #[test]
    fn a_clean_ticket_names_no_offence() {
        let ticket = Ticket::default();
        assert_eq!(ticket.fines(), 0);
        assert_eq!(violation_line("Ticket:", &[], "nothing"), "Ticket: nothing");
    }

    #[test]
    fn every_infraction_has_a_name_of_its_own() {
        let labels: std::collections::HashSet<u32> = Infraction::ALL.into_iter().map(label).collect();
        assert_eq!(labels.len(), Infraction::ALL.len());
        assert_eq!(label(Infraction::Speeding), label_hash("INFRACTION_SPEEDING"));
        assert_eq!(label(Infraction::OffRoad), label_hash("INFRACTION_OFFROAD"));
    }
}
