//! The platformer's three frozen traces (fixtures/traces/plat-*), reproduced
//! by the interpreter (leaf JOXGM2, criterion LTl): every field of every
//! record byte for byte but `at` and `wrote`, which 06 ▸ Trace format does
//! not compare and which name statements by the S2 prototype's source
//! lines: `@L<n>`, a line of examples/platformer/platformer.ldh, and `@K<n>`, a line
//! of project/design/05-runtime-kernels.md, each as it stood at the freeze
//! (project/gotchas.md, 2026-11-13). Those two are checked structurally:
//! the same owners, trails and written paths in the same order, each
//! statement the one [`LINES`] maps the prototype's tag to. The table maps
//! each tag S2's retired plat_program.py puts on a statement to the line of
//! that statement in fixtures/programs/plat.ldh (`@L<n>`) or
//! crates/ldh-std/std/platformer.ldh (`@platformer:L<n>`), as the
//! interpreter names statements with `TraceShape::lines`.
//!
//! An actor's `frame` is compared like every other field: the traces were
//! frozen again with 04 §7 ▸ Animation's counter as ruled (rulings ▸
//! Eighty-second round 7, question 436), which until then they did not
//! carry, so 34, 21 and 108 actor-ticks' `frame` were set aside here.
//!
//! Two tags are not S2's: `@H1` and `@H2` name the game's own hazard flag,
//! which replaced the kernel's `State.hurt` in the kernel audit's P2 (a)
//! (2026-11-22), and scripts/plat_hazard_refreeze.py wrote them where S2's
//! `@K236` and `@L97` wrote `body.hurt`.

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
    ("@K125", &["@platformer:L41"]),
    // if vel.x > k.max_x { vel.x = k.max_x }
    ("@K126", &["@platformer:L42"]),
    // vel.x -= k.accel
    ("@K128", &["@platformer:L44"]),
    // if vel.x < -k.max_x { vel.x = -k.max_x }
    ("@K129", &["@platformer:L45"]),
    // vel.x -= k.decel
    ("@K131", &["@platformer:L47"]),
    // vel.x += k.decel
    ("@K134", &["@platformer:L50"]),
    // vel.y += k.gravity
    ("@K140", &["@platformer:L56"]),
    // if vel.y > k.max_fall { vel.y = k.max_fall }
    ("@K141", &["@platformer:L57"]),
    // if pad.jump { body.buffer_left = k.buffer } else if body.buffer_left...
    // (the prototype's `pressed.a`, read through `pad()` since the kernel audit's P1)
    ("@K147", &["@platformer:L63"]),
    // if !body.grounded && body.coyote_left > 0 { body.coyote_left -= 1 }
    ("@K148", &["@platformer:L64"]),
    // vel.y = k.jump                           // replaces this tick's gr...
    ("@K150", &["@platformer:L67"]),
    // body.buffer_left = 0
    ("@K151", &["@platformer:L68"]),
    // body.coyote_left = 0
    ("@K152", &["@platformer:L69"]),
    // if pad.short && vel.y < k.release { vel.y = k.release }   // variab...
    // (the prototype's `released.a`, read through `pad()` since P1)
    ("@K154", &["@platformer:L72"]),
    // body.was_grounded = body.grounded
    ("@K164", &["@platformer:L81"]),
    // body.grounded = landed
    ("@K165", &["@platformer:L82"]),
    // if landed { body.coyote_left = k.coyote }
    ("@K166", &["@platformer:L83"]),
    // pos.x += vel.x
    ("@K174", &["@platformer:L91"]),
    // pos.x = ceil(pos.x) - ((edge - cell_start(c) + 1) as px)   // last ...
    ("@K181", &["@platformer:L98"]),
    // vel.x = 0
    ("@K182", &["@platformer:L99"]),
    // pos.x = floor(pos.x) + ((cell_start(c + 1) - edge) as px)  // first...
    ("@K188", &["@platformer:L105"]),
    // vel.x = 0
    ("@K189", &["@platformer:L106"]),
    // pos.y += vel.y
    ("@K196", &["@platformer:L113"]),
    // pos.y = ceil(pos.y) - ((edge - cell_start(r) + 1) as px)   // feet ...
    ("@K204", &["@platformer:L121"]),
    // vel.y = 0
    ("@K205", &["@platformer:L122"]),
    // pos.y = floor(pos.y) + ((cell_start(r + 1) - edge) as px)
    ("@K212", &["@platformer:L129"]),
    // vel.y = 0
    ("@K213", &["@platformer:L130"]),
    // w.squashed = true
    ("@L61", &["@L87"]),
    // vel.y = -3
    ("@L62", &["@L88"]),
    // play stomp_sfx
    ("@L63", &["@L89"]),
    // killed = true
    ("@L65", &["@L91"]),
    // if hit.exit { Level.won = true }
    ("@L73", &["@L100"]),
    // animate(self)
    ("@L74", &["@L101"]),
    // wait until hurt || killed (the prototype's `body.hurt`, the game's flag since P2)
    ("@L77", &["@L104"]),
    // dead = true
    ("@L78", &["@L105"]),
    // anim none
    ("@L79", &["@L106"]),
    // frame = hero.slain
    ("@L80", &["@L107"]),
    // vel = (0, -3)
    ("@L82", &["@L109"]),
    // vel.y = min(vel.y + 0.25, 4)
    ("@L85", &["@L112"]),
    // pos.y += vel.y
    ("@L86", &["@L113"]),
    // yield
    ("@L87", &["@L114"]),
    // wait 90
    ("@L90", &["@L117"]),
    // lives -= 1
    ("@L92", &["@L119"]),
    // pos = START
    ("@L95", &["@L122"]),
    // vel = (0, 0)
    ("@L96", &["@L123"]),
    // body = platformer.State()
    ("@L97", &["@L124"]),
    // killed = false
    ("@L98", &["@L126"]),
    // dead = false
    ("@L99", &["@L127"]),
    // if held.left { h.flip = true }
    ("@L104", &["@L132"]),
    // if held.right { h.flip = false }
    ("@L105", &["@L133"]),
    // h.anim = none
    ("@L107", &["@L135"]),
    // h.frame = if h.vel.y < 0 { hero.jump } else { hero.fall }
    ("@L108", &["@L136"]),
    // h.anim = hero.run
    ("@L110", &["@L138"]),
    // h.anim = none
    ("@L112", &["@L140"]),
    // h.frame = hero.idle
    ("@L113", &["@L141"]),
    // dir = -dir / flip = dir < 0
    ("@L124", &["@L153", "@L154"]),
    // if dir > 0 { pos.x += 0.5 } else { pos.x -= 0.5 }
    ("@L125", &["@L156"]),
    // anim walk
    ("@L127", &["@L158"]),
    // wait until squashed
    ("@L128", &["@L159"]),
    // anim none
    ("@L129", &["@L160"]),
    // frame = walker.flat
    ("@L130", &["@L161"]),
    // wait 30
    ("@L131", &["@L162"]),
    // settile(level, c.x, c.y, level_tiles.empty)
    ("@L139", &["@L170"]),
    // coins += 1
    ("@L140", &["@L171"]),
    // settile(level, 19, 11, level_tiles.door_open)
    ("@L144", &["@L175"]),
    // settile(level, 19, 12, level_tiles.door_open)
    ("@L145", &["@L176"]),
    // wait until won
    ("@L157", &["@L188"]),
    // wait press start
    ("@L160", &["@L191"]),
    // lives = 3
    ("@L167", &["@L198"]),
    // coins = 0
    ("@L168", &["@L199"]),
    // wait press start
    ("@L173", &["@L204"]),
    // if hit.hazard { hurt = true }
    ("@H1", &["@L97"]),
    // hurt = false
    ("@H2", &["@L125"]),
];

/// The record with `at` and `wrote` left out, as JSON.
fn compared(r: &TraceRecord) -> String {
    let mut r = r.clone();
    r.at = BTreeMap::new();
    r.wrote = None;
    r.to_json_line()
}

/// Whether the prototype's `tag` stands for our statement `ours`.
fn mapped(tag: &str, ours: &str) -> bool {
    LINES.iter().any(|(t, s)| *t == tag && s.contains(&ours))
}

/// Checks `case` as the module says, panicking at the first difference.
fn reproduce(case: &str) {
    let (got, want_text) = case_records(case);
    let want: Vec<TraceRecord> = want_text
        .lines()
        .map(|l| TraceRecord::from_json_line(l).unwrap())
        .collect();
    assert_eq!(got.len(), want.len(), "{case}: record count");
    for (i, (g, w)) in got.iter().zip(&want).enumerate() {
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
    reproduce("plat-exit");
}

#[test]
fn plat_mash_reproduces() {
    reproduce("plat-mash");
}

#[test]
fn plat_run_reproduces() {
    reproduce("plat-run");
}
