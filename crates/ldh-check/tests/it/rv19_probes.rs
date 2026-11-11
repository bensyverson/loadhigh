//! Probes from the independent review rv19 of checker gaps units 4 and 5
//! (frames and animations typed by their sprite, kind-scoped unknown names,
//! D-RASTER-TARGET; tuples by context, literal-only locals, `rand`, range
//! and pair binders) and of review rv18's fixes with the Forty-fourth round
//! (names declared twice, TileProps, the button sets alone). Each asserts
//! the behavior the design states; the ignored ones are red today, each
//! with its reason.

use ldh_diag::Diagnostic;

fn checked_files(files: &[(&str, &str)]) -> Vec<Diagnostic> {
    let parses: Vec<_> = files
        .iter()
        .map(|(name, src)| {
            let p = ldh_syntax::check(name, src);
            assert!(p.errors().is_empty(), "{src}\n{:?}", p.errors());
            p
        })
        .collect();
    ldh_check::check(&parses).diagnostics
}

fn checked(src: &str) -> Vec<Diagnostic> {
    checked_files(&[("t.ldh", src)])
}

fn show(ds: &[Diagnostic]) -> Vec<String> {
    ds.iter()
        .map(|d| format!("{}: {} :{}", d.code.name(), d.message, d.primary.line))
        .collect()
}

/// Each diagnostic as `CODE: message :line`.
fn all(src: &str) -> Vec<String> {
    show(&checked(src))
}

fn clean(src: &str) {
    assert_eq!(all(src), Vec::<String>::new(), "{src}");
}

const DECLS: &str = "var n: u8 = 0
var w: u16 = 0
var g: bool = false
";

fn with(body: &str) -> String {
    format!("{DECLS}{body}")
}

// ---- literal-only locals (03 ▸ Inference) ------------------------------------

/// 03 ▸ Inference promotes a local by the literals assigned to *it*. A
/// sibling block's local of the same name is another local, and its writes
/// do not reach this one.
#[test]
#[ignore = "red: literal_locals.rs keys an item's literal writes by name, so a sibling block's `x = 300` promotes this `x` to u16 (false D-NARROWING)"]
fn a_sibling_blocks_local_does_not_promote_this_one() {
    clean(&with(
        "proc p() {\n  if g {\n    var x = 0\n    x = 300\n    w = x\n  }\n  var x = 0\n  n = x\n}\n",
    ));
}

/// The same across two handlers of one actor: each handler's locals are
/// its own.
#[test]
#[ignore = "red: literal_locals.rs scans the whole actor once, so a local of one handler is promoted by another handler's writes (false D-NARROWING)"]
fn another_handlers_local_does_not_promote_this_one() {
    clean(&with(
        "actor A 8x8 {\n  on hit A {\n    var k = 0\n    k = 1000\n    w = k\n  }\n  every frame {\n    var k = 0\n    n = k\n  }\n}\n",
    ));
}

/// Two procs are two items: already independent (a pin).
#[test]
fn another_items_local_does_not_promote_this_one() {
    clean(&with(
        "proc q() {\n  var y = 0\n  y = 300\n  w = y\n}\nproc r() {\n  var y = 0\n  n = y\n}\n",
    ));
}

/// The local's own write still promotes it, in a nested block too (a pin).
#[test]
fn a_write_in_a_nested_block_promotes_its_local() {
    let got = all(&with(
        "proc p() {\n  var i = 0\n  for k in 0..3 {\n    i = 400\n  }\n  n = i\n}\n",
    ));
    assert_eq!(
        got,
        vec!["D-NARROWING: assigning u16 (i) to u8 var n loses bits :9"]
    );
}

/// A range binder and a later local of its name are typed apart (a pin).
#[test]
fn a_range_binder_and_a_later_local_of_its_name() {
    clean(&with(
        "proc p() {\n  for i in 0..10 {\n    n = i\n  }\n  var i = 0\n  i = 500\n  w = i\n}\n",
    ));
}

// ---- frames and animations (rulings ▸ Forty-third round 1) -------------------

/// A sprite declared after its actor, and two sprites sharing frame names,
/// check clean: frames are scoped to their sprite and read in no order.
#[test]
fn frames_read_in_any_order_and_scoped_to_their_sprite() {
    clean(
        "actor Hero 8x8 sprite hero {\n  every frame {\n    frame = stand\n    frame = walk1\n    anim walk\n  }\n}\nactor Foe 8x8 sprite foe {\n  every frame {\n    frame = stand\n    frame = idle\n  }\n}\nsprite hero 8x8 (stand, walk1, jump) {\n  walk: [stand, walk1] every 8\n}\nsprite foe 8x8 (stand, idle)\n",
    );
}

/// The sprite in another file than its actor (a pin).
#[test]
fn a_sprite_in_another_file_types_its_actors_frames() {
    let ds = checked_files(&[
        (
            "a.ldh",
            "actor Hero 8x8 sprite hero {\n  every frame {\n    frame = jmup\n  }\n}\n",
        ),
        ("b.ldh", "sprite hero 8x8 (stand, jump)\n"),
    ]);
    assert_eq!(
        show(&ds),
        vec!["D-UNKNOWN-FRAME: sprite hero has no frame jmup; nearest: jump :3"]
    );
}

// ---- a top-level name declared twice and the declared-and-imported fix --------

/// Applies every fix of `ds` to `src` (one file), as
/// forty_fourth_round.rs's helper does.
fn apply(src: &str, ds: &[Diagnostic]) -> String {
    let mut edits: Vec<_> = ds
        .iter()
        .flat_map(|d| d.fixes.iter())
        .map(|e| (e.span.start, e.span.end, e.replacement.clone()))
        .collect();
    edits.sort_by_key(|e| std::cmp::Reverse(e.0));
    let mut out = src.to_owned();
    for (s, e, r) in edits {
        out.replace_range(s..e, &r);
    }
    out
}

/// Two names of one `use` both declared: each diagnostic's fix leaves its
/// name out of the braces, and fixes applied together must still leave a
/// program that parses and checks clean.
#[test]
#[ignore = "red: imports.rs leave_out gives each name its own edit, and the two edits overlap (`step, ` and `, control`), so applied together they leave `use std.platformer { ` unclosed"]
fn two_declared_and_imported_names_of_one_use_fix_together() {
    let src = "use std.platformer { step, control }\nproc step(x: u8) {\n}\nproc control() {\n}\n";
    let ds = checked(src);
    assert_eq!(ds.len(), 2, "{:#?}", show(&ds));
    let out = apply(src, &ds);
    let p = ldh_syntax::check("t.ldh", &out);
    assert!(p.errors().is_empty(), "{out}\n{:?}", p.errors());
    clean(&out);
}

// ---- damaged input -------------------------------------------------------------

/// The new constructs, whole: every prefix of this, and every copy with one
/// line removed, is checked without a panic.
const NEW_CONSTRUCTS: &str = "use std.platformer { step, control }
proc step(x: u8) {
}
sfx blip from \"a.sfx\"
song tune from \"a.uge\"
sprite hero 8x8 (stand, walk1, jump) {
  walk: [stand, walk1] every 8
}
tiles ts (water, water2, wall)
tileprops ts { hazard: [wall], deadly: [wall] }
animtiles waves (water, water2) every 16
map level cell 8 tiles ts legend { '.': water } \"\"\"
.
\"\"\"
raster road scroll.x {
  lines 0..16: 0
}
record Foe { name: text, hp: u8 }
var foes: Foe[4]
var n: u8 = 0
actor Hero 8x8 sprite hero {
  on hit Hero as c { }
  every frame {
    frame = stand
    anim walk
    play blip
    music tune
    var x = 0
    x = 300
    let r = rand(0, 3)
    let p: v2 = (1, 2)
    pos += (1, 0)
    for i in 0..4 { n = i }
    for (i, f) in foes { n = f.hp }
    n = props_at(level, 0, 0).deadly as u8
    center(\"hi\", 3)
  }
}
test T \"x\" in Hero {
  tick 1
}
";

fn check_damaged(src: &str) {
    let p = ldh_syntax::check("t.ldh", src);
    let _ = ldh_check::check(&[p]);
}

#[test]
fn every_prefix_of_the_new_constructs_checks_without_a_panic() {
    for (i, _) in NEW_CONSTRUCTS.char_indices() {
        check_damaged(&NEW_CONSTRUCTS[..i]);
    }
}

#[test]
fn every_copy_with_a_line_removed_checks_without_a_panic() {
    let lines: Vec<&str> = NEW_CONSTRUCTS.lines().collect();
    for skip in 0..lines.len() {
        let src: String = lines
            .iter()
            .enumerate()
            .filter(|(i, _)| *i != skip)
            .map(|(_, l)| format!("{l}\n"))
            .collect();
        check_damaged(&src);
    }
}

/// 09 ▸ Sound effects: `sfx jump coin hurt from "assets/sfx/game.sfx"`
/// declares three sounds; `from` and the path are not names. Two such
/// lines declare no name twice.
#[test]
#[ignore = "red: symbols.rs declared_names takes every word of an sfx item after `sfx`, so `from` is a declared name and two `sfx … from` lines are a false D-MEMBER-TWICE"]
fn two_sfx_lines_with_from_declare_no_name_twice() {
    clean(
        "sfx blip from \"a.sfx\"\nsfx jump coin from \"b.sfx\"\nactor Hero 8x8 {\n  every frame {\n    play blip\n    play coin\n  }\n}\n",
    );
}

/// `from` is no sound: `play from` names nothing.
#[test]
#[ignore = "red: symbols.rs declared_names declares `from` as a sound of `sfx a from \"…\"`, so `play from` checks clean"]
fn from_is_not_a_sound() {
    let got =
        all("sfx blip from \"a.sfx\"\nactor Hero 8x8 {\n  every frame {\n    play from\n  }\n}\n");
    assert_eq!(got.len(), 1, "{got:#?}");
    assert!(
        got[0].starts_with("D-UNKNOWN-NAME: from is not declared"),
        "{got:#?}"
    );
}

/// A kind declared twice is refused once, at the later; its own body,
/// consistent with its own fields, adds no diagnostic of its own.
#[test]
#[ignore = "red: symbols.rs drops the later actor's fields but items.rs still walks its body as `actor A`, against the first A's fields, so its own field reads `mp is not declared` (twice)"]
fn a_kind_declared_twice_is_refused_once() {
    let got = all(
        "actor A 8x8 {\n  hp: u8 = 1\n}\nactor A 8x8 {\n  mp: u8 = 1\n  every frame {\n    mp = 2\n  }\n}\n",
    );
    assert_eq!(got.len(), 1, "{got:#?}");
    assert!(
        got[0].starts_with("D-MEMBER-TWICE: A is named twice"),
        "{got:#?}"
    );
}
