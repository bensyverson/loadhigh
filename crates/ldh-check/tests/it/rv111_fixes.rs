//! Review rv111's fixes to the start rules, beyond its probes
//! (rv111_probes.rs): a call cycle through a default is D-RECURSION (03 ▸
//! Callables: the call graph is acyclic, and a construction's left-out
//! defaults are calls), in each spelling that reaches a default; a `let`
//! cycle through one is the second wording's.

use super::rv101_probes::diags_files;

/// A scene to start, after a test's own declarations.
const TAIL: &str = "scene S {\n  loop { yield }\n}\nstart S\n";

/// Each diagnostic as `line:col CODE: message`.
fn all(decls: &str) -> Vec<String> {
    diags_files(&[("t.ldh", &format!("{decls}{TAIL}"))])
        .iter()
        .map(|d| {
            format!(
                "{}:{} {}: {}",
                d.primary.line,
                d.primary.col,
                d.code.name(),
                d.message
            )
        })
        .collect()
}

#[test]
fn a_fn_reaching_itself_through_a_record_default_is_recursion() {
    assert_eq!(
        all(
            "record R { x: u8 = f() }\nfn f() -> u8 {\n  let r = R()\n  return r.x\n}\nvar a: u8 = f()\n"
        ),
        ["2:4 D-RECURSION: fn f calls itself via the default of R.x"]
    );
}

#[test]
fn a_fn_reaching_itself_through_a_bare_payload_variant_is_recursion() {
    assert_eq!(
        all(
            "union M { On(x: u8 = f()), Off }\nfn f() -> u8 {\n  let m: M = .On\n  return 1\n}\nvar a: u8 = f()\n"
        ),
        ["2:4 D-RECURSION: fn f calls itself via the default of M.On.x"]
    );
}

/// A parameter's default is evaluated at each call that leaves it out,
/// so `g` calling `f()` calls `g` again; the effect facts do not see it,
/// since a parameter's default is no part of the callee's body.
#[test]
fn a_fn_reaching_itself_through_a_parameter_default_is_recursion() {
    assert_eq!(
        all(
            "fn f(n: u8 = g()) -> u8 {\n  return n\n}\nfn g() -> u8 {\n  return f()\n}\nvar a: u8 = g()\n"
        ),
        ["4:4 D-RECURSION: fn g calls itself via the default of parameter n of fn f"]
    );
}

/// A proc call stands as a record default's whole value (question 413),
/// so a proc can be on such a cycle too.
#[test]
fn a_proc_reaching_itself_through_a_record_default_is_recursion() {
    assert_eq!(
        all(
            "record R { x: u8 = p() }\nproc p() -> u8 {\n  let r = R()\n  return r.x\n}\nproc q() {\n  let k = p()\n}\n"
        ),
        ["2:6 D-RECURSION: proc p calls itself via the default of R.x"]
    );
}

/// Two `fn`s and a default: once, at the first `fn` on the cycle that
/// leaves the default out.
#[test]
fn a_longer_cycle_through_a_default_is_reported_once() {
    assert_eq!(
        all(
            "record R { x: u8 = g() }\nfn f() -> u8 {\n  return R().x\n}\nfn g() -> u8 {\n  return f()\n}\nvar a: u8 = f()\n"
        ),
        ["2:4 D-RECURSION: fn f calls itself via the default of R.x"]
    );
}

/// A cycle of `fn`s alone is the callables' D-RECURSION; one that also
/// passes through a default is not reported a second time.
#[test]
fn a_fn_cycle_through_a_default_and_alone_is_reported_once() {
    assert_eq!(
        all(
            "record R { x: u8 = f() }\nfn f() -> u8 {\n  let r = R()\n  return r.x + f()\n}\nvar a: u8 = f()\n"
        ),
        ["2:4 D-RECURSION: fn f calls itself via f"]
    );
}

#[test]
fn defaults_constructing_each_other_are_recursion() {
    assert_eq!(
        all("record R { x: u8 = T().y }\nrecord T { y: u8 = R().x }\nvar a: R = R()\n"),
        ["1:20 D-RECURSION: the default of R.x reaches itself via T()"]
    );
}

#[test]
fn a_default_constructing_its_own_record_is_recursion() {
    assert_eq!(
        all("record R { x: u8 = R().x }\nvar a: R = R()\n"),
        ["1:20 D-RECURSION: the default of R.x reaches itself via R()"]
    );
}

/// A record that holds itself has no size, and no construction of it
/// can be made: D-TYPE-HOLDS-ITSELF alone.
#[test]
fn a_type_holding_itself_through_a_default_is_not_recursion_too() {
    assert_eq!(
        all("record R { x: u8 = 1, r: R = R() }\nvar a: u8 = 1\n"),
        ["1:23 D-TYPE-HOLDS-ITSELF: record R holds itself via R.r, so it has no size"]
    );
}

#[test]
fn a_let_reading_itself_through_a_default_is_recursion() {
    assert_eq!(
        all("record R { x: u8 = A.x }\nlet A: R = R()\n"),
        ["2:5 D-RECURSION: let A reads itself via the default of R.x"]
    );
}

/// A construction that gives the field, and a call that passes the
/// parameter, leave no default out, so call nothing back.
#[test]
fn a_given_field_or_parameter_is_no_cycle() {
    for src in [
        "record R { x: u8 = f() }\nfn f() -> u8 {\n  return R(x: 1).x\n}\nvar a: u8 = f()\n",
        "record R { x: u8 = 1 }\nfn f(n: u8 = g()) -> u8 {\n  return n\n}\nfn g() -> u8 {\n  return f(1)\n}\nvar a: u8 = g()\n",
    ] {
        assert_eq!(all(src), Vec::<String>::new(), "{src}");
    }
}
