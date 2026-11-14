//! Review rv90's probes of commit 833e62db: seamless fades, the stream's
//! share, sprite parts and saved vars. A probe named `rv90_f…` is red and
//! confirms a finding; one named `rv90_ok_…` held and records what was
//! checked.

use ldh_interp::{Interp, Placement, TraceShape};
use ldh_ir::ast::StmtKind;
use ldh_ir::{FadePhase, TraceRecord};

use crate::support::{check, input, parse_clean, run};

const PARTS_HEAD: &str = "game G { target: dmg, edition: 1 }\n\
     sprite lead 16x16 (rest) part hat (bare, narrow, wide)\n\
     actor Singer 16x16 sprite lead { }\n";

/// Gives every top-level seamless `goto` of scene 0's script the `fade`
/// the source wrote, as seamless_fade.rs's stand-in does (the elaborator
/// drops it).
fn stand_in_for_fade(checked: &mut ldh_check::Checked<'_>, src: &str) {
    let Some(n) = src
        .split("seamless fade ")
        .nth(1)
        .and_then(|rest| rest.split_whitespace().next())
        .and_then(|n| n.parse::<u16>().ok())
    else {
        return;
    };
    for st in &mut checked.typed.scenes[0].script.block {
        if let StmtKind::Goto {
            seamless: Some(s), ..
        } = &mut st.kind
        {
            s.fade = Some(n);
        }
    }
}

fn go(src: &str, ticks: u32, p: Placement) -> Vec<TraceRecord> {
    let files = parse_clean("t.ldh", src);
    let mut checked = check(&files);
    stand_in_for_fade(&mut checked, src);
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

fn hat_placement(tiles: u32, holders: &[&str]) -> Placement {
    let mut p = Placement::default();
    p.part_tiles.insert(("lead".into(), "hat".into()), tiles);
    for h in holders {
        p.holds.insert(((*h).into(), "lead".into()));
    }
    p
}

/// 04 §7 ▸ Sprite parts: "the tiles whose version changed are added to the
/// stream". Assigning a part the variant it already has changes no
/// tile's version, so nothing streams and `pending` stays false. Red: the
/// interpreter queues the part's whole count on every assignment.
#[test]
fn rv90_f1_assigning_the_current_variant_streams_nothing() {
    let src = format!(
        "{PARTS_HEAD}scene A {{\n  spawn Singer\n  wait 1\n  lead.hat = .bare\n  wait 40\n}}\nstart A\n"
    );
    let rs = go(&src, 3, hat_placement(8, &["A"]));
    let l = &rs[1].stream.as_ref().unwrap().sprites["lead"];
    assert_eq!(l.variants["hat"], "bare");
    assert_eq!(tiles(&rs), [0, 0, 0], "no version changed");
    assert!(!l.pending, "nothing to land");
}

/// The share counts the tick's own writes: a 20-glyph text each tick is
/// 25 charged, so ⌊(170 − 8 − 25) ÷ 21⌋ = 6 tiles a tick, not 7.
#[test]
fn rv90_ok_the_share_counts_the_ticks_own_writes() {
    let src = format!(
        "{PARTS_HEAD}scene A {{\n  spawn Singer\n  every frame {{ text \"{}\" at (0, 0) }}\n  wait 1\n  lead.hat = .wide\n  wait 40\n}}\nstart A\n",
        "x".repeat(20)
    );
    let rs = go(&src, 6, hat_placement(20, &["A"]));
    assert_eq!(tiles(&rs), [0, 14, 8, 2, 0, 0]);
    assert!(
        rs[1..]
            .iter()
            .all(|r| r.display.unwrap().backlog.visible == 0)
    );
}

/// A program for the fade probes: A counts in `n`, goes to B in tick 1.
fn faded(goto: &str, a_extra: &str) -> String {
    let row = ".".repeat(20);
    let rows = vec![row; 18].join("\n");
    format!(
        "game G {{ target: dmg, edition: 1 }}\ntiles ts (empty, wall)\n\
         sprite lead 16x16 (rest) part hat (bare, narrow, wide)\n\
         actor Singer 16x16 sprite lead {{ }}\n\
         map m cell 8 ram legend {{ '.': empty }} \"\"\"\n{rows}\n\"\"\"\n\
         var n: u32 = 0\n\
         scene A {{\n  every frame {{ n += 1 }}\n{a_extra}  wait 1\n  {goto}\n}}\n\
         scene B {{\n  map m\n  wait 40\n}}\n\
         scene C {{\n  wait 40\n}}\nstart A\n"
    )
}

/// A `goto` of either kind during the fade-out changes nothing.
#[test]
fn rv90_ok_a_goto_during_the_fade_out_changes_nothing() {
    for kind in ["goto C", "goto C seamless"] {
        let extra = format!("  every frame {{ if ticks == 3 {{ {kind} }} }}\n");
        let rs = go(
            &faded("goto B seamless fade 4", &extra),
            8,
            Placement::default(),
        );
        let scenes: Vec<&str> = rs.iter().map(|r| r.scene.as_str()).collect();
        assert_eq!(scenes, ["A", "A", "A", "A", "A", "B", "B", "B"], "{kind}");
    }
}

/// `fade 3`: 04's formula gives 1, 2, 3 out and 2, 1, 0 in.
#[test]
fn rv90_ok_fade_3_follows_04s_formula() {
    use FadePhase::{Blank, In, Out};
    let rs = go(
        &faded("goto B seamless fade 3", ""),
        12,
        Placement::default(),
    );
    let f: Vec<_> = rs
        .iter()
        .map(|r| r.stream.as_ref().unwrap().fade.map(|f| (f.shifts, f.phase)))
        .collect();
    assert_eq!(
        f,
        [
            None,
            Some((0, Out)),
            Some((1, Out)),
            Some((2, Out)),
            Some((3, Out)),
            Some((3, Blank)),
            Some((3, Blank)),
            Some((3, Blank)),
            Some((2, In)),
            Some((1, In)),
            Some((0, In)),
            None,
        ]
    );
}

/// A part assigned during the fade-out: its tiles still waiting when the
/// new scene starts are discarded if it does not hold the sprite, kept if
/// it does.
#[test]
fn rv90_ok_a_wear_in_the_fade_out_follows_the_new_scenes_holdings() {
    let extra = "  every frame { if ticks == 3 { lead.hat = .wide } }\n";
    let src = faded("goto B seamless fade 4", extra);
    let rs = go(&src, 7, hat_placement(40, &["A"]));
    assert_eq!(tiles(&rs)[..6], [0, 0, 0, 33, 26, 0]);
    assert!(!rs[5].stream.as_ref().unwrap().sprites["lead"].pending);
    let rs = go(&src, 7, hat_placement(40, &["A", "B"]));
    assert_eq!(tiles(&rs)[..6], [0, 0, 0, 33, 26, 19]);
    assert!(rs[5].stream.as_ref().unwrap().sprites["lead"].pending);
    assert_eq!(
        rs[6].stream.as_ref().unwrap().sprites["lead"].variants["hat"],
        "wide",
        "the look survives"
    );
}

/// An array `saved` var comes back whole; a later write to it is undone.
#[test]
fn rv90_ok_an_array_saved_var_restores_whole() {
    let src = "game G { target: dmg, edition: 1, sram: 8192 }\n\
         var a: u8[3] = [1, 2, 3] saved\nvar s: u8 = 0\n\
         scene A {\n  a[1] = 9\n  save(0)\n  a[0] = 7\n  a[1] = 7\n  if restore(0) { s = a[0] + a[1] + a[2] }\n  wait 10\n}\nstart A\n";
    let files = parse_clean("t.ldh", src);
    let rs = run(&files, &input(1, &[])).unwrap();
    assert_eq!(rs[0].vars["s"], 1 + 9 + 3);
}
