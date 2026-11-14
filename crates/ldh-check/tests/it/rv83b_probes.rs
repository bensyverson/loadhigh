//! Review rv83b of `c3ed24a9` (review rv81's fixes: moved_forms.rs ▸
//! wait_zero_rule's constant_fold, recycling_else_rule, targets_shape;
//! the literal-local fix's step join; operands_context.rs; question 439's
//! six forms in shape_refusals.rs). A probe marked `rv83b F<n>` is red when
//! run with `--ignored`; the rest hold today and pin what was checked.

fn parse_ok(src: &str) -> ldh_syntax::Parse {
    let parse = ldh_syntax::check("t.ldh", src);
    assert!(parse.errors().is_empty(), "{src}\n{:?}", parse.errors());
    parse
}

/// Each diagnostic: its code, the text it spans and its remedy.
fn diags(src: &str) -> Vec<(&'static str, String, String)> {
    let mut out: Vec<_> = ldh_check::check(&[parse_ok(src)])
        .diagnostics
        .iter()
        .map(|d| {
            (
                d.code.name(),
                src[d.primary.start..d.primary.end].to_owned(),
                d.remedy.clone().unwrap_or_default(),
            )
        })
        .collect();
    out.sort();
    out
}

fn codes(src: &str) -> Vec<&'static str> {
    diags(src).into_iter().map(|(c, _, _)| c).collect()
}

fn wait_in_scene(head: &str, count: &str) -> String {
    format!("{head}scene Main {{\n  wait {count}\n  yield\n}}\n")
}

/// F1: constant_fold folds exactly in an i64, but the count computes in
/// its type, wrapping (04 §6: the ROM keeps the wrapped value; the walk's
/// fold, const_values.rs ▸ fold, wraps each operation in its result type
/// too). `H * 2 / 2 - 128` with `H: u8 = 128` is 0 exactly and 128 on the
/// ROM (`H * 2` wraps to 0, then `0 - 128` wraps to 128), so D-WAIT-ZERO
/// and its remedy "… is 0" are false. Before `c3ed24a9` it drew nothing.
#[test]
#[ignore = "rv83b F1: D-WAIT-ZERO on a count that folds to 0 only in exact arithmetic"]
fn a_wait_count_zero_only_without_wrapping_is_not_wait_zero() {
    let head = "let H: u8 = 128\nlet T: u8 = 255\n";
    for count in ["H * 2 / 2 - 128", "(T + 1) / 2 - 128"] {
        let src = wait_in_scene(head, count);
        assert!(
            !codes(&src).contains(&"D-WAIT-ZERO"),
            "wait {count}: {:?}",
            diags(&src)
        );
    }
}

/// F1, the other side: `T + 1` with `T: u8 = 255` wraps to 0, so the ROM
/// waits 0 ticks; the walk folded it to 0 in its type and refused it,
/// which "as the walk folded it" (wait_zero_rule's doc) restores, but the
/// exact fold gives 256.
#[test]
#[ignore = "rv83b F1: a count wrapping to 0 in its type draws no D-WAIT-ZERO"]
fn a_wait_count_that_wraps_to_zero_is_wait_zero() {
    let src = wait_in_scene("let T: u8 = 255\n", "T + 1");
    assert!(codes(&src).contains(&"D-WAIT-ZERO"), "{:?}", diags(&src));
}

/// Checked sound: a count folding to 0 through constants in range still
/// draws D-WAIT-ZERO, and a parameter or loop variable named like a
/// constant is no constant.
#[test]
fn a_wait_over_names_hiding_a_zero_constant_is_not_wait_zero() {
    let src = "let Z: u8 = 0\nlet K = 0\ntask t(Z: u8) {\n  wait Z + 0\n  wait Z\n}\ntask u() {\n  for K in 0..3 {\n    wait K + 1\n  }\n}\nscene Main {\n  await t(3)\n  await u()\n  yield\n}\nstart Main\n";
    assert_eq!(diags(src), []);
    for count in ["Z - Z", "O * 256 - 256 + Z", "O / 2", "O >> 1", "O & 2"] {
        let src = wait_in_scene("let Z: u8 = 0\nlet O: u16 = 1\n", count);
        assert!(codes(&src).contains(&"D-WAIT-ZERO"), "wait {count}");
    }
}

/// F2: question 439 (d) is for a single kind, "its one live actor"
/// (03:44). A kind with a pool has no single slot (D-NOT-SINGLE-KIND), yet
/// `if let Shot` draws D-NEVER-NONE "its type is Shot" with the remedy
/// `test Shot.alive`, which names a single kind's member Shot does not
/// have (shape_refusals.rs ▸ single_kind_value checks `Def::Kind`, not that
/// the kind has no pool).
#[test]
#[ignore = "rv83b F2: if let of a pooled kind is D-NEVER-NONE with remedy test Shot.alive"]
fn if_let_of_a_pooled_kind_is_not_a_single_kind_never_none() {
    let src = "actor Shot 8x8 {\n  hp: u8 = 1\n}\npool shots: Shot[4]\nproc p() {\n  if let Shot {\n    return\n  }\n}\n";
    let got = diags(src);
    assert!(
        !got.iter().any(|(_, _, r)| r.contains("Shot.alive")),
        "{got:#?}"
    );
    assert!(
        got.iter().any(|(c, _, _)| *c == "D-NOT-SINGLE-KIND"),
        "{got:#?}"
    );
}

/// F3: the payload-count remedy names the variant's fields as binders, so
/// a field named like a parameter or local gives a fixed program that is
/// D-SHADOWS-LOCAL (D-PATTERN-MISSING-PAYLOAD's remedy offers `_` too).
#[test]
#[ignore = "rv83b F3: the payload-count remedy's binders shadow a parameter"]
fn the_payload_count_remedy_gives_a_program_that_checks() {
    let head = "union A { Hit(amt: u8), Stop }\nproc p(amt: u8, a: A) {\n  match a {\n";
    let src = format!("{head}    .Hit(x, y) => {{}}\n    .Stop => {{}}\n  }}\n}}\n");
    let got = diags(&src);
    assert_eq!(
        got,
        [(
            "D-ARG-COUNT",
            ".Hit(x, y)".to_owned(),
            "write one pattern per field: .Hit(amt)".to_owned()
        )]
    );
    let fixed = format!("{head}    .Hit(amt) => {{}}\n    .Stop => {{}}\n  }}\n}}\n");
    assert_eq!(diags(&fixed), [], "the remedy applied");
}

/// F4: a value with no type of its own returned from no result is
/// D-ANNOTATION-NEEDED alone (shape_refusals.rs ▸ returned_from_no_result
/// returns the value's refusal), whose remedy `Cmd.Stop`, applied, is then
/// D-TYPE-MISMATCH: the remedy does not reach the error, `return` of a
/// value from a proc.
#[test]
#[ignore = "rv83b F4: return .Stop from a proc names a remedy whose fix is still refused"]
fn returning_a_member_from_no_result_names_the_return_remedy() {
    let head = "union Cmd { Move(by: u8), Stop }\nproc q() {\n";
    let src = format!("{head}  return .Stop\n}}\n");
    let got = diags(&src);
    assert!(
        got.iter()
            .any(|(_, _, r)| r.starts_with("write return alone")),
        "{got:#?}"
    );
}

/// F5 (adjacent to question 439, older than `c3ed24a9`): three more user
/// errors whose one report is D-CHECKER-GAP, which 08 Revision 153 keeps
/// for programs with no user error: a destructuring `let` of a value that
/// is no tuple (form 1 in a `let`, stmts.rs ▸ bind_one), and `if let` of a
/// pool's or a protocol's name (form 6's siblings).
#[test]
#[ignore = "rv83b F5: tuple let of a non-tuple, if let of a pool or protocol are D-CHECKER-GAP"]
fn sibling_shape_errors_are_no_checker_gap() {
    for (head, body) in [
        ("", "proc p(m: u8) {\n  let (q, w) = m\n}\n"),
        ("", "proc p(v: v2) {\n  let (q, w) = v\n}\n"),
        (
            "actor Shot 8x8 {\n  hp: u8 = 1\n}\npool shots: Shot[4]\n",
            "proc p() {\n  if let shots {\n    return\n  }\n}\n",
        ),
        (
            "protocol Hp { hp: u8 }\nactor Shot: Hp 8x8 {\n  hp: u8 = 1\n}\n",
            "proc p() {\n  if let Hp {\n    return\n  }\n}\n",
        ),
    ] {
        let src = format!("{head}{body}");
        let got = codes(&src);
        assert!(!got.is_empty(), "{src}");
        assert!(!got.contains(&"D-CHECKER-GAP"), "{src}\n{:?}", diags(&src));
    }
}

/// Checked sound: the step join only widens. A stepped literal-only local
/// written a value past its type is named a type holding its own whole
/// range and that value.
#[test]
fn a_stepped_local_is_named_a_type_holding_its_own_range() {
    for (init, write, want) in [
        ("-1", "200", "i16"),
        ("100", "300", "u16"),
        ("0", "-1", "i16"),
    ] {
        let src = format!("proc p() {{\n  var k = {init}\n  k = k + 1\n  k = {write}\n}}\n");
        let got = diags(&src);
        assert!(
            got.iter()
                .any(|(_, _, r)| r.contains(&format!("var k: {want} = {init}"))),
            "{src}\n{got:#?}"
        );
    }
}
