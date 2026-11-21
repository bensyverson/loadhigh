//! Trail shapes, record offsets, raise links and raise rules, against S2's
//! hand-lowered order ROMs (S2's retired layout/*.json ▸ `$at`, which names
//! each record's resume: the record's offset, plus 2 for a T record).

use ldh_ir::lir::{KindStep, Raise, Shape, WalkStep};

use crate::support::{kind, lower, scene};

/// Each non-D trail's (shape, record offset, link) in trail order.
fn records(k: &ldh_ir::lir::Kind) -> Vec<(Shape, u16, bool)> {
    k.trails
        .iter()
        .filter_map(|t| t.record.map(|r| (t.shape, r, t.link)))
        .collect()
}

#[test]
fn r13_wait_records_sit_where_s2_put_them() {
    let p = lower("r13-wait");
    // S2: Early [+16] (T at +14); Late [+16, +20, +24] (T at +14, +18, +22).
    assert_eq!(records(kind(&p, "Early")), [(Shape::T, 14, false)]);
    assert_eq!(
        records(kind(&p, "Late")),
        [
            (Shape::T, 14, false),
            (Shape::T, 18, false),
            (Shape::T, 22, false)
        ]
    );
    // Early's `on press b` and Late's `on press start` never wait: D.
    assert_eq!(kind(&p, "Early").trails[0].shape, Shape::D);
    assert_eq!(kind(&p, "Late").trails[3].shape, Shape::D);
}

#[test]
fn a_yield_entered_ahead_of_its_emitter_is_t_and_one_behind_is_r() {
    // r19-press: Late's `wait press a` handler is entered from the scene,
    // ahead of the walk: T (Errata 5). Early's `wait press b` handler is
    // entered from Late, behind: R. The `wait until` handler is R.
    let p = lower("r19-press");
    assert_eq!(records(kind(&p, "Early")), [(Shape::R, 14, false)]);
    assert_eq!(
        records(kind(&p, "Late")),
        [(Shape::T, 14, false), (Shape::R, 18, false)]
    );
}

#[test]
fn a_raisable_record_in_a_scene_with_a_suspend_site_has_a_link() {
    // r19-freeze: S2 [+18, +24, +30], each T record after a 2-byte link.
    let p = lower("r19-freeze");
    assert_eq!(
        records(kind(&p, "Late")),
        [
            (Shape::T, 16, true),
            (Shape::T, 22, true),
            (Shape::T, 28, true)
        ]
    );
    // The scene's own records: `on press a` (a yield) at +1, main at +3.
    let f = scene(&p, "F");
    let own: Vec<_> = f.trails.iter().filter_map(|t| t.record).collect();
    assert_eq!(own, [1, 3]);
    assert!(f.suspends && f.raise_marks);
}

#[test]
fn a_pooled_others_issuer_tests_its_owner_and_records_its_slot() {
    // r19-owner: W is `lead` (+14), then a link and a T record (+17).
    let p = lower("r19-owner");
    let w = kind(&p, "W");
    assert_eq!(records(w), [(Shape::T, 17, true)]);
    assert_eq!(w.record_size, 21);
    let sites = &w.trails[0].owner_test;
    assert_eq!(sites.len(), 1, "the owner test");
    assert!(p.suspend_sites[sites[0]].pooled && p.suspend_sites[sites[0]].others);
}

#[test]
fn a_kind_shared_by_two_scenes_has_one_layout() {
    // r19-m: J's record has its link in both scenes (S2: wJ+18).
    let p = lower("r19-m");
    assert_eq!(records(kind(&p, "J")), [(Shape::T, 16, true)]);
    assert_eq!(records(kind(&p, "L")), [(Shape::R, 14, false)]);
}

/// The raise rule of `scene`'s dispatch of `event` into kind `k`.
fn raise_into(p: &ldh_ir::lir::Program, scene_name: &str, event: &str, k: &str) -> Vec<Raise> {
    let e = p.events.iter().position(|n| n == event).unwrap();
    let ki = p.kinds.iter().position(|x| x.name == k).unwrap();
    let s = scene(p, scene_name);
    let d = s.dispatches.iter().find(|d| d.event == e).unwrap();
    d.entries
        .iter()
        .filter(|en| matches!(en.owner, ldh_ir::lir::OwnerAt::Slot { kind, .. } if kind == ki))
        .map(|en| en.raise.clone())
        .collect()
}

#[test]
fn a_raise_is_static_where_every_emitter_agrees_and_compares_where_they_differ() {
    let p = lower("r19-m");
    // In A only K, ahead of J, emits `go`.
    assert_eq!(raise_into(&p, "A", "go", "J"), [Raise::Always]);
    // In B, K is ahead of J and M behind it (Errata 9).
    assert!(matches!(
        raise_into(&p, "B", "go", "J")[..],
        [Raise::Compare { .. }]
    ));
    // r13-wait: the scene emits `ping`, ahead of every kind.
    let p = lower("r13-wait");
    assert_eq!(
        raise_into(&p, "W", "ping", "Late"),
        [Raise::Always, Raise::Always]
    );
    // Late emits `retreat` into Early, behind it.
    assert_eq!(raise_into(&p, "W", "retreat", "Early"), [Raise::Never]);
}

#[test]
fn a_kill_is_followed_by_the_kill_test_and_an_event_handler_is_not_walked() {
    // r13-walk's Mortal: `on doom` never waits (not in the walk); the
    // first and third `every frame` can kill; the main script is R at +15.
    let p = lower("r13-walk");
    let m = kind(&p, "Mortal");
    assert_eq!(
        m.walk,
        [
            KindStep::Trail(1),
            KindStep::KillTest,
            KindStep::Trail(2),
            KindStep::Trail(3),
            KindStep::KillTest,
            KindStep::Trail(4),
        ]
    );
    assert_eq!(records(m), [(Shape::R, 15, false)]);
}

#[test]
fn the_walk_freezes_at_the_statement_and_jumps_into_the_second_walk_before_a_raised_record() {
    let p = lower("r19-freeze");
    let f = scene(&p, "F");
    assert!(matches!(
        &f.walk[..],
        [
            WalkStep::SceneTrail(0),
            WalkStep::FreezeTest {
                into_second: true,
                ..
            },
            WalkStep::SceneTrail(1),
            WalkStep::Slots(_),
        ]
    ));
}
