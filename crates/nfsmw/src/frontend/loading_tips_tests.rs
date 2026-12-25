use super::*;
use crate::ui::tips::TIPS;

#[test]
fn consecutive_loads_show_different_tips() {
    let first = next_key();
    let second = next_key();
    assert_ne!(first, second);
    assert!(TIPS.contains(&first) && TIPS.contains(&second));
}

#[test]
fn both_loading_screens_share_a_slot() {
    use crate::frontend::factory::slot_for;
    use crate::frontend::ids::screen::{LOADING, LOADING_TIPS};
    use crate::frontend::logic::Args;
    use crate::ui::theme::ElementId;
    assert_eq!(slot_for(LOADING_TIPS, &Args::default()), Some(ElementId::Loading));
    assert_eq!(slot_for(LOADING, &Args::default()), Some(ElementId::Loading));
    assert!(!LoadingTips::plain().vertical(), "the package draws it until a list look does");
    assert_eq!(LoadingTips::with_key("BOUNTY").key, "BOUNTY");
}
