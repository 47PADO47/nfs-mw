//! What a page plays as it comes up, in the Original look and in the Custom one, which runs its unseen package ahead
//! (`screens/quick.rs`): no sound of the package may be lost, and none may be swallowed by others in the same frame.

use super::*;
use crate::settings::UiStyle;

/// The pages that tell something with a sound.
const PAGES: [&str; 12] = [
    screen::POST_RACE_RESULTS,
    screen::POST_RACE_PURSUIT,
    screen::MILESTONE_REWARDS,
    screen::INFRACTIONS,
    screen::SAFE_HOUSE_REPUTATION_OVERVIEW,
    screen::SAFE_HOUSE_MILESTONES,
    screen::SAFE_HOUSE_BOUNTY,
    screen::SAFE_HOUSE_RACE_SHEET,
    screen::RAP_SHEET_MAIN,
    screen::RAP_SHEET_VD,
    screen::RAP_SHEET_CTS,
    screen::RAP_SHEET_RANKINGS,
];

/// The cues `name` plays in its first five seconds, each with the frame it is heard on.
fn heard(name: &str, style: UiStyle) -> Option<Vec<(usize, i32)>> {
    let mut h = Harness::open(name, Args::default())?;
    h.settings.ui_style = style;
    crate::audio::menu::take();
    let mut env = Env { settings: &mut h.settings, changed: &mut h.changed, caps: test_caps::native(), mods: None };
    h.commands = h.screens.open(name, Args::default(), true, &mut env);
    let mut cues = Vec::new();
    for frame in 0..300 {
        cues.extend(crate::audio::menu::take().into_iter().map(|cue| (frame, cue)));
        h.run(0, 1);
    }
    Some(cues)
}

#[test]
fn a_custom_page_plays_what_its_package_plays() {
    let mut lost = Vec::new();
    for name in PAGES {
        let (Some(original), Some(custom)) = (heard(name, UiStyle::Original), heard(name, UiStyle::Custom)) else {
            return;
        };
        println!("{name}\n  original {original:?}\n  custom   {custom:?}");
        for (_, cue) in &original {
            let times = |cues: &[(usize, i32)]| {
                let frames: std::collections::BTreeSet<_> = cues.iter().filter(|c| c.1 == *cue).map(|c| c.0).collect();
                frames.len()
            };
            if times(&custom) < times(&original) {
                lost.push((name, *cue));
            }
        }
    }
    assert!(lost.is_empty(), "{lost:?}");
}
