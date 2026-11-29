//! Review rv91's probes of commit 5374840b: the fade's traced records at
//! small N, the stream set's retarget (parts.rs ▸ InSet) across a second
//! change and after the set has started, and `pending` while retargeted.
//! A probe named `rv91_ok_…` held and records what was checked.

use ldh_interp::{Interp, Placement, TraceShape};
use ldh_ir::{FadePhase, TraceRecord};

use crate::support::{check, parse_clean};

fn go(src: &str, ticks: u32, p: Placement) -> Vec<TraceRecord> {
    let files = parse_clean("t.ldh", src);
    let checked = check(&files);
    let mut i = Interp::new(&checked).unwrap();
    i.set_shape(TraceShape {
        display: true,
        stream: true,
        ..TraceShape::default()
    });
    i.set_placement(p);
    (0..ticks)
        .map(|_| {
            i.tick(&[]).unwrap();
            i.record()
        })
        .collect()
}

fn tiles(rs: &[TraceRecord]) -> Vec<u32> {
    rs.iter()
        .map(|r| r.stream.as_ref().unwrap().tiles)
        .collect()
}

fn pending(rs: &[TraceRecord]) -> Vec<bool> {
    rs.iter()
        .map(|r| r.stream.as_ref().unwrap().sprites["lead"].pending)
        .collect()
}

fn fades(rs: &[TraceRecord]) -> Vec<Option<(u8, FadePhase)>> {
    rs.iter()
        .map(|r| r.stream.as_ref().unwrap().fade.map(|f| (f.shifts, f.phase)))
        .collect()
}

fn rows() -> String {
    let row = ".".repeat(20);
    vec![row; 18].join("\n")
}

/// A goes to B in tick 1 with `goto`; B shows a screen-sized map.
fn faded(goto: &str) -> String {
    format!(
        "game G {{ target: dmg, edition: 1 }}\ntiles ts (empty, wall)\n\
         map m cell 8 ram legend {{ '.': empty }} \"\"\"\n{}\n\"\"\"\n\
         scene A {{\n  wait 1\n  {goto}\n}}\n\
         scene B {{\n  map m\n  wait 40\n}}\nstart A\n",
        rows()
    )
}

/// `fade 1`: the `goto`'s tick traces none, the one fade-out tick 3, then
/// 3 while loading, one fade-in tick at 0, then none.
#[test]
fn rv91_ok_fade_1_traces_one_out_and_one_in() {
    use FadePhase::{Blank, In, Out};
    let f = fades(&go(
        &faded("goto B seamless fade 1"),
        9,
        Placement::default(),
    ));
    assert_eq!(
        f,
        [
            None,
            None,
            Some((3, Out)),
            Some((3, Blank)),
            Some((3, Blank)),
            Some((3, Blank)),
            Some((0, In)),
            None,
            None,
        ]
    );
}

/// `fade 2`: 1, 3 out; 2, 0 in.
#[test]
fn rv91_ok_fade_2_follows_04s_formula() {
    use FadePhase::{Blank, In, Out};
    let f = fades(&go(
        &faded("goto B seamless fade 2"),
        11,
        Placement::default(),
    ));
    assert_eq!(
        f,
        [
            None,
            None,
            Some((1, Out)),
            Some((3, Out)),
            Some((3, Blank)),
            Some((3, Blank)),
            Some((3, Blank)),
            Some((2, In)),
            Some((0, In)),
            None,
            None,
        ]
    );
}

fn holder_placement(set: u32, back: u32) -> Placement {
    let mut p = Placement::default();
    p.part_tiles.insert(("lead".into(), "hat".into()), 8);
    p.holds.insert(("B".into(), "lead".into()));
    p.stream_sets.insert(("A".into(), "B".into()), set);
    p.stream_sets.insert(("B".into(), "A".into()), back);
    p
}

/// A to B seamless, B holding lead and A not; B assigns the hat after
/// `b_wait` (empty: in its first tick).
fn into_holder(b_before: &str) -> String {
    format!(
        "game G {{ target: dmg, edition: 1 }}\ntiles ts (empty, wall)\n\
         sprite lead 16x16 (rest) part hat (bare, narrow, wide)\n\
         actor Singer 16x16 sprite lead {{ }}\n\
         map m cell 8 ram legend {{ '.': empty }} \"\"\"\n{}\n\"\"\"\n\
         scene A {{\n  wait 1\n  wait until !loading\n  goto B seamless\n}}\n\
         scene B {{\n  map m\n  spawn Singer\n{b_before}  lead.hat = .wide\n  wait 60\n}}\nstart A\n",
        rows()
    )
}

/// Retargeted into the set, lead is `pending` exactly while the set has
/// tiles left, and not after the record whose drain takes the last. The
/// entry queues the first part's 8 beside the set's 20 (Revision 1964;
/// question 853 (b)), and the assignment retargets it rather than adding
/// another 8.
#[test]
fn rv91_ok_a_retargeted_sprite_is_pending_until_the_set_is_queued() {
    let rs = go(&into_holder(""), 14, holder_placement(20, 0));
    let t = tiles(&rs);
    let p = pending(&rs);
    for k in 2..t.len() {
        assert_eq!(p[k], t[k] > 0, "tick {k}: tiles {t:?} pending {p:?}");
    }
    assert!(t.contains(&0) && t[1] == 26, "{t:?}");
}

/// Once some of the set has gone, the hat's tiles go on top (question 480
/// (c), as built).
#[test]
fn rv91_ok_an_assignment_after_the_set_starts_queues_on_top() {
    let rs = go(&into_holder("  wait 4\n"), 14, holder_placement(40, 0));
    let t = tiles(&rs);
    let p = pending(&rs);
    let rise = (1..t.len()).find(|&k| t[k] > t[k - 1]);
    assert!(rise.is_some(), "the hat's 8 went on top: {t:?} {p:?}");
    let k = rise.unwrap();
    assert!(t[k - 1] < 40, "after the set started: {t:?}");
}

/// A second entry into B, after a round trip through A that does not hold
/// lead: B's new set carries lead again, and the hat assigned in B's first
/// tick is retargeted again: no 8 on top.
#[test]
fn rv91_ok_a_second_change_into_the_holder_retargets_again() {
    let src = format!(
        "game G {{ target: dmg, edition: 1 }}\ntiles ts (empty, wall)\n\
         sprite lead 16x16 (rest) part hat (bare, narrow, wide)\n\
         actor Singer 16x16 sprite lead {{ }}\n\
         map m cell 8 ram legend {{ '.': empty }} \"\"\"\n{}\n\"\"\"\n\
         var k: u8 = 0\n\
         scene A {{\n  wait 1\n  wait until !loading\n  goto B seamless\n}}\n\
         scene B {{\n  map m\n  spawn Singer\n  k += 1\n  if k == 1 {{ lead.hat = .narrow }} else {{ lead.hat = .wide }}\n  \
         wait until !loading\n  if k == 1 {{ goto A seamless }}\n  wait 60\n}}\nstart A\n",
        rows()
    );
    let rs = go(&src, 40, holder_placement(20, 3));
    let t = tiles(&rs);
    let second = rs
        .iter()
        .enumerate()
        .filter(|(_, r)| r.scene == "B")
        .map(|(i, _)| i)
        .find(|&i| i >= 3 && rs[i - 1].scene != "B")
        .unwrap_or_else(|| {
            panic!(
                "{:?} {t:?}",
                rs.iter().map(|r| r.scene.clone()).collect::<Vec<_>>()
            )
        });
    assert_eq!(
        t[second], 26,
        "the second set and the part, retargeted: {t:?}"
    );
    assert!(t[second..].iter().all(|&n| n <= 26), "{t:?}");
    assert!(pending(&rs)[second + 1], "{:?} {t:?}", pending(&rs));
    assert!(!pending(&rs)[39]);
    assert_eq!(
        rs[39].stream.as_ref().unwrap().sprites["lead"].variants["hat"],
        "wide"
    );
}
