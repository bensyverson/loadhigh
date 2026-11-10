//! Probes of the review of 638f08a (rv8). Each is red until its finding is
//! fixed; the ignore names the finding.

fn parse_ok(src: &str) -> ldh_syntax::Parse {
    let parse = ldh_syntax::check("t.ldh", src);
    assert!(parse.errors().is_empty(), "{:?}\n{src}", parse.errors());
    parse
}

fn names(src: &str) -> Vec<String> {
    ldh_check::check(&[parse_ok(src)])
        .diagnostics
        .iter()
        .map(|d| format!("{} {}", d.code.name(), d.message))
        .collect()
}

#[track_caller]
fn has(src: &str, want: &str) {
    let got = names(src);
    assert!(
        got.iter().any(|d| d.starts_with(want)),
        "want {want}, got {got:#?}\n{src}"
    );
}

// ---- Findings: each probe is red until fixed ------------------------------

/// A payload variant written without its payload, `.Move` or `Act.Move`
/// where `Move(by: i8)` has no default, builds an `Act` whose `by` was
/// never given, and checks clean, though `.Move()` is D-ARG-COUNT since
/// 638f08a (08 ▸ D-ARG-COUNT, Revision 31). The expected code is a design
/// choice; D-ARG-COUNT's second wording is the nearest, as here.
/// Cause: implicit.rs `implicit_member` and the qualified member path type
/// a variant that is not called without looking at its fields; only a
/// call reaches variant_args.rs.
#[test]
#[ignore = "rv8 finding M1: a payload variant written without its payload is accepted"]
fn a_payload_variant_written_without_its_payload_is_refused() {
    for init in [".Move", "Act.Move"] {
        has(
            &format!(
                "union Act {{ Idle, Move(by: i8) }}\nscene Main {{\n  var a: Act = {init}\n  wait 1\n}}\n"
            ),
            "D-ARG-COUNT Act.Move: nothing is passed for by: i8",
        );
    }
}

/// A variant's payload naming one field twice, `C(n: u8, n: u8)`, is
/// accepted, though 638f08a refuses a record's field and a union's variant
/// named twice (D-MEMBER-TWICE); the second `n` can never be bound by its
/// label. Cause: items.rs runs `names_twice` over the variants' names
/// only, never over each variant's fields.
#[test]
#[ignore = "rv8 finding L1: a payload field named twice is accepted"]
fn a_payload_field_named_twice_is_refused() {
    has(
        "union V { C(n: u8, n: u8), D }\nscene Main {\n  var v: V = .D\n  wait 1\n}\n",
        "D-MEMBER-TWICE n is named twice",
    );
}

/// On a parted sprite with a frame named `pending`, `lead.pending` is now
/// the frame (04 Revision 29), so writing it is accepted: before 638f08a
/// it was D-BUILTIN-READONLY, and a write to a frame is refused by nothing
/// (a sprite's frame is untyped as a place). The checker should refuse
/// something here: the write, or the frame's name, which hides the
/// built-in a parted sprite's program waits on.
/// Cause: parts.rs `sprite_member` returns None for a frame before the
/// `pending` rule, and write.rs gives an untyped sprite member no check.
#[test]
#[ignore = "rv8 finding L2: a frame named pending on a parted sprite hides the built-in silently"]
fn writing_a_parted_sprites_frame_named_pending_is_refused() {
    let got = names(
        "sprite lead 16x16 (rest, pending) part hat (bare, wide)\nscene Main {\n  lead.hat = .wide\n  lead.pending = true\n  wait 1\n}\n",
    );
    assert!(!got.is_empty(), "want a diagnostic, got none");
}
