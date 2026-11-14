//! Codes only the walk gave, moved into the elaborator at the position
//! where their type is decided (question 428 (c), leaf `n3OK3g`; design
//! part 12 ▸ Where the checks no judge owns live, Revision 901), each
//! with the walk's wording and span. What each move newly reaches: a
//! report beside another error, which must stay one report, and an
//! operand an earlier error left Unknown, which must stay silent.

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

/// Each diagnostic of `code` in `src`, as its message.
fn messages(src: &str, code: &str) -> Vec<String> {
    diags(src)
        .iter()
        .filter(|d| d.code.name() == code)
        .map(|d| d.message.clone())
        .collect()
}

/// Each diagnostic of `code` in `src`, as the source text it spans.
fn spans(src: &str, code: &str) -> Vec<String> {
    diags(src)
        .iter()
        .filter(|d| d.code.name() == code)
        .map(|d| src[d.primary.start..d.primary.end].to_owned())
        .collect()
}

/// Every code `src` draws.
fn codes(src: &str) -> Vec<&'static str> {
    diags(src).iter().map(|d| d.code.name()).collect()
}

/// The walk alone gives no diagnostic of `code` for `src`.
fn not_the_walks(src: &str, code: &str) {
    let walk = ldh_check::core_lang::debug::walk_diagnostics(&parses(src));
    let codes: Vec<&str> = walk.iter().map(|d| d.code.name()).collect();
    assert!(!codes.contains(&code), "{src}{codes:?}");
}

// ---- D-TARGETS-SHAPE ------------------------------------------------------

const TARGETS: &str = "record Bare { name: text }\nvar bares: Bare[2]\n";

#[test]
fn a_targets_list_lacking_a_field_is_not_the_walks() {
    let src = format!("{TARGETS}task t() {{\n  let c = await menu targets bares\n}}\n");
    not_the_walks(&src, "D-TARGETS-SHAPE");
    assert_eq!(
        messages(&src, "D-TARGETS-SHAPE"),
        ["menu targets bares: record Bare has no hp: u8 field"]
    );
    assert_eq!(spans(&src, "D-TARGETS-SHAPE"), ["bares"]);
}

#[test]
fn a_targets_list_lacking_a_field_is_reported_once_beside_another_error() {
    let src = format!("{TARGETS}{OTHER}task t() {{\n  let c = await menu targets bares\n}}\n");
    assert_eq!(spans(&src, "D-TARGETS-SHAPE"), ["bares"]);
    assert_eq!(spans(&src, "D-TYPE-MISMATCH"), ["true"]);
}

#[test]
fn a_targets_list_nothing_declares_is_only_unknown() {
    let src = "task t() {\n  let c = await menu targets nosuch\n}\n";
    assert_eq!(codes(src), ["D-UNKNOWN-NAME"]);
}

// ---- a union variant's payload: D-ARG-ORDER, D-ARG-TWICE, D-ARG-COUNT, ---
// ---- and D-UNKNOWN-NAME for a label --------------------------------------

const ACT: &str = "union Act { Idle, Move(by: i8), Heal(target: u8, amount: u8 = 0) }\n";

/// `init`, a value of `Act`, as a local's in a `proc`, with `OTHER`
/// beside it where `other`.
fn payload(init: &str, other: bool) -> String {
    let other = if other { OTHER } else { "" };
    format!("{ACT}{other}proc p() {{\n  var a: Act = {init}\n}}\n")
}

#[test]
fn a_payloads_binding_errors_are_not_the_walks() {
    let order = "Act.Heal: the positional argument 1 follows the labeled argument amount";
    let twice = "Act.Heal: target is passed twice";
    for (init, code, message) in [
        (".Heal(amount: 2, 1)", "D-ARG-ORDER", order),
        ("Act.Heal(amount: 2, 1)", "D-ARG-ORDER", order),
        (".Heal(1, target: 2)", "D-ARG-TWICE", twice),
        ("Act.Heal(1, target: 2)", "D-ARG-TWICE", twice),
        (
            ".Move(x: 1)",
            "D-UNKNOWN-NAME",
            "Act.Move.x is not declared; nearest: Act.Move.by",
        ),
        (
            ".Move()",
            "D-ARG-COUNT",
            "Act.Move: nothing is passed for by: i8, declared without a default",
        ),
        (
            "Act.Move(1, 2)",
            "D-ARG-COUNT",
            "Act.Move takes 1 argument; this call passes 2",
        ),
        (
            ".Idle()",
            "D-ARG-COUNT",
            "Act.Idle takes no payload; this call passes an empty ()",
        ),
    ] {
        let src = payload(init, false);
        not_the_walks(&src, code);
        assert_eq!(messages(&src, code), [message], "{init}");
    }
}

#[test]
fn a_payloads_binding_errors_are_reported_once_beside_another_error() {
    for (init, code) in [
        (".Heal(amount: 2, 1)", "D-ARG-ORDER"),
        (".Heal(1, target: 2)", "D-ARG-TWICE"),
        (".Move(x: 1)", "D-UNKNOWN-NAME"),
        (".Move()", "D-ARG-COUNT"),
        (".Idle()", "D-ARG-COUNT"),
    ] {
        let src = payload(init, true);
        not_the_walks(&src, code);
        assert_eq!(messages(&src, code).len(), 1, "{init}");
        assert_eq!(spans(&src, "D-TYPE-MISMATCH"), ["true"], "{init}");
    }
}

/// A call's binding errors are the desugarer's, kept beside the walk's
/// errors now that the walk gives none (owners.rs ▸ elaborator_only).
#[test]
fn a_calls_binding_errors_are_kept_beside_another_error() {
    let src = format!(
        "proc g(a: u8, b: u8 = 0) {{\n}}\n{OTHER}proc p() {{\n  g(b: 1, 2)\n  g(1, a: 2)\n}}\n"
    );
    not_the_walks(&src, "D-ARG-ORDER");
    not_the_walks(&src, "D-ARG-TWICE");
    assert_eq!(spans(&src, "D-ARG-ORDER"), ["2"]);
    assert_eq!(spans(&src, "D-ARG-TWICE"), ["a"]);
}

/// The walk typed a variant compared with `==` as anywhere else, so its
/// payload's binding errors stood beside D-UNION-EQUALITY.
#[test]
fn a_compared_payloads_binding_error_stands_beside_union_equality() {
    for cond in ["a == .Heal(1, target: 2)", ".Heal(1, target: 2) != a"] {
        let src = format!("{ACT}var a: Act = .Idle\nproc p() {{\n  if {cond} {{\n  }}\n}}\n");
        not_the_walks(&src, "D-ARG-TWICE");
        let mut got = codes(&src);
        got.sort_unstable();
        assert_eq!(got, ["D-ARG-TWICE", "D-UNION-EQUALITY"], "{cond}");
    }
}

#[test]
fn a_payload_of_an_unknown_value_is_only_its_own_error() {
    let src = payload(".Heal(nosuch, target: 2)", false);
    not_the_walks(&src, "D-ARG-TWICE");
    let mut got = codes(&src);
    got.sort_unstable();
    assert_eq!(got, ["D-ARG-TWICE", "D-UNKNOWN-NAME"]);
}

// ---- W-UNREACHABLE for an else on a recycling spawn -----------------------

const POOLS: &str =
    "actor Shot 8x8 {\n  hp: u8 = 1\n}\npool shots: Shot[4]\npool sparks: Shot[4] recycle\n";

#[test]
fn an_else_on_a_recycling_spawn_is_not_the_walks() {
    let src = format!(
        "{POOLS}proc fire() {{\n  let p = spawn Shot(hp: 3) in sparks else {{ return }}\n  p.hp = 2\n  spawn Shot() in sparks else {{ return }}\n  spawn Shot() in shots else {{ return }}\n}}\n"
    );
    not_the_walks(&src, "W-UNREACHABLE");
    assert_eq!(
        messages(&src, "W-UNREACHABLE"),
        [
            "the else at :7 never runs: spawn Shot(hp: 3) in sparks cannot fail, since sparks is a recycle pool",
            "the else at :9 never runs: spawn Shot() in sparks cannot fail, since sparks is a recycle pool",
        ]
    );
    assert_eq!(spans(&src, "W-UNREACHABLE"), ["{ return }", "{ return }"]);
}

#[test]
fn an_else_on_a_recycling_spawn_is_reported_once_beside_another_error() {
    let src = format!(
        "{POOLS}{OTHER}proc fire() {{\n  spawn Shot(hp: true) in sparks else {{ return }}\n}}\n"
    );
    not_the_walks(&src, "W-UNREACHABLE");
    assert_eq!(spans(&src, "W-UNREACHABLE"), ["{ return }"]);
    assert_eq!(spans(&src, "D-TYPE-MISMATCH"), ["true", "true"]);
}

/// A pool parameter named like the recycle pool is nearer, and a spawn
/// into it can fail.
#[test]
fn an_else_on_a_spawn_into_a_parameter_named_like_a_recycle_pool_is_reachable() {
    let src = format!(
        "{POOLS}proc fire(sparks: pool Shot) {{\n  spawn Shot() in sparks else {{ return }}\n}}\n"
    );
    assert!(spans(&src, "W-UNREACHABLE").is_empty());
}

// ---- D-TYPE-MISMATCH for a name of another kind (play, music, on hit) ----

const SOUNDS: &str = "sfx blip\nsong tune\nvar n: u8 = 0\n";

#[test]
fn a_played_name_of_another_kind_is_not_the_walks() {
    let src = format!(
        "{SOUNDS}proc p(s: u8) {{\n  play tune\n  play s\n  play n\n  play p\n  music blip\n}}\n"
    );
    not_the_walks(&src, "D-TYPE-MISMATCH");
    assert_eq!(
        messages(&src, "D-TYPE-MISMATCH"),
        [
            "expected sfx in play, found song (tune)",
            "expected sfx in play, found u8 (s)",
            "expected sfx in play, found u8 (n)",
            "expected sfx in play, found proc (p)",
            "expected song in music, found sfx (blip)",
        ]
    );
    assert_eq!(
        spans(&src, "D-TYPE-MISMATCH"),
        ["tune", "s", "n", "p", "blip"]
    );
}

#[test]
fn a_hit_of_another_kind_is_not_the_walks() {
    let src = "scene Play {\n  wait 1\n}\nactor Hero 8x8 {\n  on hit Play { }\n}\n";
    not_the_walks(src, "D-TYPE-MISMATCH");
    assert_eq!(
        messages(src, "D-TYPE-MISMATCH"),
        ["expected an actor kind or protocol in on hit, found scene (Play)"]
    );
}

#[test]
fn a_name_of_another_kind_is_reported_once_beside_another_error() {
    let src = format!(
        "{SOUNDS}{OTHER}proc p() {{\n  play tune\n}}\nactor Hero 8x8 {{\n  on hit n {{ }}\n}}\n"
    );
    assert_eq!(spans(&src, "D-TYPE-MISMATCH"), ["true", "tune", "n"]);
}

#[test]
fn a_played_name_nothing_declares_is_only_unknown() {
    let src = format!("{SOUNDS}proc p() {{\n  play nosuch\n  music nosuch\n}}\n");
    assert_eq!(codes(&src), ["D-UNKNOWN-NAME", "D-UNKNOWN-NAME"]);
}

// ---- D-WAIT-ZERO ----------------------------------------------------------

/// Each D-WAIT-ZERO in `src`, as its span's text and its remedy.
fn zero_waits(src: &str) -> Vec<(String, String)> {
    diags(src)
        .iter()
        .filter(|d| d.code.name() == "D-WAIT-ZERO")
        .map(|d| {
            let text = src[d.primary.start..d.primary.end].to_owned();
            (text, d.remedy.clone().unwrap_or_default())
        })
        .collect()
}

#[test]
fn a_zero_wait_in_each_spelling_is_not_the_walks() {
    let src = "let Z: u8 = 0\nlet U = 0\nlet S: i8 = 0\nscene Main {\n  wait 0\n  wait (0)\n  wait Z\n  wait U\n  wait S\n  yield\n}\n";
    not_the_walks(src, "D-WAIT-ZERO");
    let pair = |t: &str, r: &str| (t.to_owned(), r.to_owned());
    assert_eq!(
        zero_waits(src),
        [
            pair("wait 0", "delete it, or yield"),
            pair("wait (0)", "delete it, or yield: (0) is 0"),
            pair("wait Z", "delete it, or yield: Z is 0"),
            pair("wait U", "delete it, or yield: U is 0"),
            pair("wait S", "delete it, or yield: S is 0"),
        ]
    );
    // A signed count is also refused for its type (wait_counts.rs).
    assert_eq!(spans(src, "D-TYPE-MISMATCH"), ["S"]);
}

#[test]
fn a_zero_wait_is_reported_once_beside_another_error() {
    let src = format!("{OTHER}scene Main {{\n  wait 0\n  yield\n}}\n");
    not_the_walks(&src, "D-WAIT-ZERO");
    assert_eq!(spans(&src, "D-WAIT-ZERO"), ["wait 0"]);
    assert_eq!(spans(&src, "D-TYPE-MISMATCH"), ["true"]);
}

#[test]
fn a_wait_whose_count_is_refused_or_nonzero_is_no_zero_wait() {
    let src = "let N = 1\nproc p(z: u8) {\n}\nscene Main {\n  wait nosuch\n  wait N\n  wait 1 - 1 + 1\n  yield\n}\n";
    assert_eq!(codes(src), ["D-UNKNOWN-NAME"]);
}
