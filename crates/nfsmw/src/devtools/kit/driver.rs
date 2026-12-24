//! Tests drive a panel by what is written on it, as a player does: press a label, choose a word on a row, drag a row's bar.
use egui::{Event, Modifiers, PointerButton, Pos2, RawInput, Rect, Shape, epaint::ClippedShape, vec2};

/// Runs one pass of the panel under test with these events and hands back what it painted.
pub(crate) type Pass<'a> = &'a mut dyn FnMut(Vec<Event>) -> Vec<ClippedShape>;

/// One pass on a screen tall enough to show a whole page.
pub(crate) fn pass(ctx: &egui::Context, events: Vec<Event>, draw: impl FnOnce(&egui::Context)) -> Vec<ClippedShape> {
    ctx.global_style_mut(|style| style.animation_time = 0.0);
    ctx.begin_pass(RawInput {
        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1280.0, 2400.0))),
        events,
        focused: true,
        ..Default::default()
    });
    super::begin_pass(ctx, false);
    draw(ctx);
    let mut output = ctx.end_pass();
    // There is no painter to take the font's texture.
    output.textures_delta.clear();
    output.shapes
}

/// Every text in view, with the middle of where it stands.
fn placed(shapes: &[ClippedShape]) -> impl DoubleEndedIterator<Item = (&str, Pos2)> {
    shapes.iter().filter_map(|shape| {
        let Shape::Text(text) = &shape.shape else { return None };
        let at = text.pos + text.galley.rect.center().to_vec2();
        shape.clip_rect.contains(at).then(|| (text.galley.text(), at))
    })
}

pub(crate) fn texts(shapes: &[ClippedShape]) -> Vec<&str> {
    placed(shapes).map(|(text, _)| text).collect()
}

/// Everything written on the row called `label`, the label itself left out.
fn on_row<'a>(shapes: &'a [ClippedShape], label: &str) -> Vec<(&'a str, Pos2)> {
    let row = placed(shapes).rfind(|(text, _)| *text == label);
    let (_, row) = row.unwrap_or_else(|| panic!("no row called {label:?} in {:?}", texts(shapes)));
    placed(shapes).filter(|(_, at)| (at.y - row.y).abs() < 6.0 && at.x > row.x).collect()
}

fn button(pos: Pos2, pressed: bool) -> Event {
    Event::PointerButton { pos, button: PointerButton::Primary, pressed, modifiers: Modifiers::NONE }
}

pub(crate) fn click_at(pass: Pass<'_>, at: Pos2) {
    pass(vec![Event::PointerMoved(at)]);
    pass(vec![button(at, true)]);
    pass(vec![button(at, false)]);
}

/// Press the last thing in view that reads `label`: a row, or a button outside the rows.
pub(crate) fn click(pass: Pass<'_>, label: &str) {
    pass(Vec::new());
    let shapes = pass(Vec::new());
    let found = placed(&shapes).rfind(|(text, _)| *text == label);
    let (_, at) = found.unwrap_or_else(|| panic!("nothing reads {label:?} in {:?}", texts(&shapes)));
    click_at(pass, at);
}

/// Take `choice` on the row called `label`: straight from the row, or from the list behind it.
pub(crate) fn choose(pass: Pass<'_>, label: &str, choice: &str) {
    pass(Vec::new());
    let shapes = pass(Vec::new());
    let row = on_row(&shapes, label);
    if row.iter().all(|(text, _)| *text != "›") {
        let found = row.iter().find(|(text, _)| *text == choice);
        let (_, at) = found.unwrap_or_else(|| panic!("{label:?} offers no {choice:?}: {row:?}"));
        return click_at(pass, *at);
    }
    let shown = row.iter().find(|(text, _)| !["‹", "›", "↺"].contains(text)).expect("the row shows its value").1;
    click_at(pass, shown);
    click(pass, choice);
}

/// Put the bar of the row called `label` at `place`, 0 to 1.
pub(crate) fn slide(pass: Pass<'_>, label: &str, place: f32) {
    pass(Vec::new());
    let shapes = pass(Vec::new());
    let row = placed(&shapes).rfind(|(text, _)| *text == label);
    let (_, row) = row.unwrap_or_else(|| panic!("no slider called {label:?} in {:?}", texts(&shapes)));
    let bar = shapes.iter().find_map(|shape| {
        let Shape::Rect(rect) = &shape.shape else { return None };
        let bar = rect.rect;
        let here = (bar.center().y - row.y).abs() < 4.0 && bar.left() > row.x && bar.height() < 8.0;
        (here && bar.width() > 60.0).then_some(bar)
    });
    let bar = bar.unwrap_or_else(|| panic!("{label:?} has no bar"));
    click_at(pass, Pos2::new(bar.left() + bar.width() * place, bar.center().y));
}

/// The next page is one a controller has just opened: its first row takes the focus.
pub(crate) fn arrive(ctx: &egui::Context) {
    super::with(ctx, |state| state.focus_first = true);
}
