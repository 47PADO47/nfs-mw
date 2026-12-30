use super::{Action, Bindings, Footer, Hint, HintLabel as L, InputDevice, prompts};

pub(super) fn hints(footer: Footer, bindings: &Bindings, device: InputDevice) -> Vec<Hint> {
    let button = |a, label| (vec![prompts::for_action(bindings, a, device)], label, Some(a));
    let pair = |a, b, label| (prompts::pair(bindings, a, b, device), label, None);
    let mut hints = vec![button(Action::MenuBack, L::Back), button(Action::MenuAccept, L::Accept)];
    if !matches!(footer, Footer::Jukebox { has_songs: false, .. }) {
        let reorder = matches!(footer, Footer::Jukebox { reorder: true, .. });
        let label = if reorder { L::Move } else { L::Select };
        hints.push(pair(Action::MenuUp, Action::MenuDown, label));
        if !reorder {
            let label = if footer == Footer::MusicSource { L::Source } else { L::ChangeMode };
            hints.push(pair(Action::MenuLeft, Action::MenuRight, label));
        }
        if footer != Footer::MusicSource {
            let label = if footer == Footer::ExtraSong { L::Source } else { L::Grab };
            hints.push(button(Action::JukeboxGrab, label));
            hints.push(button(Action::MenuButton2, L::Preview));
        }
    }
    hints.push(pair(Action::MenuTriggerLeft, Action::MenuTriggerRight, L::Order));
    hints
}
