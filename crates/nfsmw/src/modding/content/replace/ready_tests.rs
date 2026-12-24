//! Sets that stay in effect when another comes or goes.

use std::collections::HashSet;
use std::sync::Arc;

use blackbox_hash::bstring_hash;

use super::super::Active;
use super::super::tests::pack;

#[test]
fn a_set_that_stays_is_not_made_ready_again_and_only_the_others_models_changed() {
    let (first, second) = (pack(), pack());
    let set = first.ready[0].set.clone();
    let kept = first.ready(&set).expect("the set is in effect");
    assert!(second.ready(&set).is_none(), "the same names from another reading are another set");
    let both = Active::merge(vec![kept.clone(), second.ready[0].clone()]);
    assert!(Arc::ptr_eq(&both.ready(&set).unwrap(), &kept));
    assert_eq!(both.conflicts().len(), 1);
    let stock = HashSet::from([bstring_hash("XT_STOCK")]);
    assert_eq!(Active::changed_models(None, Some(&first)), stock);
    assert_eq!(Active::changed_models(Some(&both), Some(&first)), stock);
    assert!(Active::changed_models(Some(&first), Some(&Active::merge(vec![kept]))).is_empty());
    assert!(Active::changed_models(None, None).is_empty());
}
