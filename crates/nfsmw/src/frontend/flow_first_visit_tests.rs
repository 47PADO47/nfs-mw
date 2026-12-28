//! The first safe house visit through the flow (`flow_first_visit.rs`): the intro movie, the rival bio that enters bin 15, the
//! bio's Accept with the rival movie, and the safe house menu with the opening seen. The rules run without the install; the
//! flow tests need `NFSMW_GAME_DIR` and skip without it.

use std::path::PathBuf;
use std::sync::Arc;

use blackbox_feng::runtime::pad;
use game_install::GameDir;
use nfsmw_career::safehouse::{BlacklistStepper, FrontEndContext, StepAction};
use nfsmw_career::settings::{CareerSettings, FIRST_RIVAL_STAGE, Flags, NewCareer, PROLOGUE_STAGE};

use super::{BIO_COUNTER, bio_continue, rival_movie};
use crate::career::{Career, CareerData, CareerHandle};
use crate::frontend::flow::Stage;
use crate::frontend::flow::flow_movie::AfterMovie;
use crate::frontend::flow_movie_tests::{Rig, install_rig};
use crate::frontend::ids::screen::{
    LOADING_TIPS, SAFE_HOUSE_REPUTATION_OVERVIEW, SAFE_HOUSE_RIVAL_BIO, SAFE_HOUSE_RIVAL_CHALLENGE,
};
use crate::frontend::logic::Command;

#[test]
fn the_rival_movie_names_the_stage_in_two_digits() {
    let _career = crate::career::SHARED_CAREER_TEST.lock().unwrap_or_else(|e| e.into_inner());
    assert_eq!(rival_movie(15), "blacklist_15");
    assert_eq!(rival_movie(3), "blacklist_03");
}

#[test]
fn the_bio_counter_plays_the_rival_movie_and_then_sets_the_opening_seen_at_stage_15() {
    let _career = crate::career::SHARED_CAREER_TEST.lock().unwrap_or_else(|e| e.into_inner());
    let mut settings = CareerSettings::new_career();
    settings.stage = FIRST_RIVAL_STAGE;
    let mut context = FrontEndContext::CAREER;
    context.insert(FrontEndContext::BLACKLIST_SEQUENCE);
    let mut stepper = BlacklistStepper { counter: BIO_COUNTER };
    assert_eq!(stepper.advance(&mut settings, &mut context, false), StepAction::RivalMovie);
    assert!(!settings.flags.contains(Flags::OPENING_SEEN), "the flag waits until the movie is over");
    assert_eq!(stepper.advance(&mut settings, &mut context, false), StepAction::ReputationOverview);
    assert!(settings.flags.contains(Flags::OPENING_SEEN));
}

#[test]
fn the_bio_continuation_starts_the_stepper_at_its_rival_movie() {
    let _career = crate::career::SHARED_CAREER_TEST.lock().unwrap_or_else(|e| e.into_inner());
    assert_eq!(bio_continue(), Command::BlacklistStep(BlacklistStepper { counter: BIO_COUNTER }));
}

/// A front end over the install with a career played at the prologue (stage 16), or `None` without `NFSMW_GAME_DIR`.
fn prologue_rig() -> Option<Rig> {
    let mut rig = install_rig()?;
    // The front end shares the process's career, as `plugin.rs` gives it in the game.
    rig.fe.career = CareerHandle::shared();
    let root = std::env::var_os("NFSMW_GAME_DIR")?;
    let dir = GameDir::open(PathBuf::from(root)).unwrap();
    let data = CareerData::load(&dir).expect("the career tables load");
    let career = Career::new("first", Arc::new(data), &NewCareer::default()).unwrap();
    CareerHandle::shared().set(career);
    assert_eq!(career_stage(), PROLOGUE_STAGE, "a new career starts at the prologue");
    Some(rig)
}

fn career_stage() -> u8 {
    CareerHandle::shared().with(|career| career.settings.stage).unwrap_or(0)
}

fn career_flags() -> Flags {
    CareerHandle::shared().with(|career| career.settings.flags).unwrap_or(Flags::EMPTY)
}

#[test]
fn the_first_visit_plays_the_intro_and_the_bio_enters_bin_15() {
    let _career = crate::career::SHARED_CAREER_TEST.lock().unwrap_or_else(|e| e.into_inner());
    let Some(mut rig) = prologue_rig() else { return };
    assert!(rig.with(|fe, host, env| fe.first_visit_tip(host, env)));
    assert_eq!(rig.fe.screens.top(), Some(LOADING_TIPS));
    rig.with(|fe, host, env| {
        fe.screens.update(1.0 / 60.0, 0, env);
        assert!(fe.screens.update(1.0 / 60.0, pad::ACCEPT, env).is_empty(), "the tip requires five seconds");
        for _ in 0..305 {
            assert!(fe.screens.update(1.0 / 60.0, 0, env).is_empty());
        }
        let commands = fe.screens.update(1.0 / 60.0, pad::ACCEPT, env);
        assert_eq!(commands, [Command::ContinueFirstSafeHouse]);
        fe.apply(commands, host, env);
    });
    assert!(matches!(rig.fe.stage, Stage::Movie { .. }), "the intro movie plays: {:?}", rig.fe.stage);
    assert_eq!(career_stage(), PROLOGUE_STAGE, "the bio has not opened yet");
    rig.with(|fe, host, env| fe.end_movie(host, env));
    assert_eq!(rig.fe.screens.top(), Some(SAFE_HOUSE_RIVAL_BIO), "the rival bio opens after the intro");
    assert_eq!(career_stage(), FIRST_RIVAL_STAGE, "opening the bio enters bin 15");
    assert!(!career_flags().contains(Flags::OPENING_SEEN), "the opening is seen only after the rival movie");
    CareerHandle::shared().clear();
}

#[test]
fn the_bio_accept_plays_the_rival_movie_then_opens_the_blacklist_page_with_the_opening_seen() {
    let _career = crate::career::SHARED_CAREER_TEST.lock().unwrap_or_else(|e| e.into_inner());
    let Some(mut rig) = prologue_rig() else { return };
    rig.with(|fe, host, _| fe.first_visit_intro(host));
    rig.with(|fe, host, env| fe.end_movie(host, env));
    rig.with(|fe, _, env| {
        fe.screens.update(1.0 / 60.0, 0, env);
        assert!(fe.screens.update(1.0 / 60.0, pad::ACCEPT, env).is_empty(), "early Accept is blocked");
        for _ in 0..660 {
            assert!(fe.screens.update(1.0 / 60.0, 0, env).is_empty());
        }
        assert!(fe.screens.update(1.0 / 60.0, pad::BACK, env).is_empty(), "Back cannot advance the first bio");
        fe.screens.update(1.0 / 60.0, 0, env);
    });
    rig.with(|fe, host, env| {
        let mut commands = fe.screens.update(1.0 / 60.0, pad::ACCEPT, env);
        for _ in 0..40 {
            commands.extend(fe.screens.update(1.0 / 60.0, 0, env));
        }
        assert_eq!(commands, [bio_continue()]);
        fe.apply(commands, host, env);
    });
    assert!(
        matches!(rig.fe.stage, Stage::Movie { then: AfterMovie::Command(_) }),
        "the rival movie plays and hands the sequence back: {:?}",
        rig.fe.stage
    );
    rig.with(|fe, host, env| fe.end_movie(host, env));
    let top = rig.fe.screens.top();
    assert!(
        matches!(top, Some(SAFE_HOUSE_REPUTATION_OVERVIEW | SAFE_HOUSE_RIVAL_CHALLENGE)),
        "step 6 opens the Blacklist page of the safe house: {top:?}"
    );
    assert!(rig.fe.in_safe_house, "leaving the menu autosaves and starts the world");
    assert!(career_flags().contains(Flags::OPENING_SEEN), "step 6 sets the opening seen flag");
    assert!(CareerHandle::shared().is_prelude(), "the world is gone: the menu stands before it");
    CareerHandle::shared().clear();
}

#[test]
fn a_second_visit_does_not_replay_the_intro() {
    let _career = crate::career::SHARED_CAREER_TEST.lock().unwrap_or_else(|e| e.into_inner());
    let Some(mut rig) = prologue_rig() else { return };
    rig.with(|fe, host, _| fe.first_visit_intro(host));
    rig.with(|fe, host, env| fe.end_movie(host, env));
    rig.with(|fe, host, env| fe.apply(vec![bio_continue()], host, env));
    rig.with(|fe, host, env| fe.end_movie(host, env));
    let played = rig.with(|fe, host, _| fe.first_visit_intro(host));
    assert!(!played, "the stage is 15 now: no intro");
    assert_eq!(rig.fe.stage, Stage::Menus, "no movie plays on a second visit");
    assert_eq!(career_stage(), FIRST_RIVAL_STAGE);
    CareerHandle::shared().clear();
}

#[test]
#[ignore = "needs the game (set NFSMW_GAME_DIR)"]
fn career_playtest_first_camera_jump_plays_the_pursuit_tutorial_before_loading() {
    let _career = crate::career::SHARED_CAREER_TEST.lock().unwrap_or_else(|e| e.into_inner());
    let mut rig = prologue_rig().expect("the install is available");
    rig.with(|fe, host, _| fe.first_visit_intro(host));
    rig.with(|fe, host, env| fe.end_movie(host, env));
    rig.with(|fe, host, env| fe.apply(vec![bio_continue()], host, env));
    rig.with(|fe, host, env| fe.end_movie(host, env));
    let point = crate::career::JumpPoint::from_marker(glam::Vec3::new(1.0, 2.0, 3.0), Some(0.0));
    assert!(!career_flags().contains(Flags::PURSUIT_TUTORIAL_SEEN));
    rig.with(|fe, host, env| fe.apply(vec![Command::JumpFromMilestones(point)], host, env));
    assert_eq!(rig.fe.stage, Stage::Movie { then: AfterMovie::MilestoneJump(point) });
    assert!(career_flags().contains(Flags::PURSUIT_TUTORIAL_SEEN));
    assert!(CareerHandle::shared().is_prelude(), "loading waits for the tutorial");
    CareerHandle::shared().clear();
}

#[test]
#[ignore = "requires installed rival and marker packages"]
fn installed_rival_arrival_continues_to_rewards_then_the_next_bio() {
    use crate::frontend::ids::screen::SAFEHOUSE_MARKERS;
    use blackbox_feng::{NodeKind, fe_hash_upper};
    let _guard = crate::career::SHARED_CAREER_TEST.lock().unwrap_or_else(|e| e.into_inner());
    let mut rig = prologue_rig().expect("installed career");
    rig.fe.save = false;
    rig.fe.profiles = None;
    rig.fe
        .career
        .with(|career| {
            career.blacklist.enter_bin(15);
            let def = career.blacklist.bin(15).unwrap().def.clone();
            for race in &def.races {
                career.blacklist.race_finished(race, true, &mut career.settings.flags);
            }
            for i in 0..def.challenges_needed {
                career.blacklist.challenge_passed(15, &i.to_string());
            }
            career.blacklist.bounty_changed(def.bounty_needed);
            for race in &def.rival_events {
                career.blacklist.race_finished(race, true, &mut career.settings.flags);
            }
            career.blacklist.enter_bin(14);
            career.blacklist.apply_to_settings(&mut career.settings);
            career.rival_beaten = Some(15);
            career.autosave.option_on = false;
            let events = career.blacklist.bin(15).unwrap().def.rival_events.clone();
            let race =
                career.data.gameplay.races.iter().find(|r| crate::career::race_event_id(r) == events[1]).unwrap();
            let rewards: Vec<_> = race.story.rewards.iter().map(|r| crate::career::reward_of(r, 15)).collect();
            crate::career::grant_rewards(career, &rewards, true);
            assert_eq!(career.popups.entries().len(), 6);
        })
        .unwrap();
    rig.with(|fe, host, env| fe.start_arrival(host, env));
    assert_eq!(rig.fe.screens.top(), Some(SAFE_HOUSE_RIVAL_CHALLENGE));
    assert_eq!(rig.fe.career.with(|c| c.rival_beaten), Some(None));
    let press = |rig: &mut Rig, button| {
        rig.with(|fe, host, env| {
            for mask in std::iter::repeat_n(0, 100).chain([button]).chain(std::iter::repeat_n(0, 40)) {
                let commands = fe.screens.update(1.0 / 60.0, mask, env);
                fe.apply(commands, host, env);
            }
        })
    };
    rig.with(|fe, _, env| {
        for _ in 0..100 {
            fe.screens.update(1.0 / 60.0, 0, env);
        }
    });
    assert_continue_prompts(&rig);
    let challenge = rig.fe.screens.trees().pop().unwrap();
    let drawn = || challenge.draw_order.iter().map(|&i| &challenge.nodes[i]).filter(|n| n.visible);
    assert_eq!(
        drawn().filter(|n| n.name_hash == 0xd14c_2dee && n.world_colour[3] > 0).count(),
        2,
        "completed race strikes"
    );
    for title in ["Campus Way", "Highlands"] {
        assert!(
            drawn().any(|n| n.text.as_deref() == Some(title)),
            "missing {title}: {:?}",
            drawn().filter_map(|n| n.text.as_deref()).collect::<Vec<_>>()
        );
    }
    press(&mut rig, pad::ACCEPT);
    assert!(rig.fe.screens.top().is_some_and(|name| name.eq_ignore_ascii_case(SAFEHOUSE_MARKERS)));
    let waiting = CareerHandle::shared().with(|c| c.settings.clone()).unwrap();
    let wait = |rig: &mut Rig, seconds: f32| {
        rig.with(|fe, _, env| {
            for _ in 0..(seconds * 120.0) as u32 {
                assert!(fe.screens.update(1.0 / 120.0, 0, env).is_empty());
            }
        });
    };
    // The opening takes 6.07 seconds. No press before its end does anything.
    for second in 1..=5 {
        wait(&mut rig, 0.95);
        rig.with(|fe, _, env| {
            for mask in [pad::ACCEPT, 0, pad::RIGHT, 0, pad::ACCEPT, 0] {
                assert!(fe.screens.update(1.0 / 120.0, mask, env).is_empty());
            }
        });
        let icons = face_icons(&rig);
        assert!(icons.iter().all(|icon| FACES.contains(icon)), "turned after {second} s: {icons:x?}");
    }
    assert_eq!(CareerHandle::shared().with(|c| c.settings.clone()).unwrap(), waiting, "no reward was given");
    wait(&mut rig, 1.2);
    assert_continue_prompts(&rig);
    let cards = rig.fe.screens.trees().pop().unwrap();
    assert!(
        cards
            .nodes
            .iter()
            .any(|n| n.visible && n.name_hash == 0x38de_ac6b && n.text.as_ref().is_some_and(|s| s.contains('2')))
    );
    let presented =
        rig.fe.screens.presented_trees(&Default::default(), crate::input::InputDevice::Keyboard).pop().unwrap();
    let visible = || presented.draw_order.iter().map(|&i| &presented.nodes[i]).filter(|n| n.visible);
    assert!(!visible().any(|n| {
        n.text.as_ref().is_some_and(|s| s.contains("DEFAULT STRING") || s.ends_with(": X") || s.contains("Kamikaze"))
    }));
    assert!(!visible().any(|n| n.guid == 0x10ba94));
    assert!(visible().any(|n| matches!(n.kind,NodeKind::Image{texture,..} if texture==fe_hash_upper("RIVAL_15_BG"))));
    for (i, tex) in
        [0xbdaa_5794, 0xbdaa_5794, 0xbdaa_5794, 0xe69d_4f7c, 0x7327_2ed2, 0xc61c_8d3a].into_iter().enumerate()
    {
        assert!(
            visible().any(|n| n.name_hash == 0xcda0_a66b + i as u32
                && matches!(n.kind,NodeKind::Image{texture,..} if texture==tex)),
            "marker {i}"
        );
    }
    let first = cards.nodes.iter().find(|n| n.name_hash == 0x47df_0e1d).unwrap();
    assert!(first.visible, "first reward card {first:?}");
    assert!(
        cards.draw_order.iter().any(|&i| cards.nodes[i].parent == Some(first.index)),
        "first reward image should be drawn"
    );
    let next = rig.with(|_, _, env| {
        use crate::frontend::logic::{ListScreen, screen_list_look_of};
        match screen_list_look_of(ListScreen::Markers, env.settings.ui_style, false) {
            true => pad::DOWN,
            false => pad::RIGHT,
        }
    });
    let previous = if next == pad::RIGHT { pad::LEFT } else { pad::UP };
    for (direction, slot) in [
        (next, 1),
        (next, 2),
        (next, 3),
        (next, 4),
        (next, 5),
        (next, 0),
        (previous, 5),
        (previous, 4),
        (next, 5),
        (next, 0),
    ] {
        rig.with(|fe, _, env| {
            for (frame, mask) in std::iter::repeat_n(direction, 96).chain(std::iter::repeat_n(0, 3)).enumerate() {
                let commands = fe.screens.update(1.0 / 120.0, mask, env);
                assert!(commands.is_empty());
                // The package moves its brackets in the frame after the one that chose the card.
                if frame == 0 {
                    continue;
                }
                let tree = fe.screens.trees().pop().unwrap();
                let node = |hash| tree.nodes.iter().find(|n| n.name_hash == hash && n.visible).unwrap();
                let icon = node(0xcda0_a66b + slot);
                let brackets = node(0xe72f_0412);
                assert!(
                    (brackets.position.x - icon.position.x).abs() < 1.0,
                    "slot {slot}: brackets {:?} icon {:?}",
                    brackets.position,
                    icon.position
                );
                for i in 0..6 {
                    let colour = node(0xcda0_a66b + i).world_colour;
                    assert_eq!(colour[3], 255);
                    assert_eq!(colour == icon.world_colour, i == slot, "only the selected card is tinted");
                }
            }
        });
    }
    let turned = |rig: &Rig| face_icons(rig).iter().filter(|icon| !FACES.contains(icon)).count();
    // One frame down and one up: the turn takes less time than `press`.
    let tap = |rig: &mut Rig, button: u32| {
        rig.with(|fe, _, env| {
            for mask in [button, 0] {
                assert!(fe.screens.update(1.0 / 120.0, mask, env).is_empty());
            }
        });
    };
    for picked in 1..=2 {
        tap(&mut rig, pad::ACCEPT);
        assert_eq!(turned(&rig), picked - 1, "the card turns first");
        // The package takes no input while it does.
        tap(&mut rig, next);
        tap(&mut rig, pad::ACCEPT);
        wait(&mut rig, 0.4);
        assert_eq!(turned(&rig), picked - 1);
        wait(&mut rig, 2.0);
        assert_eq!(turned(&rig), picked);
        assert!(rig.fe.screens.top().is_some_and(|name| name.eq_ignore_ascii_case(SAFEHOUSE_MARKERS)));
        if picked == 1 {
            press(&mut rig, next);
        }
    }
    press(&mut rig, pad::ACCEPT);
    // The out animation takes half a second in the package's own look.
    for _ in 0..90 {
        if rig.fe.screens.top().is_some_and(|name| name.eq_ignore_ascii_case(SAFE_HOUSE_RIVAL_BIO)) {
            break;
        }
        press(&mut rig, 0);
    }
    assert!(rig.fe.screens.top().is_some_and(|name| name.eq_ignore_ascii_case(SAFE_HOUSE_RIVAL_BIO)));
    assert_eq!(career_stage(), 14);

    rig.with(|fe, _, env| {
        for _ in 0..660 {
            fe.screens.update(1.0 / 60.0, 0, env);
        }
    });
    press(&mut rig, pad::ACCEPT);
    assert!(matches!(rig.fe.stage, Stage::Movie { then: AfterMovie::Command(_) }));
    assert!(rig.fe.career.with(|c| c.popups.entries().is_empty()).unwrap());
    CareerHandle::shared().clear();
}

/// The pictures of the four kinds of marker card, face down.
const FACES: [u32; 4] = [0xbdaa_5794, 0xe69d_4f7c, 0x7327_2ed2, 0xc61c_8d3a];

/// The pictures on the six marker cards.
fn face_icons(rig: &Rig) -> Vec<u32> {
    let tree = rig.fe.screens.trees().pop().unwrap();
    let icon = |i: u32| tree.nodes.iter().find(|n| n.name_hash == 0xcda0_a66b + i);
    (0..6)
        .filter_map(|i| match icon(i)?.kind {
            blackbox_feng::NodeKind::Image { texture, .. } => Some(texture),
            _ => None,
        })
        .collect()
}

fn assert_continue_prompts(rig: &Rig) {
    use crate::input::{Bindings, InputDevice};
    use crate::ui::input_icons::{ATLAS, Glyph};
    use blackbox_feng::NodeKind;
    for device in [InputDevice::Keyboard, InputDevice::Xbox, InputDevice::Keyboard] {
        let tree = rig.fe.screens.presented_trees(&Bindings::default(), device).pop().unwrap();
        let drawn = || tree.draw_order.iter().map(|&i| &tree.nodes[i]).filter(|n| n.visible);
        assert!(drawn().any(|n| n.guid == 0 && n.text.is_some()), "bound footer missing on {:?}", rig.fe.screens.top());
        assert_eq!(
            drawn().any(|n| matches!(n.kind, NodeKind::Image {texture: ATLAS, uv, ..} if uv == Glyph::A.uv())),
            device == InputDevice::Xbox
        );
    }
}
