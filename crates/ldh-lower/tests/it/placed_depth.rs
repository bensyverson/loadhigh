//! Procs lowered in place (question 908 (a); placed.rs) nest as deep as
//! their calls: a chain of them is lowered on a test thread's 2 MiB stack
//! up to the limit, and refused by name past it, rather than overflowing
//! (the rv28 stack probe's 500-deep chain).

use ldh_ir::ast;
use ldh_lower::LowerError;

use crate::support::lower_text;

/// `depth` procs, each calling the next in an assignment, the last going
/// to a scene.
fn chain(depth: usize) -> String {
    let mut s = String::from("game T { target: dmg, edition: 1 }\nvar v: u8 = 0\n");
    for i in 0..depth {
        let call = if i + 1 == depth {
            "goto U".to_owned()
        } else {
            format!("v = p{}()", i + 1)
        };
        s += &format!("proc p{i}() -> u8 {{\n  {call}\n  return 1\n}}\n");
    }
    s += "scene S {\n  on press a { v = p0() }\n  loop { yield }\n}\nscene U {\n  loop { yield }\n}\nstart S\n";
    s
}

#[test]
fn a_chain_of_placed_procs_to_the_limit_lowers() {
    let p = lower_text("p", &chain(24)).expect("builds");
    assert!(
        p.routines.iter().all(|r| !r.name.starts_with('p')),
        "no routine"
    );
}

#[test]
fn a_chain_past_the_limit_is_refused_by_name_not_overflowed() {
    match lower_text("p", &chain(400)) {
        Err(LowerError::Unsupported { what, .. }) => {
            assert!(what.contains("nested more than 24 deep"), "{what}");
        }
        other => panic!("{other:?}"),
    }
}

// ---- the call walk over a long chain (leaf `xskPjX`) -----------------------

/// How long the chains below are: past the depth a walk that recursed
/// through calls could take on the test thread's 2 MiB stack.
const CHAIN: usize = 6000;

/// The checked program of `text`, given to `f`.
fn checked(text: &str, f: impl FnOnce(&ast::Program)) {
    let parses = vec![ldh_syntax::check("p.ldh", text)];
    let checked = ldh_check::check(&parses);
    let errors: Vec<_> = checked.diagnostics.iter().map(|d| &d.message).collect();
    f(checked.runnable().unwrap_or_else(|| panic!("{errors:?}")));
}

/// The names of the callables scene S's script reaches, in walk order.
fn reached(p: &ast::Program) -> Vec<String> {
    ldh_lower::reached_callables(p, &p.scenes[0].script.block)
        .into_iter()
        .map(|id| p.callables[id.index()].name.clone())
        .collect()
}

#[test]
fn the_call_walk_reaches_every_link_of_a_long_chain_in_order() {
    let mut src = String::from("game T { target: dmg, edition: 1 }\nvar v: u8 = 0\n");
    for i in 0..CHAIN {
        src += &format!("proc p{i}() {{\n  p{}()\n}}\n", i + 1);
    }
    src += &format!("proc p{CHAIN}() {{\n  v = 1\n}}\n");
    src += "scene S {\n  p0()\n  loop { yield }\n}\nstart S\n";
    checked(&src, |p| {
        let want: Vec<String> = (0..=CHAIN).map(|i| format!("p{i}")).collect();
        assert!(reached(p) == want, "the chain, in order");
    });
}

#[test]
fn the_call_walk_enters_each_callee_once_depth_first() {
    let src = "game T { target: dmg, edition: 1 }\nvar v: u8 = 0\nproc e() {\n  v = 1\n}\nproc c() {\n  e()\n}\nproc d() {\n  v = 2\n}\nproc a() {\n  c()\n}\nproc b() {\n  c()\n  d()\n}\nscene S {\n  a()\n  b()\n  a()\n  loop { yield }\n}\nstart S\n";
    checked(src, |p| assert_eq!(reached(p), ["a", "c", "e", "b", "d"]));
}

/// Procs `p0` to `p{CHAIN}`, each passing its parameter to the next (so
/// none is lowered in place: each is a routine), the last setting `v`,
/// called from scene S.
fn routine_chain() -> String {
    let mut s = String::from("game T { target: dmg, edition: 1 }\nvar v: u8 = 0\n");
    for i in 0..CHAIN {
        s += &format!("proc p{i}(n: u8) {{\n  p{}(n)\n}}\n", i + 1);
    }
    s += &format!("proc p{CHAIN}(n: u8) {{\n  v = n\n}}\n");
    s += "scene S {\n  p0(1)\n  loop { yield }\n}\nstart S\n";
    s
}

/// The whole lowering of the chain: the call walk, and placed.rs ▸
/// placed_set, which once walked every proc's callees per proc.
#[test]
#[ignore = "pre-release: about 3 s, the check and lowering of 6000 procs"]
fn prerelease_a_long_chain_of_procs_lowers_without_overflowing() {
    let p = lower_text("p", &routine_chain()).expect("builds");
    assert!(p.routines.len() > CHAIN, "{} routines", p.routines.len());
}
