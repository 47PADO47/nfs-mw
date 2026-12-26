use super::chalk::Layer;
use super::*;

fn line(rank: u8, state: State) -> Line {
    Line { rank, text: "Vince Kilic \"TAZ\" - Lexus IS300".to_owned(), state }
}

fn covered(layer: &Layer) -> usize {
    layer.cover().iter().filter(|cover| **cover > 0.3).count()
}

#[test]
fn a_beaten_rival_is_struck_through_and_only_the_next_one_is_marked() {
    let write = |state| writing::write(&[line(8, state)], 768, 512);
    let (waiting, beaten, next) = (write(State::Waiting), write(State::Beaten), write(State::Next));
    assert!(covered(&beaten.white) > covered(&waiting.white), "the line through it is chalk as well");
    assert_eq!((covered(&waiting.mark), covered(&beaten.mark)), (0, 0));
    assert!(covered(&next.mark) > 0, "a ring round the rank");
}

#[test]
fn the_same_list_is_written_the_same_way_and_two_lines_are_not() {
    let write = |rank| writing::write(&[line(rank, State::Waiting)], 768, 512).white;
    assert!(write(4).cover() == write(4).cover());
    assert_ne!(covered(&write(4)), covered(&write(5)), "each line has its own wobble");
}

/// What a board costs: run it with `--ignored --nocapture`.
#[test]
#[ignore = "requires the installed safe house; set NFSMW_GAME_DIR"]
fn installed_board_is_drawn_in_a_moment() {
    use crate::frontend::{room::RoomData, stage::Stage};
    let dir = GameDir::open(std::path::PathBuf::from(std::env::var_os("NFSMW_GAME_DIR").unwrap())).unwrap();
    let start = Instant::now();
    let room = RoomData::read(&dir, Stage::SafeHouse).unwrap();
    let read = start.elapsed();
    let lines: Vec<Line> = (1..=15).map(|rank| line(rank, State::Beaten)).collect();
    let start = Instant::now();
    let Drawn(levels) = draw(&room, &lines).expect("the wall is in the room");
    let (drawn, bytes) = (start.elapsed(), levels.iter().map(Vec::len).sum::<usize>());
    println!("room read in {read:?}, board drawn in {drawn:?}, {} MiB", bytes >> 20);
    assert!(drawn < Duration::from_secs(3));
}

#[test]
fn a_rank_off_the_list_writes_nothing() {
    for rank in [0, 16] {
        assert_eq!(covered(&writing::write(&[line(rank, State::Next)], 768, 512).white), 0);
    }
}

#[test]
fn wiping_takes_the_writing_off_and_leaves_the_dark_spots() {
    let mut rgba = [90, 90, 90, 255].repeat(64 * 64);
    let mut dot = |x: usize, y: usize, grey: u8| rgba[(y * 64 + x) * 4..][..3].fill(grey);
    (10..50).for_each(|x| dot(x, 20, 200));
    dot(30, 40, 20);
    let wiped = Picture::from_rgba(64, 64, &rgba).unwrap().wiped();
    assert!(wiped.rgb[20 * 64 + 30][0] < 0.4, "the chalk line is gone");
    assert!(wiped.rgb[40 * 64 + 30][0] < 0.1, "a hole stays");
    assert!(Picture::from_rgba(64, 64, &rgba[..100]).is_none());
}

#[test]
fn the_levels_go_down_to_one_pixel() {
    let levels = levels(vec![128; 6 * 4 * 4], 6, 4);
    assert_eq!(levels.iter().map(Vec::len).collect::<Vec<_>>(), [96, 24, 4]);
    assert!(levels[2].iter().all(|v| *v == 128));
}
