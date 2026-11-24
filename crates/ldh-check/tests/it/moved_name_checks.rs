//! Name-level and type-dependent checks the walk over the CST gave alone,
//! moved out of it (question 428 (c), leaf `n3OK3g`; design part 12 ▸
//! Where the checks no judge owns live): each keeps the walk's wording,
//! span, item and severity. What each move newly reaches: a report beside
//! another error, which must stay one report.

use ldh_diag::Diagnostic;

/// A refused statement put beside each case, an error the walk still
/// gives.
const OTHER: &str = "proc other() {\n  let x: u8 = true\n}\n";

fn parses(src: &str) -> [ldh_syntax::Parse; 1] {
    let parse = ldh_syntax::check("t.ldh", src);
    assert!(parse.errors().is_empty(), "{:?}", parse.errors());
    [parse]
}

fn diags(src: &str) -> Vec<Diagnostic> {
    ldh_check::check(&parses(src)).diagnostics
}

/// Each diagnostic of `code` in `src`, as `item: [spanned text] message`.
fn reports(src: &str, code: &str) -> Vec<String> {
    diags(src)
        .iter()
        .filter(|d| d.code.name() == code)
        .map(|d| {
            format!(
                "{}: [{}] {}",
                d.item.as_deref().unwrap_or(""),
                &src[d.primary.start..d.primary.end],
                d.message
            )
        })
        .collect()
}

// ---- D-AMBIGUOUS-NAME -----------------------------------------------------

const CELLS: &str = "use std.grid { Cell, Gridded }\nuse std.topdown { Cell, Gridded }\n";
const STEPS: &str = "use std.platformer { step }\nuse std.sequencer { step }\n";
const CELL: &str = "Cell: std.grid.Cell and std.topdown.Cell both imported";
const STEP: &str = "step: std.platformer.step and std.sequencer.step both imported";

/// Every written type the walk resolved: a top-level binding's, a field's
/// (record, owner, event, union payload, protocol), a parameter's, a
/// result's, a local's annotation and a cast's target.
#[test]
fn an_ambiguous_written_type_is_not_the_walks_at_any_type() {
    let src = format!(
        "{CELLS}var c: Cell? = none\nrecord R {{ c: Cell }}\nunion U {{ V(c: Cell), W }}\nprotocol P {{\n  c: Cell\n}}\nevent E(c: Cell)\nscene S {{\n  c: Cell? = none\n}}\nfn f(k: Cell?) -> Cell? {{\n  let j: Cell? = none\n  return j\n}}\n"
    );
    assert_eq!(
        reports(&src, "D-AMBIGUOUS-NAME"),
        [
            format!("var c: [Cell] {CELL}"),
            format!("record R: [Cell] {CELL}"),
            format!("union U: [Cell] {CELL}"),
            format!("protocol P: [Cell] {CELL}"),
            format!("event E: [Cell] {CELL}"),
            format!("scene S: [Cell] {CELL}"),
            format!("fn f: [Cell] {CELL}"),
            format!("fn f: [Cell] {CELL}"),
            format!("fn f: [Cell] {CELL}"),
        ]
    );
}

#[test]
fn an_ambiguous_cast_target_is_not_the_walks() {
    let src = format!("{CELLS}proc p() {{\n  let k = 3 as Cell\n}}\n");
    assert_eq!(
        reports(&src, "D-AMBIGUOUS-NAME"),
        [format!("proc p: [Cell] {CELL}")]
    );
}

#[test]
fn an_ambiguous_conformance_is_not_the_walks() {
    let src = format!("{CELLS}actor Rock: Gridded 16x16 {{\n  hp: u8 = 1\n}}\n");
    assert_eq!(
        reports(&src, "D-AMBIGUOUS-NAME"),
        ["actor Rock: [Gridded] Gridded: std.grid.Gridded and std.topdown.Gridded both imported"]
    );
}

/// A call, a value read and an assigned place, each a use of the name.
#[test]
fn an_ambiguous_value_callee_or_place_is_not_the_walks() {
    let src = format!("{STEPS}proc p() {{\n  step()\n  let k = step\n  step = 1\n}}\n");
    assert_eq!(
        reports(&src, "D-AMBIGUOUS-NAME"),
        [
            format!("proc p: [step] {STEP}"),
            format!("proc p: [step] {STEP}"),
            format!("proc p: [step] {STEP}"),
        ]
    );
}

#[test]
fn an_ambiguous_use_is_reported_once_beside_another_error() {
    let src = format!("{STEPS}{CELLS}{OTHER}proc p(c: Cell) {{\n  step()\n}}\n");
    assert_eq!(
        reports(&src, "D-AMBIGUOUS-NAME"),
        [
            format!("proc p: [Cell] {CELL}"),
            format!("proc p: [step] {STEP}")
        ]
    );
}

/// A local of the name hides the import: nothing is ambiguous.
#[test]
fn a_local_hiding_an_ambiguous_name_is_no_use_of_it() {
    let src = format!("{STEPS}proc p() {{\n  let step: u8 = 1\n  let k: u8 = step\n}}\n");
    assert_eq!(reports(&src, "D-AMBIGUOUS-NAME"), Vec::<String>::new());
}

// ---- D-HOLE-FORMAT --------------------------------------------------------

/// A format no template defines, and one the value's type does not take,
/// in a callable's body and in a top-level `let`'s template; an untyped
/// hole still names an undefined format.
#[test]
fn a_holes_format_is_not_the_walks() {
    let src = "var n: u8 = 3\nlet T = \"{n:.1}\"\nproc p() {\n  let s = \"{n:02x} {n:3} {nosuch:x} {n:+}\"\n}\n";
    assert_eq!(
        reports(src, "D-HOLE-FORMAT"),
        [
            "let T: [.1] {n:.1} formats a u8 value with .1, which takes an fx or px value",
            "proc p: [02x] {n:02x} has the format 02x, which no template defines",
            "proc p: [x] {nosuch:x} has the format x, which no template defines",
        ]
    );
}

#[test]
fn a_holes_format_is_reported_once_beside_another_error() {
    let src = format!("{OTHER}var n: u8 = 3\nproc p() {{\n  let s = \"{{n:.1}}\"\n}}\n");
    assert_eq!(
        reports(&src, "D-HOLE-FORMAT"),
        ["proc p: [.1] {n:.1} formats a u8 value with .1, which takes an fx or px value"]
    );
}

/// `"{b?.hp:.1}"`: the chain's optional is refused, its format not read.
#[test]
fn a_chains_hole_names_its_optional_not_its_format() {
    let src = "actor B 8x8 {\n  hp: u8 = 1\n}\nproc p(b: B?) {\n  let s = \"{b?.hp:.1}\"\n}\n";
    assert_eq!(reports(src, "D-HOLE-FORMAT"), Vec::<String>::new());
}

/// A width or a zero-padded width past 255, the most the ROM's hole
/// descriptors spell (a byte), is refused whatever the value's type
/// (review rv218 F2), before whether the type takes a width at all; 255
/// and a zero-padded 255 stand.
#[test]
fn a_width_past_the_most_a_width_may_be_is_refused() {
    let src = "var n: u8 = 3\nvar name: text = \"x\"\nproc p() {\n  let s = \"{n:256} {n:0300} {name:5000000000}\"\n}\n";
    assert_eq!(
        reports(src, "D-HOLE-FORMAT"),
        [
            "proc p: [256] {n:256} has the width 256; a width is at most 255",
            "proc p: [0300] {n:0300} has the width 0300; a width is at most 255",
            "proc p: [5000000000] {name:5000000000} has the width 5000000000; a width is at most 255",
        ]
    );
}

#[test]
fn the_most_a_width_may_be_stands() {
    let src = "var n: u8 = 3\nproc p() {\n  let s = \"{n:255} {n:0255} {n:+} {n}\"\n}\n";
    assert_eq!(reports(src, "D-HOLE-FORMAT"), Vec::<String>::new());
}

// ---- L-SHADOWS-FRAME ------------------------------------------------------

const HERO: &str = "sprite hero 8x8 (stand, walk1, ticks, top, spot) {\n  walk: [stand, walk1] every 8\n}\nrecord At { x: u8 }\nevent Hit(spot: u8)\n";

fn lint(name: &str, what: &str, look: &str) -> String {
    format!(
        "actor Hero, handler every frame: [{name}] {name} in actor Hero names {what}, which hides {look} {name} of sprite hero"
    )
}

/// Each kind of declaration a bare name finds before the frame: a field
/// (written as a place's base), a top-level `var`, a local, an inlined
/// top-level `let`, a built-in, and a local read as a field's base; an
/// animation is named as one; a handler's binder is a local. The sum of
/// `walk`, `top` and `ticks` is D-MIXED-TYPES at `walk`'s start too, which
/// once sorted the resolver's two copies of the lint apart (owners.rs ▸
/// merge).
#[test]
fn a_name_hiding_a_frame_is_not_the_walks() {
    let src = format!(
        "{HERO}var walk1: u8 = 0\nlet top = 3\nactor Hero 8x8 sprite hero {{\n  stand: u8 = 0\n  every frame {{\n    stand = 1\n    let walk: u8 = walk1\n    let n: u8 = walk + top + ticks\n    let spot = At(x: 1)\n    let m: u8 = spot.x\n  }}\n}}\nactor Twin 8x8 sprite hero {{\n  on Hit(spot) {{\n    let k: u8 = spot\n  }}\n}}\nproc p() {{\n  emit Hit(1)\n}}\n"
    );
    let mut want = vec![
        lint("stand", "its field", "frame"),
        lint("walk1", "a top-level declaration", "frame"),
        lint("walk", "a local", "animation"),
        lint("top", "a top-level declaration", "frame"),
        lint("ticks", "a built-in", "frame"),
        lint("spot", "a local", "frame"),
    ];
    want.push(
        "actor Twin, handler on Hit(spot): [spot] spot in actor Twin names a local, which hides frame spot of sprite hero"
            .to_owned(),
    );
    assert_eq!(reports(&src, "L-SHADOWS-FRAME"), want);
}

/// A declaration's name as a field's base, a callee, a frame itself and a
/// qualified frame: no lint.
#[test]
fn a_declaration_as_a_fields_base_or_a_frame_itself_is_not_named() {
    let src = format!(
        "{HERO}var spot: At = At(x: 1)\nfn stand() -> u8 {{\n  return 1\n}}\nactor Hero 8x8 sprite hero {{\n  every frame {{\n    let m: u8 = spot.x + stand()\n    frame = walk1\n    frame = hero.top\n  }}\n}}\n"
    );
    assert_eq!(reports(&src, "L-SHADOWS-FRAME"), Vec::<String>::new());
}

#[test]
fn a_name_hiding_a_frame_is_reported_once_beside_another_error() {
    let src = format!(
        "{HERO}{OTHER}actor Hero 8x8 sprite hero {{\n  stand: u8 = 0\n  every frame {{ stand += 1 }}\n  on press a {{ stand = 0 }}\n}}\n"
    );
    assert_eq!(
        reports(&src, "L-SHADOWS-FRAME"),
        [lint("stand", "its field", "frame")]
    );
}

// ---- D-TYPE-AS-VALUE for a part's enum --------------------------------------

const LEAD: &str = "sprite lead 16x16 (rest) part hat (bare, wide)\n";
const HAT: &str = "[lead.Hat] lead.Hat is the enum of part hat, a type, not a value";

/// `lead.Hat` read, written, written through a field, and lent.
#[test]
fn a_parts_enum_as_a_value_or_place_is_not_the_walks() {
    let src = format!(
        "{LEAD}proc g(inout x: u8) {{\n}}\nproc p() {{\n  let x: u8 = lead.Hat\n  lead.Hat = .wide\n  lead.Hat.y = 1\n  g(&lead.Hat)\n}}\n"
    );
    let got: Vec<String> = diags(&src)
        .iter()
        .filter(|d| d.code.name() == "D-TYPE-AS-VALUE")
        .map(|d| {
            format!(
                "{}: [{}] {} | {}",
                d.item.as_deref().unwrap_or(""),
                &src[d.primary.start..d.primary.end],
                d.message,
                d.remedy.as_deref().unwrap_or("")
            )
        })
        .collect();
    let one =
        format!("proc p: {HAT} | write the part, lead.hat, or one of its variants, lead.Hat.bare");
    assert_eq!(got, [one.clone(), one.clone(), one.clone(), one]);
}

#[test]
fn a_parts_enum_as_a_value_is_reported_once_beside_another_error() {
    let src = format!("{LEAD}{OTHER}proc p() {{\n  let x: u8 = lead.Hat\n}}\n");
    assert_eq!(reports(&src, "D-TYPE-AS-VALUE"), [format!("proc p: {HAT}")]);
}

/// A frame, a part and a part's variant are values; no refusal.
#[test]
fn a_frame_a_part_or_a_variant_is_no_parts_enum() {
    let src = format!(
        "{LEAD}actor Singer 16x16 sprite lead {{\n  every frame {{\n    frame = lead.rest\n    let h = lead.hat\n    lead.hat = lead.Hat.wide\n  }}\n}}\n"
    );
    assert_eq!(reports(&src, "D-TYPE-AS-VALUE"), Vec::<String>::new());
}

// ---- D-ARRAY-RULE-NOT-FILL ------------------------------------------------

fn fill(item: &str, expr: &str, what: &str) -> String {
    format!(
        "{item}: [{expr}] an array rule outside a top-level let is a fill, so it cannot use {what} ({expr})"
    )
}

/// A fill's name, a parameter, a local, a `var`, a field, a proc call and
/// `rand`, in a callable, a top-level `var`, a record's and an actor's
/// field defaults, a handler and a test; a nested rule judges its own.
#[test]
fn a_fill_reading_run_time_state_is_not_the_walks() {
    let src = "var g: u8 = 0\nproc q() -> u8 {\n  return 1\n}\nvar t: u8[4] = [for i in 0..4: rand(0, 3)]\nrecord R { b: u8[2] = [for i in 0..2: i] }\nactor A 8x8 {\n  hp: u8 = 1\n  buf: u8[4] = [for i in 0..4: 1]\n  every frame {\n    let c: u8[2] = [for i in 0..2: hp]\n  }\n}\nproc p(n: u8) {\n  let k: u8 = 1\n  let a: u8[2] = [for i in 0..2: n]\n  let b: u8[2] = [for i in 0..2: k + g]\n  let c: u8[2] = [for i in 0..2: q()]\n  let d: u8[2][2] = [for i in 0..2: [for j in 0..2: 1]]\n  let e: u8[2][2] = [for i in 0..2: [for j in 0..2: j]]\n}\ntest T \"t\" {\n  let f: u8[2] = [for i in 0..2: g]\n}\n";
    assert_eq!(
        reports(src, "D-ARRAY-RULE-NOT-FILL"),
        [
            fill("var t", "rand(0, 3)", "proc rand"),
            fill("record R", "i", "its name i"),
            fill("actor A, handler every frame", "hp", "field hp"),
            fill("proc p", "n", "parameter n"),
            fill("proc p", "k", "local k"),
            fill("proc p", "q()", "proc q"),
            fill("proc p", "j", "its name j"),
            fill("test T", "g", "var g"),
        ]
    );
}

/// A top-level `let`'s rules run at compile time and may read their names.
#[test]
fn a_top_level_lets_rule_is_no_fill() {
    let src = "let T: u8[2][2] = [for i in 0..2: [for j in 0..2: i + j]]\n";
    assert_eq!(reports(src, "D-ARRAY-RULE-NOT-FILL"), Vec::<String>::new());
}

#[test]
fn a_fill_is_reported_once_beside_another_error() {
    let src = format!("{OTHER}proc p(n: u8) {{\n  let a: u8[2] = [for i in 0..2: n]\n}}\n");
    assert_eq!(
        reports(&src, "D-ARRAY-RULE-NOT-FILL"),
        [fill("proc p", "n", "parameter n")]
    );
}

// ---- D-NO-RESULT ----------------------------------------------------------

const NOTHING: &str =
    "proc p() {\n}\nfn f(a: u8) -> u8 {\n  return a\n}\ntask t() {\n  wait 1\n}\n";

/// A call or an `await` of no result where a value stands: an
/// unannotated `let`, an annotated one, an argument, a condition, an
/// operand, a hole, a parenthesized call and an `if`'s arms, each once at
/// the call.
#[test]
fn a_value_with_no_result_is_not_the_walks() {
    let src = format!(
        "{NOTHING}task q() {{\n  let x = p()\n  let y: u8 = p()\n  let z = f(p())\n  if p() {{\n  }}\n  let w = p() + 1\n  let s = \"{{p()}}\"\n  let v = (p())\n  let a = await t()\n  let b: u8 = if true {{ p() }} else {{ 1 }}\n}}\n"
    );
    let one = |call: &str| format!("task q: [{call}] {call} has no result, so it is no value");
    assert_eq!(
        reports(&src, "D-NO-RESULT"),
        [
            one("p()"),
            one("p()"),
            one("p()"),
            one("p()"),
            one("p()"),
            one("p()"),
            one("p()"),
            one("await t()"),
            one("p()"),
        ]
    );
}

/// A call statement, a match arm's call, an `await` statement and a
/// spawn stand as statements: no value is asked of them.
#[test]
fn a_call_standing_as_a_statement_is_no_value() {
    let src = format!(
        "{NOTHING}enum E {{ a, b }}\ntask q(k: E) {{\n  p()\n  match k {{\n    .a => p()\n    .b => {{ await t() }}\n  }}\n  await t()\n}}\n"
    );
    assert_eq!(reports(&src, "D-NO-RESULT"), Vec::<String>::new());
}

#[test]
fn a_value_with_no_result_is_reported_once_beside_another_error() {
    let src = format!("{OTHER}{NOTHING}proc q() {{\n  let y: u8 = p()\n}}\n");
    assert_eq!(
        reports(&src, "D-NO-RESULT"),
        ["proc q: [p()] p() has no result, so it is no value"]
    );
}
