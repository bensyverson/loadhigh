//! Review rv137's probes of commit 402d263b (question 710 (a), stored
//! references keep their slot's generation; patterns.md Errata 61): small
//! programs built through gbcli and compared with the interpreter tick by
//! tick. Each asserts agreement, so a red probe is a finding.

use crate::rv114_probes::{must_agree, ticks};

/// The `Shot` kind most probes use: killed at its third tick, in a pool
/// of two, and `first_shot`.
const SHOTS: &str = r#"actor Shot 8x8 {
  life: u8 = 0
  every frame {
    life += 1
    if life == 3 { kill }
  }
}
pool shots: Shot[2]
fn first_shot() -> Shot? {
  for s in shots { return s }
  return none
}
"#;

fn program(head: &str, body: &str) -> String {
    format!("game P {{ target: dmg, edition: 1 }}\n{head}{SHOTS}{body}start S\n")
}

/// `pick(1)` is the live shot, `pick(0)` none: two calls of one `fn` whose
/// values are both kept before either is stored.
const PICK: &str =
    "fn pick(i: u8) -> Shot? {\n  if i == 0 { return none }\n  return first_shot()\n}\n";

/// A record built from two calls of the same `fn` returning references.
fn record_of_two_calls() -> String {
    program(
        &format!(
            "record Two {{ a: Shot?, b: Shot? }}\nvar t: Two = Two(a: none, b: none)\nvar as_: u8 = 0\nvar bs: u8 = 0\n{PICK}"
        ),
        r#"scene S {
  n: u8 = 0
  loop {
    n += 1
    if n == 1 { spawn Shot() in shots }
    if n == 2 { t = Two(a: pick(1), b: pick(0)) }
    if t.a != none { as_ += 1 }
    if t.b != none { bs += 1 }
    yield
  }
}
"#,
    )
}

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv137_f1_a_record_of_two_reference_calls_keeps_both() {
    must_agree("rv137-rec2", &record_of_two_calls(), &ticks(5));
}

/// A `proc` passed two calls of the same `fn` returning references.
fn proc_of_two_calls() -> String {
    program(
        &format!(
            "var as_: u8 = 0\nvar bs: u8 = 0\nvar keep: Shot? = none\n{PICK}proc look(a: Shot?, b: Shot?) {{\n  if a != none {{ as_ += 1 }}\n  if b != none {{ bs += 1 }}\n}}\n"
        ),
        r#"scene S {
  n: u8 = 0
  loop {
    n += 1
    if n == 1 { spawn Shot() in shots }
    if n >= 2 { look(pick(1), pick(0)) }
    yield
  }
}
"#,
    )
}

#[test]
fn rv137_f1_a_proc_passed_two_reference_calls_keeps_both() {
    must_agree("rv137-proc2", &proc_of_two_calls(), &ticks(5));
}

/// A spawn passed two calls of the same `fn` returning references.
fn spawn_of_two_calls() -> String {
    program(
        &format!("var as_: u8 = 0\nvar bs: u8 = 0\n{PICK}"),
        r#"actor Eye 8x8 {
  a: Shot? = none
  b: Shot? = none
  every frame {
    if a != none { as_ += 1 }
    if b != none { bs += 1 }
  }
}
scene S {
  spawn Shot() in shots
  yield
  spawn Eye(a: pick(1), b: pick(0))
  loop { yield }
}
"#,
    )
}

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv137_f1_a_spawn_passed_two_reference_calls_keeps_both() {
    must_agree("rv137-spawn2", &spawn_of_two_calls(), &ticks(5));
}

/// F1's other consumers of a call's reference (fix137): a record of two
/// calls passed by pointer to a `proc`, kept in a routine's `let`, and
/// returned from a `fn`; and two calls compared with each other.
fn other_consumers_of_two_calls() -> String {
    program(
        &format!(
            "record Two {{ a: Shot?, b: Shot? }}\nvar t: Two = Two(a: none, b: none)\nvar as_: u8 = 0\nvar bs: u8 = 0\nvar ls: u8 = 0\nvar rs: u8 = 0\nvar ds: u8 = 0\n{PICK}proc see(x: Two) {{\n  if x.a != none {{ as_ += 1 }}\n  if x.b != none {{ bs += 1 }}\n}}\nproc keep() {{\n  let y = Two(a: pick(1), b: pick(0))\n  if y.a != none {{ ls += 1 }}\n}}\nfn two() -> Two {{\n  return Two(a: pick(1), b: pick(0))\n}}\n"
        ),
        r#"scene S {
  n: u8 = 0
  loop {
    n += 1
    if n == 1 { spawn Shot() in shots }
    if n >= 2 {
      see(Two(a: pick(1), b: pick(0)))
      keep()
      t = two()
      if t.a != none { rs += 1 }
      if pick(1) != pick(0) { ds += 1 }
    }
    yield
  }
}
"#,
    )
}

#[test]
#[ignore = "pre-release: built ROM"]
fn prerelease_rv137_f1_other_consumers_of_two_reference_calls() {
    must_agree("rv137-others", &other_consumers_of_two_calls(), &ticks(5));
}

/// The record of two calls where no actor can end (the two-byte form):
/// agrees, so F1 is the checked form's.
#[test]
#[ignore = "pre-release: built ROM"]
fn prerelease_rv137_a_record_of_two_reference_calls_in_the_two_byte_form() {
    let text = record_of_two_calls().replace("if life == 3 { kill }", "");
    must_agree("rv137-rec2addr", &text, &ticks(5));
}

/// A `fn` returning a stored reference, stored after its actor ended.
fn fn_returns_stored() -> String {
    program(
        "var a: Shot? = none\nvar b: Shot? = none\nvar bs: u8 = 0\nfn get() -> Shot? { return a }\n",
        r#"scene S {
  n: u8 = 0
  loop {
    n += 1
    if n == 1 { spawn Shot() in shots }
    if n == 2 { a = first_shot() }
    if n == 6 { b = get() }
    if b != none { bs += 1 }
    yield
  }
}
"#,
    )
}

#[test]
#[ignore = "pre-release: built ROM"]
fn prerelease_rv137_a_fn_returning_a_stale_stored_reference() {
    must_agree("rv137-fnret", &fn_returns_stored(), &ticks(9));
}

/// A `proc` taking an optional reference, passed a stored one after its
/// actor ended, and storing it.
fn proc_param() -> String {
    program(
        "var a: Shot? = none\nvar b: Shot? = none\nvar ps: u8 = 0\nvar bs: u8 = 0\nproc look(s: Shot?) {\n  if s != none { ps += 1 }\n  b = s\n}\n",
        r#"scene S {
  n: u8 = 0
  loop {
    n += 1
    if n == 1 { spawn Shot() in shots }
    if n == 2 { a = first_shot() }
    look(a)
    if b != none { bs += 1 }
    yield
  }
}
"#,
    )
}

#[test]
#[ignore = "pre-release: built ROM"]
fn prerelease_rv137_a_proc_parameter_passed_a_stored_reference() {
    must_agree("rv137-param", &proc_param(), &ticks(9));
}

/// An `inout` optional reference: a `var` and an actor's field passed by
/// place, tested and rewritten through the pointer, after the `kill`.
fn inout_ref() -> String {
    program(
        "var a: Shot? = none\nvar seen: u8 = 0\nvar es: u8 = 0\nproc look(inout r: Shot?, fresh: bool) {\n  if r != none { seen += 1 }\n  if fresh { r = first_shot() }\n}\n",
        r#"actor Eye 8x8 {
  w: Shot? = none
  every frame {
    look(&w, S.n == 2)
    if w != none { es += 1 }
  }
}
scene S {
  n: u8 = 0
  spawn Eye()
  loop {
    n += 1
    if n == 1 { spawn Shot() in shots }
    look(&a, n == 2)
    yield
  }
}
"#,
    )
}

#[test]
#[ignore = "pre-release: built ROM"]
fn prerelease_rv137_an_inout_reference_reads_none_after_a_kill() {
    must_agree("rv137-inout", &inout_ref(), &ticks(9));
}

/// A protocol reference to a single kind's actor and to a pooled one, kept
/// in `var`s; both killed, the single spawned again.
const PROTOCOL_REF: &str = r#"game ProtoRef { target: dmg, edition: 1 }
protocol Tag { t: u8 }
var b: Tag? = none
var a: Tag? = none
var bs: u8 = 0
var as_: u8 = 0
var bt: u8 = 0
actor A: Tag 8x8 {
  t: u8 = 1
  life: u8 = 0
  every frame {
    life += 1
    if life == 3 { kill }
  }
}
actor B: Tag 8x8 {
  t: u8 = 2
  life: u8 = 0
  every frame {
    life += 1
    if life == 3 { kill }
  }
}
pool aps: A[2]
proc peek() {
  if let x = b { bt = x.t }
}
fn find(v: u8) -> Tag? {
  for x in Tag {
    if x.t == v { return x }
  }
  return none
}
scene S {
  n: u8 = 0
  loop {
    n += 1
    if n == 1 {
      spawn A(t: 10) in aps
      spawn B(t: 20)
    }
    if n == 2 {
      a = find(10)
      b = find(20)
    }
    if n == 6 { spawn B(t: 20) }
    if a != none { as_ += 1 }
    if b != none { bs += 1 }
    peek()
    yield
  }
}
start S
"#;

#[test]
#[ignore = "pre-release: built ROM"]
fn prerelease_rv137_protocol_references_to_single_and_pooled_actors() {
    must_agree("rv137-proto", PROTOCOL_REF, &ticks(10));
}

/// A `for` item stored into a record whose next field is a call that walks
/// the same pool: the item's generation is read at the base after that
/// call. Slot 0 holds generation 1 (its first actor freed), slot 1
/// generation 0; the item is slot 0's.
const ITEM_THEN_CALL: &str = r#"game ItemCall { target: dmg, edition: 1 }
record Hold { who: Shot?, n: u8 }
var h: Hold = Hold(who: none, n: 0)
var hs: u8 = 0
var hn: u8 = 0
actor Shot 8x8 {
  tag: u8 = 0
  life: u8 = 0
  every frame {
    life += 1
    if life == 3 { kill }
  }
}
pool shots: Shot[2]
fn count() -> u8 {
  var k: u8 = 0
  for x in shots { k += 1 }
  return k
}
scene S {
  n: u8 = 0
  loop {
    n += 1
    if n == 1 { spawn Shot(tag: 9) in shots }
    if n == 5 {
      spawn Shot(tag: 1) in shots
      spawn Shot(tag: 2) in shots
    }
    if n == 6 {
      for s in shots {
        if s.tag == 1 { h = Hold(who: s, n: count()) }
      }
    }
    if h.who != none { hs += 1 }
    hn = h.n
    yield
  }
}
start S
"#;

#[test]
#[ignore = "pre-release: built ROM"]
fn prerelease_rv137_a_for_item_stored_beside_a_walking_call() {
    must_agree("rv137-itemcall", ITEM_THEN_CALL, &ticks(9));
}

/// A reference kept while its slot is freed 256 times, tested while the
/// slot is free: the ROM's generation byte has come round to the one the
/// reference saw, so the ROM reads it live, where the interpreter (whose
/// generation counts past 255) reads none with no debug check (ldh-interp
/// memory.rs ▸ resolve raises `WrappedGeneration` only when the slot holds
/// an actor). The shot lives two ticks; the slot is free at the start of
/// every third tick.
const WRAP: &str = r#"game Wrap { target: dmg, edition: 1 }
var last: Shot? = none
var live: u16 = 0
var full: u16 = 0
actor Shot 8x8 {
  life: u8 = 0
  every frame {
    life += 1
    if life == 2 { kill }
  }
}
pool shots: Shot[1]
fn first_shot() -> Shot? {
  for s in shots { return s }
  return none
}
scene S {
  n: u16 = 0
  loop {
    n += 1
    if n == 2 { last = first_shot() }
    if last != none { live += 1 }
    spawn Shot() in shots else { full += 1 }
    yield
  }
}
start S
"#;

#[test]
#[ignore = "pre-release: about 1.6 s alone, running ticks until a generation wraps; rv137's other probes stay warm"]
fn prerelease_rv137_f2_a_reference_whose_slot_generation_wrapped_reads_none_while_free() {
    must_agree("rv137-wrap", WRAP, &ticks(769));
}

/// A top-level `let` of a record holding a `none` reference, copied into a
/// `var` and passed to a `proc`: its folded leaves must be the checked
/// form's (address, generation, then `n`).
fn let_record() -> String {
    program(
        "record Hold { who: Shot?, n: u8 }\nlet EMPTY: Hold = Hold(who: none, n: 7)\nvar h: Hold = Hold(who: none, n: 0)\nvar hn: u8 = 0\nvar pn: u8 = 0\nvar hs: u8 = 0\nproc look(x: Hold) {\n  pn = x.n\n}\n",
        r#"scene S {
  n: u8 = 0
  loop {
    n += 1
    if n == 1 { spawn Shot() in shots }
    if n == 2 { h = Hold(who: first_shot(), n: 1) }
    if n == 3 {
      h = EMPTY
      look(EMPTY)
    }
    hn = h.n
    if h.who != none { hs += 1 }
    yield
  }
}
"#,
    )
}

/// Today: "internal lowering error: a copy of 2 leaves into 3" (parts.rs
/// folds the `let` in the two-byte form).
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv137_f3_a_let_record_holding_a_reference_copies_in_the_checked_form() {
    must_agree("rv137-letrec", &let_record(), &ticks(6));
}

/// The `let` record passed to a `proc` alone (no assignment, whose copy
/// refuses with an internal error).
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv137_f3_a_let_record_holding_a_reference_passed_to_a_proc() {
    let text = let_record().replace("      h = EMPTY\n", "");
    must_agree("rv137-letarg", &text, &ticks(6));
}

/// F3's other consumers of a `let` record holding a reference (fix137): a
/// routine's `let` of it, a spawn argument, and its field read.
fn let_record_elsewhere() -> String {
    program(
        "record Hold { who: Shot?, n: u8 }\nlet EMPTY: Hold = Hold(who: none, n: 7)\nvar ln: u8 = 0\nvar ls: u8 = 0\nvar kn: u8 = 0\nvar fn_: u8 = 0\nproc keep() {\n  let z = EMPTY\n  ln = z.n\n  if z.who != none { ls += 1 }\n}\n",
        r#"actor Keeper 8x8 {
  h: Hold = Hold(who: none, n: 0)
  every frame { kn = h.n }
}
scene S {
  n: u8 = 0
  spawn Shot() in shots
  spawn Keeper(h: EMPTY)
  loop {
    n += 1
    keep()
    fn_ = EMPTY.n
    yield
  }
}
"#,
    )
}

#[test]
#[ignore = "pre-release: built ROM"]
fn prerelease_rv137_f3_a_let_record_holding_a_reference_elsewhere() {
    must_agree("rv137-letelse", &let_record_elsewhere(), &ticks(6));
}

/// References through references and from base-relative code: an `Eye`
/// stores a `for` item into its own field (Saved-relative in the walk); a
/// `proc` reads the eye's field through a stored reference to the eye and
/// copies it to a `var`. (`S.eye = self` from the kind's code is refused,
/// "this name of a record or vector".) The shots and the
/// eye end at different ticks.
fn nested_refs() -> String {
    program(
        "var other: Shot? = none\nvar es: u8 = 0\nvar ss: u8 = 0\nvar os: u8 = 0\nvar ws: u8 = 0\nproc look() {\n  if let e = S.eye {\n    es += 1\n    if e.seen != none { ss += 1 }\n    other = e.seen\n  }\n  if other != none { os += 1 }\n}\n",
        r#"actor Eye 8x8 {
  seen: Shot?
  t: u8 = 0
  every frame {
    t += 1
    if t == 2 {
      for s in shots { seen = s }
    }
    if seen != none { ws += 1 }
    if t == 6 { kill }
  }
}
pool eyes: Eye[2]
fn find_eye() -> Eye? {
  for e in eyes { return e }
  return none
}
scene S {
  eye: Eye?
  n: u8 = 0
  spawn Shot() in shots
  spawn Eye() in eyes
  loop {
    n += 1
    if n == 2 { eye = find_eye() }
    look()
    yield
  }
}
"#,
    )
}

#[test]
#[ignore = "pre-release: built ROM"]
fn prerelease_rv137_references_through_references() {
    must_agree("rv137-nested", &nested_refs(), &ticks(10));
}
