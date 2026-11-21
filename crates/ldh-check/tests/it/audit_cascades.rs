//! The diagnostics audit's two cascades (project/2026-11-20-diagnostics-audit.md
//! ▸ Found on the way; 08 ▸ Style guide 3, one diagnostic per cause; leaf
//! `QQybPJ`): D-SINGLE-KIND-UNGUARDED judged a use the elaborator already
//! refuses, a single kind's name as a `for`'s source and a member the kind
//! does not have, so each mistake reported twice.

use ldh_diag::Diagnostic;

fn reported(src: &str) -> Vec<Diagnostic> {
    let parse = ldh_syntax::check("t.ldh", src);
    assert!(parse.errors().is_empty(), "{:#?}\n{src}", parse.errors());
    ldh_check::check(&[parse]).diagnostics
}

fn codes(src: &str) -> Vec<String> {
    reported(src)
        .iter()
        .map(|d| format!("{} {}", d.code.name(), d.message))
        .collect()
}

/// A single kind that scene B neither spawns nor tests, so a use of it
/// there that the elaborator accepts is D-SINGLE-KIND-UNGUARDED.
fn in_scene_b(body: &str) -> String {
    format!(
        "sprite s 8x8 (a, b)\nactor Walker 8x8 sprite s {{\n  hp: u8 = 1\n}}\nscene A1 {{\n  spawn Walker(pos: (8, 8))\n  goto B\n}}\nscene B {{\n{body}\n  loop {{ yield }}\n}}\nstart A1\n"
    )
}

#[test]
fn a_single_kind_as_a_for_source_is_only_a_type_mismatch() {
    let src = in_scene_b("  for w in Walker { kill w }");
    assert_eq!(
        codes(&src),
        ["D-TYPE-MISMATCH expected an array, a pool or a range in for, found Walker (Walker)"]
    );
}

#[test]
fn a_member_a_single_kind_lacks_is_only_unknown() {
    let src = "actor Ball 8x8 {\n  hp: u8 = 1\n}\nproc f() {\n  guard let b = Ball.first else { return }\n  b.hp = 2\n}\nscene B {\n  spawn Ball(pos: (8, 8))\n  f()\n}\nstart B\n";
    assert_eq!(codes(src), ["D-UNKNOWN-NAME Ball.first is not declared"]);
}

#[test]
fn an_unknown_member_read_or_written_is_only_unknown() {
    let src = in_scene_b("  let m = Walker.nope\n  Walker.nope2 = 3");
    assert_eq!(
        codes(&src),
        [
            "D-UNKNOWN-NAME Walker.nope is not declared",
            "D-UNKNOWN-NAME Walker.nope2 is not declared"
        ]
    );
}

/// What must still be refused: a real member, a built-in field and the
/// kind itself, read or written unguarded, each once.
#[test]
fn a_declared_member_or_the_kind_itself_is_still_unguarded() {
    let src = in_scene_b(
        "  let h = Walker.hp\n  let p = Walker.pos.x\n  let n = Walker.frame\n  Walker.hp = 3\n  Walker.pos.x = 3\n  let w = Walker\n  for x in [Walker] { kill x }",
    );
    let got: Vec<String> = codes(&src);
    let want = [
        "Walker.hp read",
        "Walker.pos.x read",
        "Walker.frame read",
        "Walker.hp written",
        "Walker.pos.x written",
        "Walker used",
        "Walker used",
    ];
    assert_eq!(got.len(), want.len(), "{got:#?}");
    for (g, w) in got.iter().zip(want) {
        assert!(
            g.starts_with("D-SINGLE-KIND-UNGUARDED ") && g.contains(w),
            "{g} is not {w}:\n{got:#?}"
        );
    }
}

/// L-INEXACT-DEFAULT-FIELD is retired (rulings ▸ Hundred-twenty-first
/// round 7) because this already covers it: W-INEXACT-LITERAL at a
/// field's default, with the fix that writes the stored value.
#[test]
fn an_inexact_field_default_is_w_inexact_literal_with_its_fix() {
    let src = "actor Hero 8x8 {\n  gravity: fx = 0.3\n}\nscene Main {\n  spawn Hero(pos: (8, 8))\n  loop { yield }\n}\nstart Main\n";
    let ds: Vec<Diagnostic> = reported(src)
        .into_iter()
        .filter(|d| d.code.name() == "W-INEXACT-LITERAL")
        .collect();
    assert_eq!(ds.len(), 1, "{ds:#?}");
    let fix: Vec<&str> = ds[0].fixes.iter().map(|e| e.replacement.as_str()).collect();
    assert_eq!(fix, ["0.30078125"]);
}
