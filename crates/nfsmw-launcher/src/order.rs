//! Moving a mod in the list. The list shows the mod that wins at the top. The game compares two numbers, a mod's priority and, where
//! those are equal, its place in the load order; a move changes as few priorities as it can.

use std::cmp::Reverse;

use nfsmw_config::modding::priority::Priorities;

/// What decides a mod's place.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Place {
    pub id: String,
    /// The priority its own `mod.toml` gives.
    pub own: i32,
    /// The one in effect.
    pub priority: i32,
    /// Its place in the load order; the later one wins a tie.
    pub loaded: usize,
}

/// The key the list is sorted by: the mod that wins first.
pub fn rank(place: &Place) -> Reverse<(i32, usize)> {
    Reverse((place.priority, place.loaded))
}

/// Move the mod at `from` to `to` in the sorted list `places`. The mods it passes keep their order.
pub fn shift(places: &mut Vec<Place>, from: usize, to: usize) {
    if from >= places.len() || to >= places.len() || from == to {
        return;
    }
    let mut moved = places.remove(from);
    // Just above what is below it now, or just below what is above it when it went to the bottom.
    moved.priority = match (places.get(to), to.checked_sub(1).and_then(|above| places.get(above))) {
        (Some(below), _) => below.priority,
        (None, Some(above)) => above.priority.saturating_sub(i32::from(moved.loaded > above.loaded)),
        (None, None) => moved.priority,
    };
    places.insert(to, moved);
    // From there up, each mod must win from the one below it.
    for index in (0..=to).rev() {
        let Some(below) = places.get(index + 1) else { continue };
        let (priority, loaded) = (below.priority, below.loaded);
        let place = &mut places[index];
        if (place.priority, place.loaded) > (priority, loaded) {
            // The moved mod may still be in the right place by its own number; everything above it then is too.
            if index < to {
                break;
            }
            continue;
        }
        place.priority = priority.saturating_add(i32::from(place.loaded < loaded));
    }
}

/// The numbers to save: those that differ from what the mods say themselves. `before` keeps the numbers of mods that are not here now.
pub fn to_save(places: &[Place], before: &Priorities) -> Priorities {
    let mut out = before.clone();
    for place in places {
        match place.priority == place.own {
            true => out.remove(&place.id),
            false => out.insert(place.id.clone(), place.priority),
        };
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn list(numbers: &[i32]) -> Vec<Place> {
        let place = |(loaded, priority): (usize, &i32)| Place {
            id: char::from(b'a' + loaded as u8).to_string(),
            own: *priority,
            priority: *priority,
            loaded,
        };
        let mut places: Vec<Place> = numbers.iter().enumerate().map(place).collect();
        places.sort_by_key(rank);
        places
    }

    fn ids(places: &[Place]) -> String {
        places.iter().map(|place| place.id.as_str()).collect()
    }

    /// Every move in lists with ties and gaps ends where it was dropped, also after the game sorts it again.
    #[test]
    fn a_moved_mod_ends_where_it_was_put_and_the_rest_keep_their_order() {
        for numbers in [&[0, 0, 0, 0, 0][..], &[5, 0, 0, 480, 506], &[3, 2, 1, 0, -1], &[-1000, 7, 7, 1, 1]] {
            let start = list(numbers);
            for from in 0..start.len() {
                for to in 0..start.len() {
                    let mut wanted = start.clone();
                    let moved = wanted.remove(from);
                    wanted.insert(to, moved);
                    let mut places = start.clone();
                    shift(&mut places, from, to);
                    places.sort_by_key(rank);
                    assert_eq!(ids(&places), ids(&wanted), "{numbers:?}: {from} to {to}: {places:?}");
                }
            }
        }
    }

    #[test]
    fn a_move_touches_few_numbers_and_only_those_are_saved() {
        let mut places = list(&[0, 0, 0, 0]);
        assert_eq!(ids(&places), "dcba");
        shift(&mut places, 3, 0);
        let before = Priorities::from([("gone".into(), 4), ("d".into(), 9)]);
        assert_eq!(to_save(&places, &before), Priorities::from([("gone".into(), 4), ("a".into(), 1)]));
        shift(&mut places, 0, 9);
        assert_eq!(ids(&places), "adcb", "a place past the end is no move");
    }
}
