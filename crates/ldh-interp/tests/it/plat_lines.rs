//! The platformer's three frozen traces (fixtures/traces/plat-*), reproduced
//! by the interpreter (leaf JOXGM2, criterion LTl): every field of every
//! record byte for byte but `at` and `wrote`, which 06 ▸ Trace format does
//! not compare and which name statements by the S2 prototype's source
//! lines: `@L<n>`, a line of spikes/s4/platformer.ldh, and `@K<n>`, a line
//! of project/design/05-runtime-kernels.md, each as it stood at the freeze
//! (project/gotchas.md, 2026-11-13). Those two are checked structurally:
//! the same owners, trails and written paths in the same order, each
//! statement the one [`LINES`] maps the prototype's tag to. The table maps
//! each tag spikes/s2/plat_program.py puts on a statement to the line of
//! that statement in fixtures/programs/plat.ldh (`@L<n>`) or
//! crates/ldh-std/std/platformer.ldh (`@platformer:L<n>`), as the
//! interpreter names statements with `TraceShape::lines`.
//!
//! One field differs by a rule, not a defect: an actor's `frame` while it
//! plays an animation. The traces were frozen with S2's counter, copied
//! from S7's ROM, which a new animation never restarts and which steps for
//! a frozen actor too; 04 §7 ▸ Animation, as ruled (rulings ▸ Twelfth
//! round 18), restarts the cycle at a different animation's first frame
//! and stops a frozen actor's. The interpreter follows the ruling, so the
//! `_reproduces` tests set such a `frame` aside where both sides play an
//! animation, asserting how many times (04 Revision 148's 34, 21 and 108),
//! and the `_frames` probes, which do not, stay red until the
//! traces are frozen again or the ruling changes (question 436).

use std::collections::BTreeMap;

use ldh_ir::TraceRecord;

use super::traces::case_records;

/// Each prototype tag the frozen traces carry and the statements it may
/// stand for, each with its text. Built by [`derive`] and checked by hand
/// against plat_program.py's tagged statements: every tag is one statement
/// but `@L124`, which plat_program.py puts on both assignments of the
/// walker's turn (its lines 310 and 311 tag `dir = -dir` and `flip = dir <
/// 0` with the `if`'s line).
const LINES: &[(&str, &[&str])] = &[
    // vel.x += k.accel
    ("@K125", &["@platformer:L34"]),
    // if vel.x > k.max_x { vel.x = k.max_x }
    ("@K126", &["@platformer:L35"]),
    // vel.x -= k.accel
    ("@K128", &["@platformer:L37"]),
    // if vel.x < -k.max_x { vel.x = -k.max_x }
    ("@K129", &["@platformer:L38"]),
    // vel.x -= k.decel
    ("@K131", &["@platformer:L40"]),
    // vel.x += k.decel
    ("@K134", &["@platformer:L43"]),
    // vel.y += k.gravity
    ("@K140", &["@platformer:L49"]),
    // if vel.y > k.max_fall { vel.y = k.max_fall }
    ("@K141", &["@platformer:L50"]),
    // if pressed.a { body.buffer_left = k.buffer } else if body.buffer_le...
    ("@K147", &["@platformer:L56"]),
    // if !body.grounded && body.coyote_left > 0 { body.coyote_left -= 1 }
    ("@K148", &["@platformer:L57"]),
    // vel.y = k.jump                           // replaces this tick's gr...
    ("@K150", &["@platformer:L59"]),
    // body.buffer_left = 0
    ("@K151", &["@platformer:L60"]),
    // body.coyote_left = 0
    ("@K152", &["@platformer:L61"]),
    // if released.a && vel.y < k.release { vel.y = k.release }   // varia...
    ("@K154", &["@platformer:L63"]),
    // body.was_grounded = body.grounded
    ("@K164", &["@platformer:L71"]),
    // body.grounded = landed
    ("@K165", &["@platformer:L72"]),
    // if landed { body.coyote_left = k.coyote }
    ("@K166", &["@platformer:L73"]),
    // pos.x += vel.x
    ("@K174", &["@platformer:L81"]),
    // pos.x = ceil(pos.x) - ((edge - cell_start(c) + 1) as px)   // last ...
    ("@K181", &["@platformer:L88"]),
    // vel.x = 0
    ("@K182", &["@platformer:L89"]),
    // pos.x = floor(pos.x) + ((cell_start(c + 1) - edge) as px)  // first...
    ("@K188", &["@platformer:L95"]),
    // vel.x = 0
    ("@K189", &["@platformer:L96"]),
    // pos.y += vel.y
    ("@K196", &["@platformer:L103"]),
    // pos.y = ceil(pos.y) - ((edge - cell_start(r) + 1) as px)   // feet ...
    ("@K204", &["@platformer:L111"]),
    // vel.y = 0
    ("@K205", &["@platformer:L112"]),
    // pos.y = floor(pos.y) + ((cell_start(r + 1) - edge) as px)
    ("@K212", &["@platformer:L119"]),
    // vel.y = 0
    ("@K213", &["@platformer:L120"]),
    // if p.hazard { body.hurt = true }
    ("@K236", &["@platformer:L143"]),
    // w.squashed = true
    ("@L61", &["@L82"]),
    // vel.y = -3
    ("@L62", &["@L83"]),
    // play stomp_sfx
    ("@L63", &["@L84"]),
    // killed = true
    ("@L65", &["@L86"]),
    // if hit.exit { Level.won = true }
    ("@L73", &["@L94"]),
    // animate(self)
    ("@L74", &["@L95"]),
    // wait until body.hurt || killed
    ("@L77", &["@L98"]),
    // dead = true
    ("@L78", &["@L99"]),
    // anim none
    ("@L79", &["@L100"]),
    // frame = hero.slain
    ("@L80", &["@L101"]),
    // vel = (0, -3)
    ("@L82", &["@L103"]),
    // vel.y = min(vel.y + 0.25, 4)
    ("@L85", &["@L106"]),
    // pos.y += vel.y
    ("@L86", &["@L107"]),
    // yield
    ("@L87", &["@L108"]),
    // wait 90
    ("@L90", &["@L111"]),
    // lives -= 1
    ("@L92", &["@L113"]),
    // pos = START
    ("@L95", &["@L116"]),
    // vel = (0, 0)
    ("@L96", &["@L117"]),
    // body = platformer.State()
    ("@L97", &["@L118"]),
    // killed = false
    ("@L98", &["@L119"]),
    // dead = false
    ("@L99", &["@L120"]),
    // if held.left { h.flip = true }
    ("@L104", &["@L125"]),
    // if held.right { h.flip = false }
    ("@L105", &["@L126"]),
    // h.anim = none
    ("@L107", &["@L128"]),
    // h.frame = if h.vel.y < 0 { hero.jump } else { hero.fall }
    ("@L108", &["@L129"]),
    // h.anim = hero.run
    ("@L110", &["@L131"]),
    // h.anim = none
    ("@L112", &["@L133"]),
    // h.frame = hero.idle
    ("@L113", &["@L134"]),
    // dir = -dir / flip = dir < 0
    ("@L124", &["@L146", "@L147"]),
    // if dir > 0 { pos.x += 0.5 } else { pos.x -= 0.5 }
    ("@L125", &["@L149"]),
    // anim walk
    ("@L127", &["@L151"]),
    // wait until squashed
    ("@L128", &["@L152"]),
    // anim none
    ("@L129", &["@L153"]),
    // frame = walker.flat
    ("@L130", &["@L154"]),
    // wait 30
    ("@L131", &["@L155"]),
    // settile(level, c.x, c.y, level_tiles.empty)
    ("@L139", &["@L163"]),
    // coins += 1
    ("@L140", &["@L164"]),
    // settile(level, 19, 11, level_tiles.door_open)
    ("@L144", &["@L168"]),
    // settile(level, 19, 12, level_tiles.door_open)
    ("@L145", &["@L169"]),
    // wait until won
    ("@L157", &["@L181"]),
    // wait press start
    ("@L160", &["@L184"]),
    // lives = 3
    ("@L167", &["@L191"]),
    // coins = 0
    ("@L168", &["@L192"]),
    // wait press start
    ("@L173", &["@L197"]),
];

/// The record with `at` and `wrote` left out, as JSON.
fn compared(r: &TraceRecord) -> String {
    let mut r = r.clone();
    r.at = BTreeMap::new();
    r.wrote = None;
    r.to_json_line()
}

/// `g` and `w` with each actor's `frame` set to 0 where both sides play an
/// animation (`anim` not 0) and the frames differ; how many were.
fn counter_aside(g: &TraceRecord, w: &TraceRecord) -> (TraceRecord, TraceRecord, usize) {
    let (mut g, mut w) = (g.clone(), w.clone());
    let mut n = 0;
    for (a, b) in g.actors.iter_mut().zip(w.actors.iter_mut()) {
        let playing = |r: &ldh_ir::ActorRecord| r.fields.get("anim").is_some_and(|v| *v != 0);
        if playing(a) && playing(b) && a.fields.get("frame") != b.fields.get("frame") {
            a.fields.insert("frame".into(), 0);
            b.fields.insert("frame".into(), 0);
            n += 1;
        }
    }
    (g, w, n)
}

/// Whether the prototype's `tag` stands for our statement `ours`.
fn mapped(tag: &str, ours: &str) -> bool {
    LINES.iter().any(|(t, s)| *t == tag && s.contains(&ours))
}

/// How a check treats an actor's `frame` while both sides play an
/// animation.
#[derive(Clone, Copy)]
enum Frames {
    /// Set aside where they differ, which must happen exactly this many
    /// times over the case (04 Revision 148's counts), so a regression in
    /// the animation step fails rather than hiding in the set-aside.
    Aside(usize),
    /// Compared like every other field.
    Compared,
}

/// Checks `case` as the module says, panicking at the first difference.
fn reproduce(case: &str, frames: Frames) {
    let (got, want_text) = case_records(case);
    let want: Vec<TraceRecord> = want_text
        .lines()
        .map(|l| TraceRecord::from_json_line(l).unwrap())
        .collect();
    assert_eq!(got.len(), want.len(), "{case}: record count");
    let mut aside = 0;
    for (i, (g, w)) in got.iter().zip(&want).enumerate() {
        let (g, w, n) = match frames {
            Frames::Aside(_) => counter_aside(g, w),
            Frames::Compared => (g.clone(), w.clone(), 0),
        };
        aside += n;
        let (g, w) = (&g, &w);
        let (gc, wc) = (compared(g), compared(w));
        assert!(
            gc == wc,
            "{case}: tick {} differs\n got: {gc}\nwant: {wc}",
            i + 1
        );
        let keys = |r: &TraceRecord| -> Vec<(String, String)> {
            r.at.iter()
                .flat_map(|(o, t)| t.keys().map(move |k| (o.clone(), k.clone())))
                .collect()
        };
        assert_eq!(
            keys(g),
            keys(w),
            "{case}: tick {}: `at`'s owners and trails",
            i + 1
        );
        for (o, trails) in &w.at {
            for (trail, tag) in trails {
                let ours = &g.at[o][trail];
                assert!(
                    mapped(tag, ours),
                    "{case}: tick {}: at {o}.{trail}: the prototype's {tag}, ours {ours}",
                    i + 1
                );
            }
        }
        let (gw, ww) = (
            g.wrote.clone().unwrap_or_default(),
            w.wrote.clone().unwrap_or_default(),
        );
        let paths =
            |ws: &[ldh_ir::FieldWrite]| ws.iter().map(|w| w.path.clone()).collect::<Vec<_>>();
        assert_eq!(
            paths(&gw),
            paths(&ww),
            "{case}: tick {}: `wrote`'s paths",
            i + 1
        );
        for (a, b) in gw.iter().zip(&ww) {
            assert!(
                mapped(&b.statement, &a.statement),
                "{case}: tick {}: {} written by the prototype's {}, ours {}",
                i + 1,
                b.path,
                b.statement,
                a.statement
            );
        }
    }
    if let Frames::Aside(want) = frames {
        assert_eq!(aside, want, "{case}: actor-ticks' `frame` set aside");
    }
}

/// Prints the tag-to-statement pairs the three cases' `wrote` and `at`
/// align, for building [`LINES`]: `cargo test -p ldh-interp --test it
/// plat_lines::derive -- --ignored --nocapture`.
#[test]
#[ignore = "a tool: prints the alignment LINES is built from"]
fn derive() {
    let mut pairs: BTreeMap<String, std::collections::BTreeSet<String>> = BTreeMap::new();
    for case in ["plat-exit", "plat-mash", "plat-run"] {
        let (got, want_text) = case_records(case);
        for (g, l) in got.iter().zip(want_text.lines()) {
            let w = TraceRecord::from_json_line(l).unwrap();
            for (a, b) in g
                .wrote
                .clone()
                .unwrap_or_default()
                .iter()
                .zip(w.wrote.unwrap_or_default())
            {
                if a.path == b.path {
                    pairs
                        .entry(b.statement)
                        .or_default()
                        .insert(a.statement.clone());
                }
            }
            for (o, trails) in &w.at {
                for (t, tag) in trails {
                    if let Some(ours) = g.at.get(o).and_then(|x| x.get(t)) {
                        pairs.entry(tag.clone()).or_default().insert(ours.clone());
                    }
                }
            }
        }
    }
    for (tag, ours) in pairs {
        println!("{tag}\t{ours:?}");
    }
}

#[test]
fn plat_exit_reproduces() {
    reproduce("plat-exit", Frames::Aside(34));
}

#[test]
fn plat_mash_reproduces() {
    reproduce("plat-mash", Frames::Aside(21));
}

#[test]
fn plat_run_reproduces() {
    reproduce("plat-run", Frames::Aside(108));
}

#[test]
#[ignore = "red probe: the traces carry S2's animation counter, which 04 §7 as ruled restarts (question 436)"]
fn plat_exit_frames() {
    reproduce("plat-exit", Frames::Compared);
}

#[test]
#[ignore = "red probe: the traces carry S2's animation counter, which 04 §7 as ruled restarts (question 436)"]
fn plat_mash_frames() {
    reproduce("plat-mash", Frames::Compared);
}

#[test]
#[ignore = "red probe: the traces carry S2's animation counter, which 04 §7 as ruled restarts (question 436)"]
fn plat_run_frames() {
    reproduce("plat-run", Frames::Compared);
}
