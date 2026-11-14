//! Review rv80 of `97553727` (rulings ▸ Eighty-first round 1 and 4,
//! declared event payloads) and `1fffd496` (one literal-local fix per
//! declaration). Each probe is red when run with `--ignored`.

const HEAD: &str =
    "game G { target: dmg, edition: 1 }\nsprite dot 8x8 (d)\nvar w: u8 = 0\nvar hw: u16 = 0\n";

fn parse_ok(src: &str) -> ldh_syntax::Parse {
    let parse = ldh_syntax::check("t.ldh", src);
    assert!(parse.errors().is_empty(), "{src}\n{:?}", parse.errors());
    parse
}

/// Each diagnostic as `CODE :line:col message | remedy`.
fn report(src: &str) -> Vec<String> {
    ldh_check::check(&[parse_ok(src)])
        .diagnostics
        .iter()
        .map(|d| {
            format!(
                "{} :{}:{} {} | {}",
                d.code.name(),
                d.primary.line,
                d.primary.col,
                d.message,
                d.remedy.as_deref().unwrap_or("")
            )
        })
        .collect()
}

/// Every fix's edits, as `line:col -> "new"`.
fn fixes(src: &str) -> Vec<String> {
    ldh_check::check(&[parse_ok(src)])
        .diagnostics
        .iter()
        .flat_map(|d| d.fixes.iter())
        .map(|e| format!("{}:{} -> {:?}", e.span.line, e.span.col, e.replacement))
        .collect()
}

fn game(body: &str) -> String {
    format!("{HEAD}{body}\n")
}

// ---- F1: the literal-local fix widens through a shift or a complement ----

/// `k << 1` drops bits in a `u8` (04 ▸ Shifts are strict) but not in a
/// `u16`, so widening `k` changes what `k == 0` sees: with `k: u8` this
/// sets w to 1, with the fix's `u16` it does not. 08 rule 5: no fix that
/// changes meaning. infer_locals.rs ▸ step_of takes any operator.
#[test]
#[ignore = "rv80 F1: the literal-local fix is offered through k << 1, which widening changes"]
fn rv80_f1_a_shift_step_withholds_the_fix() {
    let src = game(
        "scene S {\n  var k = 128\n  k = k << 1\n  if k == 0 { w = 1 }\n  if w == 7 { k = 300 }\n  loop { yield }\n}\nstart S",
    );
    assert!(!report(&src).is_empty(), "{src}");
    assert_eq!(fixes(&src), Vec::<String>::new(), "{:#?}", report(&src));
}

/// `~k` flips within the local's type: 255 in a `u8`, 65,535 in a `u16`.
#[test]
#[ignore = "rv80 F1: the literal-local fix is offered through ~k, which widening changes"]
fn rv80_f1_a_complement_step_withholds_the_fix() {
    let src = game(
        "scene S {\n  var k = 0\n  k = ~k\n  if k == 255 { w = 1 }\n  if w == 7 { k = 300 }\n  loop { yield }\n}\nstart S",
    );
    assert!(!report(&src).is_empty(), "{src}");
    assert_eq!(fixes(&src), Vec::<String>::new(), "{:#?}", report(&src));
}

// ---- F2: a payload type naming no type is accepted -----------------------

/// `event E(p: cs)` names a pool, not a type. A record field or a global
/// so written is at least a located D-CHECKER-GAP; the event is clean.
#[test]
#[ignore = "rv80 F2: an event value typed by a pool's name checks clean"]
fn rv80_f2_a_payload_typed_by_a_pool_name_is_refused() {
    let src = game(
        "actor C 8x8 sprite dot {}\npool cs: C[4]\nevent E(p: cs)\nscene S {\n  loop { yield }\n}\nstart S",
    );
    assert!(!report(&src).is_empty(), "accepted:\n{src}");
}

/// The same payload bound by a handler is refused only by an unlocated
/// D-CHECKER-GAP ("a part dropped with no diagnostic", at 1:1).
#[test]
#[ignore = "rv80 F2: a handler of such an event gives an unlocated part-dropped gap"]
fn rv80_f2_a_bound_payload_typed_by_a_fn_name_is_refused_at_the_declaration() {
    let src = game(
        "fn f() -> u8 { return 1 }\nevent E(p: f)\nscene S {\n  on E(p) { }\n  loop { yield }\n}\nstart S",
    );
    let r = report(&src);
    assert!(!r.is_empty(), "accepted:\n{src}");
    assert!(r.iter().all(|d| !d.contains("a part dropped")), "{r:#?}");
}

// ---- F3: an event named like another item is "not declared" --------------

/// `w` is a declared `var`; the message says it is not declared and the
/// remedy, declaring `event w(…)`, would be D-MEMBER-TWICE.
#[test]
#[ignore = "rv80 F3: emit of a var's name says the var is not declared"]
fn rv80_f3_an_emit_naming_a_var_does_not_say_it_is_undeclared() {
    let src = game("scene S {\n  emit w(3)\n  loop { yield }\n}\nstart S");
    let r = report(&src);
    assert!(!r.is_empty(), "accepted:\n{src}");
    assert!(r.iter().all(|d| !d.contains("w is not declared")), "{r:#?}");
}

// ---- F5: a handler's same-named local in the script's slot ---------------

/// The script's `k` is used nowhere a `u16` would break, but a handler
/// after it declares its own `k` in the same slot number inside the
/// script's span, whose `let m: u8 = k` withholds the script's fix
/// (literal_fix.rs ▸ uses_take reads by slot, span and spelling).
#[test]
#[ignore = "rv80 F5: a later handler's local of the same name and slot withholds the script's fix"]
fn rv80_f5_a_handlers_local_does_not_tie_the_scripts() {
    let src = game(
        "actor A 8x8 sprite dot {\n  var k = 0\n  k = 300\n  on Hit {\n    var k = 0\n    let m: u8 = k\n  }\n  loop { yield }\n}\nscene S {\n  loop { yield }\n}\nstart S",
    );
    assert_eq!(fixes(&src), ["6:8 -> \": u16\""], "{:#?}", report(&src));
}

// ---- F6: `inout` in an event's payload is two diagnostics -----------------

/// 02 Revision 42: `inout` in a payload "is D-SYNTAX"; it is D-RESERVED-NAME
/// at `inout` and D-SYNTAX at the name after, two for one fault.
#[test]
#[ignore = "rv80 F6: inout in an event payload gives D-RESERVED-NAME and D-SYNTAX"]
fn rv80_f6_inout_in_a_payload_is_one_d_syntax() {
    let src = game("event E(inout a: u8)\nscene S {\n  loop { yield }\n}\nstart S");
    let parse = ldh_syntax::check("t.ldh", &src);
    let codes: Vec<&str> = parse.errors().iter().map(|d| d.code.name()).collect();
    assert_eq!(codes, ["D-SYNTAX"], "{src}");
}
