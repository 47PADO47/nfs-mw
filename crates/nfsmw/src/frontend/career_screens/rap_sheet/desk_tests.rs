use super::*;

#[test]
fn the_pages_read_beside_the_main_list_have_no_list_of_their_own() {
    let kind = |name| Desk::of(name).map(|desk| desk.kind);
    assert_eq!(kind("rapsheetmain.fng"), Some(Kind::Main));
    assert_eq!(kind("rapsheetlogin2.fng"), Some(Kind::Login));
    assert_eq!(kind("rapsheettep.fng"), Some(Kind::TopPursuits));
    for name in ["rapsheetrs.fng", "rapsheetus.fng", "rapsheetcts.fng", "rapsheetpd.fng", "sms_mailboxes.fng"] {
        assert_eq!(kind(name), None, "{name}");
    }
}

#[test]
fn accept_opens_only_the_pages_with_a_list_behind_them() {
    let behind = |kind, at| Desk { inner: (), kind, listed: true, at, list: None, leaving: false }.behind();
    let opened: Vec<_> = (0..6).map(|at| behind(Kind::Main, at)).collect();
    let rows = [None, Some(Page::Vehicles), None, None, Some(Page::TopPursuits), Some(Page::Rankings)];
    assert_eq!(opened, rows);
    assert_eq!(behind(Kind::Vehicles, 1), None);
}
