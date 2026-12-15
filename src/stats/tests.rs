use super::*;

#[test]
fn formats() {
    assert_eq!(long(0.0), "0s");
    assert_eq!(long(42.9), "42s");
    assert_eq!(long(192.0), "3m 12s");
    assert_eq!(long(2.0 * 3600.0 + 14.0 * 60.0 + 5.0), "2h 14m 05s");
    assert_eq!(
        long(86400.0 + 2.0 * 3600.0 + 14.0 * 60.0 + 5.0),
        "1d 02h 14m 05s"
    );
    assert_eq!(secs(0.8), "1s");
    assert_eq!(secs(192.4), "3m 12s");
    assert_eq!(short(7.0), "0m 07s");
    assert_eq!(short(2.0 * 3600.0 + 14.0 * 60.0 + 5.0), "2h 14m");
    assert_eq!(short(86400.0 + 2.0 * 3600.0 + 59.0), "1d 02h");
}

#[test]
fn update_counts_only_active_effects() {
    let mut s = Stats::default();
    s.update(1.0, false);
    assert_eq!((s.age, s.ruffled, s.dragged), (1.0, 0.0, 0.0));
    s.update(0.5, true);
    s.drag_left = 1.0;
    s.update(0.5, false);
    s.update(0.5, false);
    s.update(0.5, false);
    assert_eq!(s.ruffled, 0.5);
    assert_eq!(s.dragged, 1.0);
    assert_eq!(s.age, 3.0);
}
