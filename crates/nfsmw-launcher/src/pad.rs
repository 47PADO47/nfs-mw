//! The controller: its buttons become the keys that already move through the window. It is read on a thread of its own that sleeps until
//! a button is pressed.

use std::sync::mpsc::{Receiver, channel};

use eframe::egui::{Context, Event, Key, Modifiers, RawInput};
use gilrs::{Axis, Button, EventType, Gilrs};

/// The keys to press, as they come.
pub struct Pad(Receiver<Key>);

fn key_of(button: Button) -> Option<Key> {
    Some(match button {
        Button::DPadUp => Key::ArrowUp,
        Button::DPadDown => Key::ArrowDown,
        Button::DPadLeft => Key::ArrowLeft,
        Button::DPadRight => Key::ArrowRight,
        Button::South | Button::Start => Key::Enter,
        Button::East => Key::Escape,
        Button::LeftTrigger => Key::PageUp,
        Button::RightTrigger => Key::PageDown,
        _ => return None,
    })
}

/// The left stick as arrow keys: one press each time it leaves the middle.
#[derive(Default)]
struct Stick {
    out: [bool; 2],
}

impl Stick {
    fn moved(&mut self, axis: Axis, value: f32) -> Option<Key> {
        let (index, less, more) = match axis {
            Axis::LeftStickX => (0, Key::ArrowLeft, Key::ArrowRight),
            Axis::LeftStickY => (1, Key::ArrowDown, Key::ArrowUp),
            _ => return None,
        };
        // It counts as back in the middle a good deal later than it counts as out, so a shaking stick is one press.
        let out = value.abs() > if self.out[index] { 0.35 } else { 0.65 };
        let fresh = out && !self.out[index];
        self.out[index] = out;
        fresh.then_some(if value < 0.0 { less } else { more })
    }
}

impl Pad {
    pub fn listen(ctx: &Context) -> Self {
        let (sender, keys) = channel();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let Ok(mut pads) = Gilrs::new() else { return };
            let mut stick = Stick::default();
            loop {
                let Some(event) = pads.next_event_blocking(None) else { continue };
                let key = match event.event {
                    EventType::ButtonPressed(button, _) => key_of(button),
                    EventType::AxisChanged(axis, value, _) => stick.moved(axis, value),
                    _ => None,
                };
                let Some(key) = key else { continue };
                if sender.send(key).is_err() {
                    return;
                }
                ctx.request_repaint();
            }
        });
        Self(keys)
    }

    /// Put what was pressed into the window's input, when the window is the one in front.
    pub fn feed(&self, input: &mut RawInput) {
        for key in self.0.try_iter() {
            if !input.focused {
                continue;
            }
            let event =
                |pressed| Event::Key { key, physical_key: None, pressed, repeat: false, modifiers: Modifiers::NONE };
            input.events.extend([event(true), event(false)]);
        }
    }
}

#[test]
fn a_stick_that_shakes_is_one_press() {
    let mut stick = Stick::default();
    let pressed: Vec<Option<Key>> =
        [0.3, 0.7, 0.6, 0.7, 0.1, -0.9].iter().map(|value| stick.moved(Axis::LeftStickX, *value)).collect();
    assert_eq!(pressed, [None, Some(Key::ArrowRight), None, None, None, Some(Key::ArrowLeft)]);
}
