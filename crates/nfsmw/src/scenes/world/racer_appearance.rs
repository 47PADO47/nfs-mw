//! Appearance for AI cars without a preset. See docs/specs/world-return-radio-and-rides.md.
//! The private cache key never goes to the vehicle database or becomes a driver's car name.

use blackbox_roads::{RandomSource, SplitMix};
use game_install::GameDir;
use nfsmw_data::car::customization::{Catalog, Category, Selection};
use nfsmw_data::car::{CarModel, LoadOptions, load_customized_driving};

use Category::{Body, Hood, Paint, RimPaint, Roof, Spoiler, Vinyl, Wheels, WindowTint};

const GROUPS: [&[Category]; 3] = [
    &[Body, Spoiler, Paint, Wheels, RimPaint],
    &[Paint, Vinyl],
    &[Body, Spoiler, Wheels, RimPaint, WindowTint, Roof, Hood, Paint, Vinyl],
];

/// Keep at most three assembled variants per vehicle in the world's model cache.
/// A slash cannot occur in an installed preset name.
pub(super) fn key(model: &str, human: bool, rng: &mut impl RandomSource) -> Option<String> {
    if human || model.contains(':') {
        return None;
    }
    Some(format!("{model}:/{}", rng.index(GROUPS.len())))
}

pub(super) fn variant(key: &str) -> Option<(&str, usize)> {
    let (model, group) = key.split_once(":/")?;
    let group = group.parse::<usize>().ok()?;
    (group < GROUPS.len()).then_some((model, group))
}

fn choose(catalog: &Catalog, group: usize, rng: &mut impl RandomSource) -> Selection {
    let mut ride = Selection::default();
    for &category in GROUPS[group] {
        let slot = category as usize;
        if category == RimPaint
            && !catalog.custom_rim_paint
            && !ride.parts[Wheels as usize].is_some_and(|wheel| catalog.paintable_wheels.contains(&wheel))
        {
            continue;
        }
        let choices = &catalog.choices[slot];
        // The shop omits the stock part from its choices. Leave the slot unset if it wins.
        let count = choices.len() + usize::from(catalog.stock[slot].is_some());
        if count == 0 {
            continue;
        }
        for _ in 0..15 {
            let Some(part) = choices.get(rng.index(count)) else { break };
            if category == Paint
                && catalog
                    .paint_swatch_order
                    .get(&part.hash)
                    .is_some_and(|&(_, brand)| brand == blackbox_hash::bstring_hash("PEARL"))
            {
                continue;
            }
            if category == Vinyl && catalog.part_groups.get(&part.hash) == Some(&8) {
                continue;
            }
            ride.parts[slot] = Some(part.hash);
            break;
        }
    }
    if let Some(vinyl) = ride.parts[Vinyl as usize] {
        let channels = catalog.vinyl_remaps.get(&vinyl).copied().unwrap_or_default();
        for (i, palette) in catalog.color_palettes.iter().take(channels.min(ride.vinyl_colors.len())).enumerate() {
            if !palette.is_empty() {
                let colour = &palette[rng.index(palette.len())];
                ride.vinyl_color_parts[i] = Some(colour.hash);
                ride.vinyl_colors[i] = Some(colour.rgb);
            }
        }
    }
    ride
}

/// Assemble on the loader thread. Seed by the variant, independently of load order and driving AI.
pub(super) fn assemble(dir: &GameDir, folder: &str, group: usize) -> anyhow::Result<CarModel> {
    let catalog = Catalog::load(dir, folder)?;
    let seed = (u64::from(blackbox_hash::bstring_hash(folder)) << 32) | group as u64;
    let ride = choose(&catalog, group, &mut SplitMix(seed));
    catalog.validate(&ride)?;
    let options = LoadOptions { lod: 'A', all_parts: false, preset: None };
    load_customized_driving(dir, folder, &options, &ride)
}

#[cfg(test)]
mod tests {
    use super::*;
    use nfsmw_data::car::customization::Choice;

    #[test]
    fn only_generic_ai_receives_a_variant() {
        let mut rng = SplitMix(1);
        assert!(key("CAR", true, &mut rng).is_none());
        assert!(key("CAR:BL14", false, &mut rng).is_none());
        assert_eq!(rng.0, 1);
        let mut groups = [false; 3];
        for _ in 0..40 {
            let key = key("CAR", false, &mut rng).unwrap();
            let (vehicle, group) = variant(&key).unwrap();
            assert_eq!(vehicle, "CAR");
            groups[group] = true;
        }
        assert_eq!(groups, [true; 3]);
        assert_eq!(variant("CAR:BL14"), None);
    }

    #[test]
    fn the_three_groups_draw_only_their_own_slots_and_skip_locked_vinyls() {
        let mut catalog = Catalog::default();
        for category in Category::ALL {
            let hash = category.slot() as u32;
            catalog.choices[category as usize].push(Choice {
                hash,
                label: String::new(),
                language_hash: None,
                carbon: false,
            });
        }
        catalog.paintable_wheels.insert(66);
        let slots = |catalog: &Catalog, group| {
            let selection = choose(catalog, group, &mut SplitMix(2));
            catalog.validate(&selection).unwrap();
            let mut ids: Vec<_> = selection.parts.into_iter().flatten().collect();
            ids.sort_unstable();
            ids
        };
        assert_eq!(slots(&catalog, 0), [23, 44, 66, 76, 78]);
        assert_eq!(slots(&catalog, 1), [76, 77]);
        assert_eq!(slots(&catalog, 2), [23, 44, 62, 63, 66, 76, 77, 78, 131]);
        catalog.part_groups.insert(77, 8);
        catalog.paintable_wheels.clear();
        assert_eq!(slots(&catalog, 2), [23, 44, 62, 63, 66, 76, 131]);
        catalog.paint_swatch_order.insert(76, (0, blackbox_hash::bstring_hash("PEARL")));
        assert!(slots(&catalog, 1).is_empty());
        assert!(choose(&Catalog::default(), 0, &mut SplitMix(1)).is_stock());
    }

    #[test]
    #[ignore = "requires installed car geometry and parts"]
    fn installed_opponents_assemble_all_three_looks() {
        let dir = GameDir::open(std::env::var_os("NFSMW_GAME_DIR").unwrap()).unwrap();
        for car in ["COBALTSS", "MUSTANGGT", "CAYMANS"] {
            let mut paints = std::collections::HashSet::new();
            for group in 0..3 {
                let model = assemble(&dir, car, group).unwrap();
                paints.insert(model.paint.as_ref().unwrap().name.clone());
                assert!(!model.placements.is_empty());
            }
            assert!(paints.len() > 1, "{car}: {paints:?}");
        }
    }
}
