//! Review rv230's probes of commit fae4b4a1: a value whose leaves hold a
//! wide `saved` text's run copied into a place laid out narrow (F1), and
//! the glyph-code refusal where no save code builds the table it protects
//! (F2). Each asserts what the language requires, so a red probe is a
//! finding.

use ldh_lower::LowerError;

use crate::support::lower_text;

/// The refusal a narrow destination gives, word for word: the one a record
/// field's store has always given (`n.name = saved_name`).
const NARROW: &str = "a saved text's glyphs into a narrower text place (05 ▸ Save/SRAM)";

/// The program is refused by name at `line`, with the narrow-destination
/// wording; a lowering defect is not a legal program's outcome.
fn refused(name: &str, text: &str, line: u32) {
    match lower_text(name, text) {
        Err(LowerError::Unsupported { what, at }) => {
            assert_eq!(
                what, NARROW,
                "{name} is refused for another cause: {what} at {at}"
            );
            assert_eq!(at, format!("{name}.ldh:{line}"), "named at the copy's site");
        }
        Err(LowerError::Internal(why)) => {
            panic!("{name}: a compiler defect, not a refusal: {why}")
        }
        Err(e) => panic!("{name}: refused for another cause: {e}"),
        Ok(_) => panic!("{name}: a value holding a wide text is cut to its head"),
    }
}

/// F2: the glyph-code refusal protects the glyph table, and the table is
/// emitted only when the program's *code* saves (`ldh-gb saves.rs` returns
/// early without a `save`, `restore` or `has_save` op). A saved set that
/// holds text but is never saved builds no table, so two colliding glyph
/// codes promise nothing there and must not refuse the program.
#[test]
fn a_saved_text_that_never_saves_lowers() {
    const NEVER: &str = "game P { target: dmg, edition: 1, sram: 8192 }
var name: text = \"\\u{10000}\\u{11900}\" saved
scene S {
  text name at (0, 0)
  wait 1
  loop { yield }
}
start S
";
    // The control: the same program without `saved`.
    const PLAIN: &str = "game P { target: dmg, edition: 1 }
var name: text = \"\\u{10000}\\u{11900}\"
scene S {
  text name at (0, 0)
  wait 1
  loop { yield }
}
start S
";
    assert!(lower_text("never-plain", PLAIN).is_ok(), "unsaved lowers");
    if let Err(e) = lower_text("never-saved", NEVER) {
        panic!("a program that never saves is refused: {e}");
    }
}

/// F1: a record construction whose text field is a `saved` var's value is
/// 131 leaves over a type laid out as 2 — a descriptor and `hp` — so a
/// record parameter's scratch slot receives 131 leaves where it holds 2 and
/// the zip cuts the run (the ROM saved an empty `out` and `hp_out` 4, the
/// run's count, where the interpreter saved `HERO` and 1). The copy must
/// refuse the program by name at the argument.
#[test]
fn a_wide_text_inside_a_record_parameter_is_refused_by_name() {
    const PARAM: &str = "game P { target: dmg, edition: 1, sram: 8192 }
record N { name: text, hp: u8 }
var saved_name: text = \"HERO\" saved
proc take(n: N) {
  save(1)
}
scene S {
  take(N(name: saved_name, hp: 1))
  loop { yield }
}
start S
";
    refused("rv230-param", PARAM, 8);
    // The control: a narrow text in the construction fills the parameter.
    const NARROW: &str = "game P { target: dmg, edition: 1, sram: 8192 }
record N { name: text, hp: u8 }
proc take(n: N) {
  save(1)
}
scene S {
  take(N(name: \"HERO\", hp: 1))
  loop { yield }
}
start S
";
    assert!(
        lower_text("rv230-param-narrow", NARROW).is_ok(),
        "a narrow record argument still lowers"
    );
}

/// F1: the same value into a record place — `party[1] = N(name: saved_name,
/// hp: 1)` — used to end the build with `internal lowering error: a copy of
/// 131 leaves into 2`, a compiler defect named for a legal program. Both a
/// constant and a computed index refuse by name.
#[test]
fn a_wide_text_inside_a_record_place_is_refused_by_name() {
    const PLACE: &str = "game P { target: dmg, edition: 1, sram: 8192 }
record N { name: text, hp: u8 }
var saved_name: text = \"HERO\" saved
var party: N[2]
scene S {
  party[1] = N(name: saved_name, hp: 1)
  loop { yield }
}
start S
";
    refused("rv230-place", PLACE, 6);
    const COMPUTED: &str = "game P { target: dmg, edition: 1, sram: 8192 }
record N { name: text, hp: u8 }
var saved_name: text = \"HERO\" saved
var party: N[2]
var w: u8 = 1
scene S {
  party[w] = N(name: saved_name, hp: 1)
  loop { yield }
}
start S
";
    refused("rv230-computed", COMPUTED, 7);
    // The control: a narrow text into the same place lowers.
    const NARROW: &str = "game P { target: dmg, edition: 1, sram: 8192 }
record N { name: text, hp: u8 }
var party: N[2]
scene S {
  party[1] = N(name: \"HERO\", hp: 1)
  loop { yield }
}
start S
";
    assert!(
        lower_text("rv230-place-narrow", NARROW).is_ok(),
        "a narrow record store still lowers"
    );
}

/// F1: a record returned or bound by `let` cuts the same way — `copy_into`
/// (a `ret` slot) and `let_parts` (a local) zipped the value's leaves.
#[test]
fn a_wide_text_in_a_record_return_or_let_is_refused_by_name() {
    const RETURN: &str = "game P { target: dmg, edition: 1, sram: 8192 }
record N { name: text, hp: u8 }
var saved_name: text = \"HERO\" saved
var m: N
proc make() -> N {
  return N(name: saved_name, hp: 1)
}
scene S {
  m = make()
  loop { yield }
}
start S
";
    refused("rv230-return", RETURN, 6);
    const LET: &str = "game P { target: dmg, edition: 1, sram: 8192 }
record N { name: text, hp: u8 }
var saved_name: text = \"HERO\" saved
scene S {
  let m: N = N(name: saved_name, hp: 1)
  text \"\" at (0, 0)
  loop { yield }
}
start S
";
    refused("rv230-let", LET, 5);
}

/// F1: a `let` of a `saved` text into a local. The local is laid out as its
/// type — one descriptor leaf — and every later read of it is a field range
/// of that layout, so a 131-leaf local would put `hp` where the run's count
/// is. The copy refuses by name instead.
#[test]
fn a_saved_text_let_into_a_local_is_refused_by_name() {
    const LET: &str = "game P { target: dmg, edition: 1, sram: 8192 }
var saved_name: text = \"HERO\" saved
scene S {
  let alias: text = saved_name
  text alias at (0, 0)
  loop { yield }
}
start S
";
    refused("rv230-let-text", LET, 4);
    // The control: a narrow text keeps binding.
    const NARROW: &str = "game P { target: dmg, edition: 1, sram: 8192 }
scene S {
  let alias: text = \"HERO\"
  text alias at (0, 0)
  loop { yield }
}
start S
";
    assert!(
        lower_text("rv230-let-narrow", NARROW).is_ok(),
        "a narrow text local still lowers"
    );
}

/// F1: a union's payload is laid out per variant at the type's width, and a
/// variant field of `text` is one descriptor leaf; a wide text's run does
/// not fit, and the build said `internal lowering error: a payload field of
/// 1 leaves built from 131`.
#[test]
fn a_wide_text_in_a_union_variant_is_refused_by_name() {
    const VARIANT: &str = "game P { target: dmg, edition: 1, sram: 8192 }
union U { A, B(t: text) }
var saved_name: text = \"HERO\" saved
var u: U
scene S {
  u = U.B(t: saved_name)
  loop { yield }
}
start S
";
    refused("rv230-union", VARIANT, 6);
    // The control: a narrow text in the variant lowers.
    const NARROW: &str = "game P { target: dmg, edition: 1, sram: 8192 }
union U { A, B(t: text) }
var u: U
scene S {
  u = U.B(t: \"HERO\")
  loop { yield }
}
start S
";
    assert!(
        lower_text("rv230-union-narrow", NARROW).is_ok(),
        "a narrow variant payload still lowers"
    );
}

/// F1: a spawn argument into a kind's field is a copy into the new slot's
/// field leaves, laid out as the field's type; a wide text refuses by name
/// there too. (A text field's narrow slot is one leaf, so it reads as a
/// scalar; a text spawn argument of either width is refused by name today,
/// and the wide one now says why.)
#[test]
fn a_wide_text_in_a_spawn_argument_is_refused_by_name() {
    const SPAWN: &str = "game P { target: dmg, edition: 1, sram: 8192 }
var saved_name: text = \"HERO\" saved
actor P 8x8 {
  name: text = \"\"
}
scene S {
  spawn P(name: saved_name)
  loop { yield }
}
start S
";
    refused("rv230-spawn", SPAWN, 7);
    // The control: a scalar field's spawn argument lowers.
    const SCALAR: &str = "game P { target: dmg, edition: 1, sram: 8192 }
actor P 8x8 {
  hp: u8 = 0
}
scene S {
  spawn P(hp: 1)
  loop { yield }
}
start S
";
    assert!(
        lower_text("rv230-spawn-scalar", SCALAR).is_ok(),
        "a scalar spawn argument still lowers"
    );
}

/// F1: the same value into a destination that holds the wide leaves is
/// legal and copies head and run whole — a saved record array's element,
/// a saved record's text field through a computed index, and the record
/// passed on to a parameter of its own (wide) type. The refusal is a
/// width's, not a text's.
#[test]
fn a_wide_record_destination_takes_the_whole_value() {
    const WIDE: &str = "game P { target: dmg, edition: 1, sram: 8192 }
record N { name: text, hp: u8 }
var party: N[2] saved
var w: u8 = 0
proc take(n: N) {
  save(1)
}
scene S {
  party[1] = N(name: \"HERO\", hp: 1)
  party[w].name = \"HI\"
  take(party[0])
  loop { yield }
}
start S
";
    match lower_text("rv230-wide", WIDE) {
        Ok(_) => {}
        Err(e) => panic!("a wide destination is refused: {e}"),
    }
}

/// F1: an actor's text field is narrow — a field of a kind is no record a
/// saved var's type reaches. The guard's `let` binder's write is refused by
/// the place store's text branch; a reference local held across a wait has
/// its own copy (`script_refs.rs ▸ assign_through_script_ref`), which used
/// to end in `a copy of 130 leaves into 1`.
#[test]
fn a_wide_text_through_a_reference_is_refused_by_name() {
    const REF: &str = "game P { target: dmg, edition: 1, sram: 8192 }
var saved_name: text = \"HERO\" saved
actor P 8x8 {
  name: text = \"\"
}
scene S {
  guard let w = spawn P() else { goto S }
  w.name = saved_name
  loop { yield }
}
start S
";
    refused("rv230-ref", REF, 8);
    // The same write through a reference local held across a wait (the
    // checker allows it where no actor can end), which `script_refs.rs ▸
    // assign_through_script_ref` copies itself.
    const HELD: &str = "game P { target: dmg, edition: 1, sram: 8192 }
var saved_name: text = \"HERO\" saved
actor P 8x8 {
  name: text = \"\"
}
pool ps: P[1]
fn first() -> P? {
  for p in ps { return p }
  return none
}
scene S {
  spawn P() in ps
  let w = first()
  guard let w else { goto S }
  wait 1
  w.name = saved_name
  loop { yield }
}
start S
";
    refused("rv230-held", HELD, 16);
    // The control: a narrow text through the same reference lowers.
    const NARROW: &str = "game P { target: dmg, edition: 1, sram: 8192 }
actor P 8x8 {
  name: text = \"\"
}
scene S {
  guard let w = spawn P() else { goto S }
  w.name = \"HERO\"
  loop { yield }
}
start S
";
    assert!(
        lower_text("rv230-ref-narrow", NARROW).is_ok(),
        "a narrow text store through a reference still lowers"
    );
}

/// F9's own case, kept: a wide text passed to a narrow `text` parameter is
/// refused by the same wording (`copy_into`/the param's scratch), and the
/// width-based guard must not let it through.
#[test]
fn a_saved_text_passed_to_a_text_parameter_is_still_refused() {
    const PARAM: &str = "game P { target: dmg, edition: 1, sram: 8192 }
var saved_name: text = \"HERO\" saved
proc show(t: text) {
  text t at (0, 0)
}
scene S {
  show(saved_name)
  loop { yield }
}
start S
";
    refused("rv230-text-param", PARAM, 7);
}
