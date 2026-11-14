//! `goto X seamless fade N` and `loading` (04 §7 ▸ Tile data under
//! `seamless`, and the seamless fade; leaf 5ZlUlV): ticks never stop, the
//! old scene's other trails run the N fade-out ticks, the new scene runs
//! blank while it is `loading`, then N fade-in ticks; the stream set's
//! tiles take the room each tick's other writes leave, last in phase 6.
//! Traced as 06 ▸ Trace format ▸ Streaming in the trace says. Expected
//! values are worked by hand on the `dmg` profile (B = 170, E = 5, H = 8;
//! a tile is 16 bytes, charged 21). The stream set is injected: the
//! placement that makes it is not built (open question 475).

use ldh_interp::{Interp, Placement, TraceShape};
use ldh_ir::ast::StmtKind;
use ldh_ir::{FadePhase, TraceRecord};

use crate::support::{check, parse_clean};

/// Scene A counts every tick in `n` and goes to B in tick 1; B shows a
/// screen-sized map, counts on, and notes in `done` the tick its script
/// first reads `loading` false.
fn program(goto: &str, b_extra: &str) -> String {
    let row = ".".repeat(20);
    let rows = vec![row; 18].join("\n");
    format!(
        "game G {{ target: dmg, edition: 1 }}\ntiles ts (empty, wall)\n\
         map m cell 8 ram legend {{ '.': empty }} \"\"\"\n{rows}\n\"\"\"\n\
         var n: u32 = 0\nvar done: u32 = 0\n\
         scene A {{\n  every frame {{ n += 1 }}\n  wait 1\n  {goto}\n}}\n\
         scene B {{\n  map m\n  every frame {{ n += 1 }}\n{b_extra}  wait until !loading\n  done = ticks\n  wait 40\n}}\n\
         scene C {{\n  wait 40\n}}\nstart A\n"
    )
}

/// The elaborator drops `fade N` from `goto X seamless fade N` (it gives
/// `Seamless { fade: None }`; the probe below), so until it is fixed in
/// ldh-check this gives the `fade` the source wrote to every seamless
/// `goto` at the top of scene A's script.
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

fn run(src: &str, ticks: u32, streams: Placement) -> Vec<TraceRecord> {
    let files = parse_clean("t.ldh", src);
    let mut checked = check(&files);
    stand_in_for_fade(&mut checked, src);
    let mut i = Interp::new(&checked).unwrap();
    i.set_shape(TraceShape {
        display: true,
        stream: true,
        ..TraceShape::default()
    });
    i.set_placement(streams);
    (0..ticks)
        .map(|_| {
            i.tick(&[]).unwrap();
            i.record()
        })
        .collect()
}

/// A placement whose change from A to B streams `tiles`.
fn sets(tiles: u32) -> Placement {
    let mut p = Placement::default();
    p.stream_sets.insert(("A".into(), "B".into()), tiles);
    p
}

fn var(r: &TraceRecord, name: &str) -> i64 {
    r.vars[name]
}

/// `(shifts, phase)` after each tick, None outside a fade.
fn fades(rs: &[TraceRecord]) -> Vec<Option<(u8, FadePhase)>> {
    rs.iter()
        .map(|r| r.stream.as_ref().unwrap().fade.map(|f| (f.shifts, f.phase)))
        .collect()
}

fn loading(rs: &[TraceRecord]) -> Vec<bool> {
    rs.iter()
        .map(|r| r.stream.as_ref().unwrap().loading)
        .collect()
}

/// `fade 4` is 0, 1, 2, 3 out, 3 while `loading`, then 3, 2, 1, 0 in
/// (04's own figure); the map draw is 458 charged, so it lands in the
/// drain of B's third tick, tick 8, and B's script reads `loading` false
/// in tick 9, the first fade-in tick. Every tick runs a handler.
#[test]
fn a_faded_change_runs_every_tick_and_clears_loading_when_the_draw_lands() {
    use FadePhase::{Blank, In, Out};
    let rs = run(
        &program("goto B seamless fade 4", ""),
        14,
        Placement::default(),
    );
    let scenes: Vec<&str> = rs.iter().map(|r| r.scene.as_str()).collect();
    assert_eq!(scenes[..7], ["A", "A", "A", "A", "A", "B", "B"]);
    for (t, r) in rs.iter().enumerate() {
        assert_eq!(var(r, "n"), t as i64 + 1, "a handler ran in tick {t}");
    }
    assert_eq!(
        fades(&rs),
        [
            None,
            Some((0, Out)),
            Some((0, Out)),
            Some((1, Out)),
            Some((2, Out)),
            Some((3, Out)),
            Some((3, Blank)),
            Some((3, Blank)),
            Some((3, Blank)),
            Some((3, In)),
            Some((2, In)),
            Some((1, In)),
            Some((0, In)),
            None,
        ]
    );
    let mut want = vec![false; 14];
    want[5] = true;
    want[6] = true;
    want[7] = true;
    assert_eq!(loading(&rs), want);
    assert_eq!(var(&rs[13], "done"), 9);
}

/// The stream set's tiles wait behind the map draw and then go 7 a tick:
/// none while the draw leaves under 21 (ticks 6 to 8), then 7, 7 and 6.
/// `loading` clears in the drain that lands the last of them.
#[test]
fn the_stream_set_drains_at_the_share_04_gives_and_holds_loading() {
    let streams = sets(20);
    let rs = run(&program("goto B seamless fade 4", ""), 17, streams);
    let tiles: Vec<u32> = rs
        .iter()
        .map(|r| r.stream.as_ref().unwrap().tiles)
        .collect();
    assert_eq!(
        tiles,
        [0, 0, 0, 0, 0, 20, 20, 20, 20, 13, 6, 0, 0, 0, 0, 0, 0]
    );
    let backlog: Vec<u32> = rs
        .iter()
        .map(|r| r.display.unwrap().backlog.visible)
        .collect();
    assert_eq!(
        backlog[6..12],
        [300, 150, 0, 0, 0, 0],
        "each share lands whole"
    );
    let l = loading(&rs);
    assert!(l[6..11].iter().all(|&b| b) && !l[11], "{l:?}");
    assert_eq!(var(&rs[16], "done"), 12);
    assert_eq!(
        rs[15].stream.as_ref().unwrap().fade.map(|f| f.shifts),
        Some(0)
    );
}

/// A seamless change without a fade streams the same way and shows no
/// fade; a scene entered through a cut is never `loading`.
#[test]
fn an_unfaded_change_streams_with_no_fade() {
    let streams = sets(8);
    let rs = run(&program("goto B seamless", ""), 8, streams);
    assert_eq!(rs[2].scene, "B");
    assert!(fades(&rs).iter().all(Option::is_none));
    let tiles: Vec<u32> = rs
        .iter()
        .map(|r| r.stream.as_ref().unwrap().tiles)
        .collect();
    assert_eq!(tiles, [0, 8, 8, 8, 8, 1, 0, 0]);
    assert_eq!(
        loading(&rs),
        [false, true, true, true, true, true, false, false]
    );
    let cut = run(&program("goto B", ""), 4, Placement::default());
    assert_eq!(loading(&cut), [false; 4]);
    assert_eq!(var(&cut[3], "done"), 2, "read false in B's first tick");
}

/// Until `loading` is false and the fade-in has ended, another `goto`
/// stops its trail and changes nothing; once it has, one changes.
#[test]
fn a_goto_during_the_change_changes_nothing() {
    let early = "  every frame { if ticks == 7 { goto C } }\n";
    let rs = run(
        &program("goto B seamless fade 4", early),
        10,
        Placement::default(),
    );
    assert!(rs[6..].iter().all(|r| r.scene == "B"));
    let late = "  every frame { if ticks == 13 { goto C } }\n";
    let rs = run(
        &program("goto B seamless fade 4", late),
        15,
        Placement::default(),
    );
    assert_eq!(rs[12].scene, "B");
    assert_eq!(rs[13].scene, "C");
}

/// During the fade-out the issuing trail has stopped, and the old scene's
/// other trails still run; they are aborted in the last fade-out tick.
#[test]
fn the_fade_out_runs_the_old_scenes_other_trails() {
    // `n` counts in A's handler through tick 5, the last fade-out tick.
    let rs = run(
        &program("goto B seamless fade 4", ""),
        7,
        Placement::default(),
    );
    assert_eq!(var(&rs[5], "n"), 6);
    assert_eq!(rs[4].scene, "A");
    assert_eq!(rs[5].scene, "B", "the record after the change tick");
}

/// The typed AST carries `fade N` (part 12 ▸ The typed AST). Red: the
/// elaborator reads N as an operand, and the parser leaves it a token.
#[test]
#[ignore = "red probe: the elaborator drops `fade N` from a seamless goto (ldh-check)"]
fn the_typed_ast_keeps_the_fade() {
    let src = program("goto B seamless fade 4", "");
    let files = parse_clean("t.ldh", &src);
    let checked = check(&files);
    let fade = checked.typed.scenes[0]
        .script
        .block
        .iter()
        .find_map(|st| match &st.kind {
            StmtKind::Goto { seamless, .. } => *seamless,
            _ => None,
        })
        .and_then(|s| s.fade);
    assert_eq!(fade, Some(4));
}
