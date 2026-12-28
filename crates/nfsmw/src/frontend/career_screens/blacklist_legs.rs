//! Populate the authored race rows on the rival challenge and the defeated-rival screen.
use blackbox_feng::fe_hash_upper;
use blackbox_text::label_hash;

use crate::career::{CareerHandle, race_event_id};
use crate::frontend::{custom_race::records, logic::Cx, quick_play::text};

pub(in crate::frontend::career_screens) fn bind(cx: &mut Cx, rank: u8, replay: bool) {
    CareerHandle::shared().with_loaded(|career| {
        let Some(bin) = career.blacklist.bin(rank) else { return };
        // The pursuit after the final duel is a story event, outside the five race slots.
        let mut events = bin.def.rival_events.as_slice();
        if events.last().is_some_and(|id| id == nfsmw_career::blacklist::FINAL_RACE_EVENT) {
            events = &events[..events.len() - 1];
        }
        let layout = match events.len() {
            0..=2 => 0x0028_c0be,
            3 => 0x4d22_fd7f,
            4 => 0x9a1d_3a40,
            _ => 0xe717_7701,
        };
        cx.rt.post_to_package(cx.package, layout);
        for i in 0..5 {
            let at = i as u32;
            cx.hide(0xd65e_fdb3 + at, i >= events.len());
            let Some(event) = events.get(i) else { continue };
            let Some(race) = career.data.gameplay.races.iter().find(|r| race_event_id(r) == *event) else { continue };
            if let Some(kind) = race.race_type {
                if let Some(icon) = cx.object(0x09c9_a0f9 + at) {
                    cx.rt.set_texture(icon, text::mode_icon(kind));
                }
                cx.text_object(0x23b9_0892 + at, &crate::i18n::game_or_error(text::mode_label(kind)));
            }
            let key = text::track_label_key(event);
            let name = crate::i18n::game(label_hash(&key)).unwrap_or_else(|| event.clone());
            cx.text_object(0x566b_f789 + at, &name);
            let time = race.params.rival_time;
            cx.hide(0xa895_c95a + at, time <= 0.0);
            cx.hide(0x2da5_1f13 + at, time <= 0.0);
            cx.text_object(0x2da5_1f13 + at, &records::time_text(Some(time)));
            if !replay && bin.rival_races_won.contains(event) {
                cx.rt.post_to_package(cx.package, fe_hash_upper(&format!("CROSSOUT_{}", i + 1)));
            }
        }
    });
}
