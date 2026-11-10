//! Probes from the independent review (rv4) of e155cfb's ldh-check
//! changes. Each test names the behavior it expects and fails on the tree
//! it was written against (main at 43e7107); they are the fixes' red tests.

fn parse_ok(src: &str) -> ldh_syntax::Parse {
    let parse = ldh_syntax::check("t.ldh", src);
    assert!(parse.errors().is_empty(), "{:?}\n{src}", parse.errors());
    parse
}

fn diags(src: &str) -> Vec<ldh_diag::Diagnostic> {
    ldh_check::check(&[parse_ok(src)]).diagnostics.clone()
}

fn names(src: &str) -> Vec<String> {
    diags(src)
        .iter()
        .map(|d| format!("{} :{} {}", d.code.name(), d.primary.line, d.message))
        .collect()
}

#[track_caller]
fn clean(src: &str) {
    let got = names(src);
    assert!(got.is_empty(), "want nothing, got {got:#?}\n{src}");
}

#[track_caller]
fn exactly(src: &str, code: &str, line: usize) {
    let got = names(src);
    let want = format!("{code} :{line} ");
    assert!(
        got.len() == 1 && got[0].starts_with(&want),
        "want exactly one {code} at :{line}, got {got:#?}\n{src}"
    );
}

// ---- implicit.rs: a variant's payload arguments by label ------------------

/// 03 ▸ Unions writes a variant `.Heal(target: t)`; implicit.rs's
/// `variant_args` pairs each argument with the field at its position, so a
/// labeled payload out of declaration order types `.up` against `speed: u8`.
#[test]
fn a_variant_payload_by_label_out_of_order_is_clean() {
    clean(
        "enum Mood { calm, mad }\nunion Act { Move(speed: u8, mood: Mood), Stay }\nfn mk() -> Act {\n  return .Move(mood: .calm, speed: 3)\n}\n",
    );
}

/// The same positional pairing gives `rand` the wrong field's type: a
/// false D-LITERAL-RANGE, and the hoist (new in e155cfb) annotates the
/// `let` with that wrong type, so the fix keeps the error and narrows the
/// value.
#[test]
fn a_rand_in_a_variant_payload_by_label_takes_its_own_fields_type() {
    let src = "union Act { Move(speed: u8, far: u16), Stay }\nvar act: Act = .Stay\nproc h() {\n  act = .Move(far: rand(0, 300), speed: 1)\n}\n";
    let ds = diags(src);
    let got = names(src);
    assert!(
        !got.iter().any(|d| d.starts_with("D-LITERAL-RANGE")),
        "want no D-LITERAL-RANGE, got {got:#?}"
    );
    let lets: Vec<&str> = ds
        .iter()
        .flat_map(|d| d.fixes.iter())
        .map(|e| e.replacement.as_str())
        .filter(|r| r.starts_with("let "))
        .collect();
    assert!(
        lets.iter().all(|l| !l.contains(": u8")),
        "the hoisted let must not be a u8, got {lets:?}"
    );
}

// ---- builtins.rs: rand against a non-integer expected type ----------------

/// `rand` types as a literal does (04 ▸ 6), and a literal stored in a
/// `bool` is D-TYPE-MISMATCH. Before e155cfb this fired (rand was `u8`);
/// builtins.rs `rand_type` now returns Unknown whenever the expected type
/// is not an integer, since implicit.rs passes only an integer one on.
#[test]
fn rand_stored_in_a_bool_is_a_type_mismatch() {
    exactly(
        "proc r() {\n  let a: bool = rand(0, 1)\n  if a {\n    return\n  }\n}\n",
        "D-TYPE-MISMATCH",
        2,
    );
}

#[test]
fn rand_stored_in_an_enum_is_a_type_mismatch() {
    exactly(
        "var d: Dir = .up\nproc r() {\n  d = rand(0, 3)\n}\n",
        "D-TYPE-MISMATCH",
        3,
    );
}

#[test]
fn rand_passed_to_a_bool_parameter_is_a_type_mismatch() {
    let got = names(
        "fn f(b: bool) -> u8 {\n  return 1\n}\nvar n: u8 = 0\nproc r() {\n  n = f(rand(0, 1))\n}\n",
    );
    assert!(
        got.iter().any(|d| d.starts_with("D-TYPE-MISMATCH :6")),
        "want D-TYPE-MISMATCH at :6, got {got:#?}"
    );
}

// ---- write.rs: a compound assignment's expected type ----------------------

/// `spot += .up` on a `v2`: before e155cfb it was D-ANNOTATION-NEEDED with
/// the fix `Dir.up`, after which the program checks clean (a `Dir` converts
/// to a unit `v2` in arithmetic, 03 ▸ Enums). Typing the value against the
/// place's `v2` now gives D-UNKNOWN-NAME `v2.up is not declared`, with
/// "declare it, or fix the spelling" and no fix.
#[test]
fn a_bare_member_added_to_a_v2_is_annotation_needed_with_its_fix() {
    let src = "actor K 8x8 {\n  spot: v2 = (0, 0)\n  on tick {\n    spot += .up\n  }\n}\n";
    exactly(src, "D-ANNOTATION-NEEDED", 4);
    let ds = diags(src);
    assert!(
        ds[0].fixes.iter().any(|e| e.replacement == "Dir"),
        "want the fix that writes Dir, got {:?}",
        ds[0].fixes
    );
}

// ---- exclusivity.rs: the second wording with a labeled argument -----------

/// 08's second wording names places (`self is written by animate, and
/// self.body is passed beside it`); exclusivity.rs trims only a leading
/// `&` from the argument's text, so a labeled argument prints its label:
/// `a: &h is written by q, and b: h is passed beside it`.
#[test]
fn the_exclusivity_message_names_places_not_labels() {
    let got = names(
        "var h: u8 = 0\nproc q(inout a: u8, b: u8) {\n  a = b\n}\nproc r() {\n  q(b: h, a: &h)\n}\n",
    );
    assert!(
        got.len() == 1
            && got[0].starts_with("D-EXCLUSIVITY :6")
            && got[0].contains(": h is written by q, and h is passed beside it"),
        "got {got:#?}"
    );
}

// ---- effects/local_methods.rs: an ambiguous base's ring write -------------

/// A fn's own local ring, named like a global `var`, pushed after its
/// declaration: the write is to the local, so the fn is pure. The branch
/// e155cfb narrowed (local_methods.rs `method_stmt`) still counts a ring
/// write on any base that is local and also a value elsewhere as an
/// unplaced write, so this is D-FN-IMPURE ("the checker cannot tell what
/// hist refers to here"). Present before e155cfb too.
#[test]
fn a_fn_pushing_its_own_local_ring_named_like_a_global_is_pure() {
    clean(
        "var hist: ring<u8, 4>\nfn f() -> u8 {\n  var hist: ring<u8, 4> = []\n  hist.push(1)\n  return 1\n}\n",
    );
}

// ---- args.rs: a repeated label --------------------------------------------

/// `p(a: 1, a: 2)` binds `a` twice and `b` has a default, so arg_count
/// finds nothing missing and nothing reports the repeated label. Not
/// introduced by e155cfb (param_for only moved), but the commit claims
/// labels bind by name everywhere.
#[test]
#[ignore = "08 names no code for a parameter bound twice: open question 82 is ruled (Thirty-fifth round 4) and not applied"]
fn a_label_passed_twice_is_reported() {
    let got = names(
        "var g: u8 = 0\nproc p(a: u8, b: u8 = 0) {\n  g = a + b\n}\nproc r() {\n  p(a: 1, a: 2)\n}\n",
    );
    assert!(
        got.iter().any(|d| d.contains(":6")),
        "want a diagnostic at :6, got {got:#?}"
    );
}
