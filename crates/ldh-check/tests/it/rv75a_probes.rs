//! Review rv75a's probes of commits 167f76e4 (every program a typed AST,
//! Error nodes, D-CHECKER-GAP) and 660e0d05 (held sounds, rechecked
//! guards, member-named binders, payload defaults, named-pool suspends).
//! Each is `#[ignore = "rv75a F<n>: ..."]` and red while its finding stands.

/// Every diagnostic of `src`, as `CODE :line message`.
fn diags(src: &str) -> Vec<String> {
    let parse = ldh_syntax::check("t.ldh", src);
    assert!(parse.errors().is_empty(), "{:?}", parse.errors());
    let files = [parse];
    ldh_check::check(&files)
        .diagnostics
        .iter()
        .map(|d| format!("{} :{} {}", d.code.name(), d.primary.line, d.message))
        .collect()
}

const KILLED_B: &str = "actor B 8x8 {
  hp: u8 = 1
  every frame {
    kill self
  }
}
var n: u8 = 0
";

/// After `guard let b` and a wait, the flow walk reads `b` as maybe none
/// (`n = b.hp` is D-OPTIONAL-UNCHECKED there), and 660e0d05 made `if let b`
/// test the binding's optional; but `b?.hp ?? 0`, the other way to read an
/// optional, is still D-NEVER-NONE ("its type is B"), the elaborator typing
/// `b` as the narrowed `B` (elab/chains.rs ▸ opt_field calls never_skips
/// before asking whether the name is narrowed). The two checkers disagree
/// on one name at one point, and a correct program is refused.
#[test]
#[ignore = "rv75a F1: ?. through a guard-narrowed name after a wait is D-NEVER-NONE"]
fn rv75a_f1_chain_through_a_guarded_name_after_a_wait_is_clean() {
    let src = format!(
        "{KILLED_B}task t(b: B?) {{\n  guard let b else {{ return }}\n  wait 1\n  n = b?.hp ?? 0\n}}\n"
    );
    assert_eq!(diags(&src), Vec::<String>::new(), "{src}");
}

/// Programs with a real user error whose only report is D-CHECKER-GAP
/// ("refused, though no judge's rule: ..."): the elaborator refuses them
/// through `elsewhere` (elab/patterns.rs:22), trusting the walk to have
/// reported, and the walk has not. The gap code is for a program with no
/// user error (08 Revision 153), and none of these forms is in question
/// 432's list of what only D-CHECKER-GAP refuses.
#[test]
#[ignore = "rv75a F2: user errors reported only as D-CHECKER-GAP"]
fn rv75a_f2_user_errors_get_a_real_code() {
    let cases = [
        // elab/flow.rs:347
        "var n: u8 = 0\nproc p(b: bool) {\n  for x in b {\n    n = 1\n  }\n}\n",
        // elab/stmts.rs:490
        "proc p() {\n  return 3\n}\n",
        // elab/patterns.rs:87
        "proc p(x: u8) {\n  match x {\n    true => {}\n    _ => {}\n  }\n}\n",
        // elab/patterns.rs:100
        "proc p(x: u8) {\n  match x {\n    \"hi\" => {}\n    _ => {}\n  }\n}\n",
        // elab/patterns.rs:140
        "enum Mood { calm, angry }\nproc p(m: Mood) {\n  match m {\n    .calm(x) => {}\n    _ => {}\n  }\n}\n",
        // elab/patterns.rs:146
        "union A { Hit(n: u8), Miss }\nproc p(a: A) {\n  match a {\n    .Hit(x, y) => {}\n    _ => {}\n  }\n}\n",
        // elab/patterns.rs:173
        "proc p(m: u8) {\n  match m {\n    (a, b) => {}\n    _ => {}\n  }\n}\n",
        // elab/let_clause.rs:59
        "actor B 8x8 {\n  hp: u8 = 1\n}\nproc p() {\n  if let B {\n  }\n}\n",
        // elab/stmt_leaves.rs:278 (660e0d05): a name nothing declares
        "scene Main {\n  suspend zork {\n    wait 1\n  }\n}\n",
        // elab/stmt_leaves.rs:278: a var
        "var q: u8 = 0\nscene Main {\n  suspend q {\n    wait 1\n  }\n}\n",
        // An imported type read as a value, "the name Env" (a local
        // record there is D-TYPE-MISMATCH, "found record (R)"); `play` of
        // one too, as 660e0d05's `played` takes Def::Imported as a value.
        "use std.sound { Env }\nproc p() {\n  let e = Env\n}\n",
        "use std.sound { Env }\nproc p() {\n  play Env\n}\n",
    ];
    let mut only_gap = Vec::new();
    for src in cases {
        let ds = diags(src);
        if ds.iter().all(|d| d.starts_with("D-CHECKER-GAP")) {
            only_gap.push(format!("{src}{ds:?}"));
        }
    }
    assert!(only_gap.is_empty(), "{}", only_gap.join("\n\n"));
}

/// A global or field whose type failed is a checker gap once at its
/// declaration, then again at every read ("no type for a", "no type for
/// the root Actor field field"), where a parameter whose type failed is
/// poison and reports once (part 12 ▸ Unknown is poison; Revision 65:
/// "treats an Error place or parameter as poison"). blocks.ldh gives 26
/// D-CHECKER-GAP for its one `field: Playfield`. The field's wording also
/// names the root Actor for Play's own field.
#[test]
#[ignore = "rv75a F3: a failed global or field type cascades one D-CHECKER-GAP per read"]
fn rv75a_f3_a_failed_global_or_field_type_reports_once() {
    let cases = [
        "var a: u8[5000000000]\nvar n: u8 = 0\nproc p() {\n  n = a[0]\n  n = a[1]\n  n = a[2]\n}\n",
        "use std.blocks { Playfield }\nvar n: u8 = 0\nvar f: Playfield\nproc p() {\n  n = f.w\n  n = f.h\n}\n",
        "use std.blocks { Playfield }\nvar n: u8 = 0\nactor Play 8x8 {\n  field: Playfield\n  every frame {\n    n = field.w\n    n = field.h\n  }\n}\n",
    ];
    for src in cases {
        let ds = diags(src);
        assert_eq!(ds.len(), 1, "{src}{ds:#?}");
    }
}
