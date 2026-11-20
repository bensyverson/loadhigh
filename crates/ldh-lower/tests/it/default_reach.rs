//! Leaf NTixAa (review rv159 L2, L3): what a statement's code can run
//! includes the defaults it leaves out, a record field's and a union
//! payload field's, which may call a `proc` or a `fn` (03 ▸ Records). The
//! call walk (reach.rs, which recycles.rs ▸ may_replace_running and the
//! camera's keeping read) follows them, and so does the test for a
//! default that can run a proc (pinned.rs ▸ effectful_defaults).

use ldh_ir::ast;

use crate::support::lower_text;

const HEAD: &str = "game P { target: dmg, edition: 1 }\n";

fn checked(text: &str, f: impl FnOnce(&ast::Program)) {
    let parses = vec![ldh_syntax::check("p.ldh", text)];
    let checked = ldh_check::check(&parses);
    let p = checked.runnable().unwrap_or_else(|| {
        panic!(
            "does not check: {:?}",
            checked
                .diagnostics
                .iter()
                .map(|d| d.message.clone())
                .collect::<Vec<_>>()
        )
    });
    f(p);
}

/// The names of the callables the scene's handlers reach.
fn reached(p: &ast::Program) -> Vec<String> {
    let mut names: Vec<String> = p.scenes[0]
        .handlers
        .iter()
        .flat_map(|h| ldh_lower::reached_callables(p, &h.body.block))
        .map(|id| p.callables[id.index()].name.clone())
        .collect();
    names.sort();
    names.dedup();
    names
}

/// A `fn` that only a record field's default calls, naming `camera`: the
/// camera is kept for it, so the program builds.
#[test]
fn a_fn_only_a_record_default_calls_keeps_the_camera() {
    let p = lower_text(
        "p",
        &format!(
            "{HEAD}var o1: u8 = 0\nfn cx() -> u8 {{\n  return camera.x as u8\n}}\nrecord Q {{ b: u8 = cx() }}\nscene S {{\n  every frame {{ o1 = Q().b }}\n  loop {{ yield }}\n}}\nstart S\n"
        ),
    )
    .expect("lowers");
    assert!(p.camera.is_some(), "the camera is kept");
}

/// The walk follows a record field's default into the proc it calls.
#[test]
fn the_call_walk_follows_a_record_field_default() {
    checked(
        &format!(
            "{HEAD}var n: u8 = 0\nvar o1: u8 = 0\nproc bump() -> u8 {{\n  n += 1\n  return n\n}}\nrecord Q {{ b: u8 = bump() }}\nscene S {{\n  every frame {{ o1 = Q().b }}\n  loop {{ yield }}\n}}\nstart S\n"
        ),
        |p| assert_eq!(reached(p), ["bump"]),
    );
}

/// And a union payload field's default, and a default's own defaults.
#[test]
fn the_call_walk_follows_a_payload_default_and_nested_defaults() {
    checked(
        &format!(
            "{HEAD}var n: u8 = 0\nvar o1: u8 = 0\nproc bump() -> u8 {{\n  n += 1\n  return n\n}}\nfn twice(a: u8) -> u8 {{\n  return a + a\n}}\nunion U {{ A(x: u8 = bump()), B }}\nrecord R {{ c: u8 = twice(3) }}\nrecord H {{ a: u8, u: U, r: R = R() }}\nvar out: H = H(a: 0, u: U.B)\nscene S {{\n  every frame {{ out = H(a: n, u: U.A()) }}\n  loop {{ yield }}\n}}\nstart S\n"
        ),
        |p| assert_eq!(reached(p), ["bump", "twice"]),
    );
}

/// A union payload field's default that runs a proc is an effectful
/// default, as a record field's is.
#[test]
fn a_payload_default_running_a_proc_is_effectful() {
    checked(
        &format!(
            "{HEAD}var n: u8 = 1\nproc bump() -> u8 {{\n  n += 1\n  return n\n}}\nunion U {{ A(x: u8 = bump()), B }}\nvar u: U = U.B\nscene S {{\n  every frame {{ u = U.A() }}\n  loop {{ yield }}\n}}\nstart S\n"
        ),
        |p| assert!(ldh_lower::effectful_defaults(p)),
    );
}

/// A record field's default that constructs a union whose payload default
/// runs a proc is effectful through it.
#[test]
fn a_record_default_through_a_payload_default_is_effectful() {
    checked(
        &format!(
            "{HEAD}var n: u8 = 1\nproc bump() -> u8 {{\n  n += 1\n  return n\n}}\nunion U {{ A(x: u8 = bump()), B }}\nrecord Q {{ u: U = U.A() }}\nvar q: Q = Q(u: U.B)\nscene S {{\n  every frame {{ q = Q() }}\n  loop {{ yield }}\n}}\nstart S\n"
        ),
        |p| assert!(ldh_lower::effectful_defaults(p)),
    );
}

/// Constant payload defaults are not effectful.
#[test]
fn a_constant_payload_default_is_not_effectful() {
    checked(
        &format!(
            "{HEAD}union U {{ A(x: u8 = 4), B }}\nvar u: U = U.B\nscene S {{\n  every frame {{ u = U.A() }}\n  loop {{ yield }}\n}}\nstart S\n"
        ),
        |p| assert!(!ldh_lower::effectful_defaults(p)),
    );
}
