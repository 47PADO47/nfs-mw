use super::*;

#[test]
fn the_strip_follows_the_pack_while_custom_uses_large_pictures() {
    assert_eq!(side(64, false), 64);
    assert_eq!(side(256, false), 256);
    assert_eq!(side(64, true), 256);
    assert_eq!(large(CONTROLS), CONTROLS);
    let assets = UiAssets::empty();
    for symbol in SYMBOLS {
        assert_eq!(assets.image(symbol).unwrap().width, 64);
        assert_eq!(assets.image(large(symbol)).unwrap().width, 256);
    }
}

#[test]
fn only_active_challenges_below_fifteen_replace_the_number() {
    for stage in [0, 15, 16, 255] {
        assert_eq!(blacklist(stage, false), TOP_15);
    }
    assert_eq!(blacklist(1, true), TOP_15);
    let mut keys = std::collections::HashSet::new();
    for stage in 1..=14 {
        let key = blacklist(stage, false);
        assert_ne!(key, TOP_15);
        assert!(keys.insert(key));
        assert_eq!(large(key), key);
    }
}

#[test]
#[ignore = "requires installed menu pictures"]
fn installed_menu_art_keeps_the_badge_and_gears() {
    let dir = game_install::GameDir::open(std::env::var_os("NFSMW_GAME_DIR").unwrap()).unwrap();
    let assets = UiAssets::load(&dir).unwrap();
    let original = assets.image(TOP_15).unwrap();
    let mut numbers = std::collections::HashSet::new();
    for stage in 1..=15 {
        let badge = assets.image(blacklist(stage, false)).unwrap();
        assert_eq!((badge.width, badge.height), (original.width, original.height));
        let scale = badge.width as usize / 64;
        for (i, (old, new)) in original.rgba.as_chunks::<4>().0.iter().zip(badge.rgba.as_chunks::<4>().0).enumerate() {
            let x = i % badge.width as usize / scale;
            let y = i / badge.width as usize / scale;
            if stage == 15 || !(19..44).contains(&x) || !(23..46).contains(&y) || (stage >= 10 && x < 30) {
                assert_eq!(old, new, "stage {stage} at {x},{y}");
            }
        }
        assert!(numbers.insert(badge.rgba), "repeated number at {stage}");
    }
    let base = assets.image(CONTROLS).unwrap();
    for id in [GAMEPAD, DISCORD, MODS, HUD] {
        let icon = assets.image(id).unwrap();
        assert_eq!(icon.width, base.width);
        let top = (base.width * base.height / 5 * 4) as usize;
        let teeth = icon.rgba[..top].as_chunks::<4>().0.iter().filter(|p| p[0] > 170 && p[3] > 175).count();
        assert!(teeth > 12);
        if id == HUD {
            assert_eq!(base.rgba[..top], icon.rgba[..top]);
        }
        assert_ne!(base.rgba, icon.rgba);
    }
}
