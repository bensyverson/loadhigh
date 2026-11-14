//! Review rv86a's probes of 109013bf (the walk's single-kind, exclusivity,
//! frame and name checks moved out of it; optional_passed from the
//! elaborator) and 2fcecc02. Each is red on the reviewed tree.

use std::time::{Duration, Instant};

use ldh_diag::Diagnostic;

/// A refused statement put beside each case.
const OTHER: &str = "proc other() {\n  let x: u8 = true\n}\n";

fn parses(src: &str) -> [ldh_syntax::Parse; 1] {
    let parse = ldh_syntax::check("t.ldh", src);
    assert!(parse.errors().is_empty(), "{:?}", parse.errors());
    [parse]
}

fn diags(src: &str) -> Vec<Diagnostic> {
    ldh_check::check(&parses(src)).diagnostics
}

/// Each diagnostic of `code` in `src`, as the source text it spans.
fn spans(src: &str, code: &str) -> Vec<String> {
    diags(src)
        .iter()
        .filter(|d| d.code.name() == code)
        .map(|d| src[d.primary.start..d.primary.end].to_owned())
        .collect()
}

const BALL: &str = "actor Ball 8x8 {\n  vx: u8 = 0\n  wait 1\n}\n";

/// A spawn's own arguments are evaluated before the actor lives, so
/// `spawn Ball(vx: Ball.vx)` reads Ball unguarded: the walk refused it
/// (it typed the arguments before recording the spawn); single_kind.rs
/// records the spawn first and accepts the program.
#[test]
fn rv86a_a_spawns_own_arguments_read_the_kind_before_it_lives() {
    for body in [
        "proc p() {\n  spawn Ball(vx: Ball.vx)\n}\n",
        "proc p() {\n  let b = spawn Ball(vx: Ball.vx)\n}\n",
    ] {
        let src = format!("{BALL}{body}");
        assert_eq!(
            spans(&src, "D-SINGLE-KIND-UNGUARDED"),
            ["Ball"],
            "{body}{:#?}",
            diags(&src)
        );
    }
}

/// A pool's `first` passed or stored where a plain reference is expected
/// was the flow walk's D-OPTIONAL-UNCHECKED (the walk recorded every field
/// chain in optional_passed); the elaborator records only names and
/// unchained fields, so the report is now the elaborator's own, which
/// owners.rs ▸ merge drops beside any error of the walk.
#[test]
fn rv86a_a_pools_first_passed_or_stored_is_refused_beside_another_error() {
    let head = "actor K 8x8 {\n  hp: u8 = 0\n}\npool ks: K[2]\nproc hurt(b: K) {\n  b.hp = 1\n}\n";
    for body in [
        "proc p() {\n  hurt(ks.first)\n}\n",
        "proc p() {\n  let a: K = ks.first\n}\n",
        // Beside the walk's own D-OPTIONAL-UNCHECKED for a subscript.
        "proc p() {\n  hurt(ks.first)\n  hurt(ks[0])\n}\n",
    ] {
        let alone = format!("{head}{body}");
        assert!(
            spans(&alone, "D-OPTIONAL-UNCHECKED").contains(&"ks.first".to_owned()),
            "alone: {body}"
        );
        let beside = format!("{head}{OTHER}{body}");
        assert!(
            spans(&beside, "D-OPTIONAL-UNCHECKED").contains(&"ks.first".to_owned()),
            "beside: {body}{:#?}",
            diags(&beside)
        );
    }
}

/// 2fcecc02's D-NEVER-NONE for `if let h = Hp` says "drop let h = Hp and
/// write Hp for h"; writing Hp for h gives D-CHECKER-GAP (and dropping the
/// one clause of an `if` leaves no condition).
#[test]
fn rv86a_the_protocol_let_remedy_checks_when_applied() {
    let head = "protocol Hp {\n  hp: u8\n}\nactor K: Hp 8x8 {\n  hp: u8 = 0\n}\npool ks: K[2]\n";
    let src = format!("{head}proc p() {{\n  if let h = Hp {{\n    h.hp = 1\n  }}\n}}\n");
    let remedies: Vec<String> = diags(&src)
        .iter()
        .filter_map(|d| d.remedy.clone())
        .collect();
    assert_eq!(remedies, ["drop let h = Hp and write Hp for h"]);
    let applied = format!("{head}proc p() {{\n  Hp.hp = 1\n}}\n");
    let codes: Vec<&str> = diags(&applied).iter().map(|d| d.code.name()).collect();
    assert!(!codes.contains(&"D-CHECKER-GAP"), "{codes:?}");
}

/// A protocol's name as a value is the set of its live conformers (03 ▸
/// Protocols 3), which has no fields: `Hp.hp`, read or written, is
/// D-UNKNOWN-NAME at the member, as a pool's `ks.hp` is (it was a checker
/// gap, the remedy above's end).
#[test]
fn rv86a_a_member_of_a_protocols_set_is_unknown_as_a_pools_is() {
    let head = "protocol Hp {\n  hp: u8\n}\nactor K: Hp 8x8 {\n  hp: u8 = 0\n}\npool ks: K[2]\nvar g: u8 = 0\n";
    for body in ["  Hp.hp = 1\n", "  g = Hp.hp\n"] {
        let src = format!("{head}proc p() {{\n{body}}}\n");
        let got: Vec<String> = diags(&src)
            .iter()
            .map(|d| format!("{} {}", d.code.name(), d.message))
            .collect();
        assert_eq!(got, ["D-UNKNOWN-NAME Hp.hp is not declared"], "{body}");
    }
}

/// The best of three checks of `src`.
fn time(src: &str) -> Duration {
    let parses = parses(src);
    (0..3)
        .map(|_| {
            let t = Instant::now();
            let _ = ldh_check::check(&parses);
            t.elapsed()
        })
        .min()
        .expect("three runs")
}

fn grows_at_most(small: &str, large: &str, factor: f64) {
    let (a, b) = (time(small), time(large));
    let a = a.max(Duration::from_millis(2));
    eprintln!("small {a:?} large {b:?}");
    assert!(
        b.as_secs_f64() <= a.as_secs_f64() * factor,
        "{a:?} then {b:?}"
    );
}

/// Each D-SINGLE-KIND-UNGUARDED computes its item label from its position
/// (tile_handles.rs ▸ label scans the item's children for a handler), so
/// n reports in one scene's script cost n × n; the walk kept its label.
#[test]
#[ignore = "pre-release: measures time"]
fn prerelease_rv86a_many_unguarded_uses_in_one_scene_are_linear() {
    let mk = |n: usize| {
        let body: String = (0..n).map(|_| "  Ball.vx = 1\n").collect();
        format!("{BALL}scene S {{\n{body}  wait 1\n}}\n")
    };
    grows_at_most(&mk(1000), &mk(4000), 8.0);
}

/// call_facts.rs walks each item from a stack, last child first, so every
/// voice call precedes the one kept so far and builds its diagnostic and
/// label anew: n voice calls in one scene cost n × n.
#[test]
#[ignore = "pre-release: measures time"]
fn prerelease_rv86a_many_voice_calls_in_one_scene_are_linear() {
    let mk = |n: usize| {
        let body: String = (0..n).map(|_| "  sound.stop(.noise)\n").collect();
        format!("use std.sound\nscene S {{\n{body}  wait 1\n}}\n")
    };
    grows_at_most(&mk(1000), &mk(16000), 32.0);
}
