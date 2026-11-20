//! Review rv66b's probes of 2985cec and ca8b769 (only `if let` and
//! `guard let` unwrap, in both checkers).

use ldh_check::core_lang::debug::elaborated;

const HEAD: &str =
    "actor Ball 8x8 {\n  hp: u8 = 1\n  mate: Ball? = none\n}\npool bs: Ball[4]\nvar n: u8 = 0\n";

fn parse(src: &str) -> ldh_syntax::Parse {
    let p = ldh_syntax::check("t.ldh", src);
    assert!(p.errors().is_empty(), "{:?}\n{src}", p.errors());
    p
}

/// What each checker says: `today` is `ldh_check::check`'s list (in shadow
/// mode, judge codes from the elaborator), `elab` the elaborator's own.
struct Seen {
    today: Vec<String>,
    elab: Vec<String>,
}

fn seen(body: &str) -> Seen {
    let s = format!("{HEAD}{body}");
    let parses = [parse(&s)];
    let checked = ldh_check::check(&parses);
    let today = checked
        .diagnostics
        .iter()
        .map(|d| {
            format!(
                "{}:{} {} {} | {}",
                d.primary.line,
                d.primary.col,
                d.code.name(),
                d.message,
                d.remedy.as_deref().unwrap_or("")
            )
        })
        .collect();
    let p = elaborated(&[parse(&s)]);
    Seen {
        today,
        elab: p.diags,
    }
}

/// Both checkers refuse `body` with D-OPTIONAL-UNCHECKED.
#[track_caller]
fn both_refuse(body: &str) {
    let s = seen(body);
    assert!(
        s.today.iter().any(|d| d.contains("D-OPTIONAL-UNCHECKED")),
        "today accepts: {:#?}\n{body}",
        s.today
    );
    assert!(
        s.elab.iter().any(|d| d.contains("D-OPTIONAL-UNCHECKED")),
        "elaborator accepts: {:#?}\n{body}",
        s.elab
    );
}

// F1: a field of a field through a name `if let` / `guard let` unwrapped
// under its own name: today's checker types `b.mate` Unknown, since `b` is
// still `Ball?` to it, and accepts; the elaborator refuses.
#[test]
fn f1_a_field_of_a_field_through_a_same_name_unwrap_is_unchecked() {
    for body in [
        "proc a(b: Ball?) {\n  if let b {\n    n = b.mate.hp\n  }\n}\n",
        "proc a(b: Ball?) {\n  if let b {\n    b.mate.hp = 3\n  }\n}\n",
        "proc a(b: Ball?) {\n  if let b {\n    kill b.mate\n  }\n}\n",
        "proc a(b: Ball?) {\n  guard let b else { return }\n  n = b.mate.hp\n}\n",
    ] {
        both_refuse(body);
    }
}

// F2: an `if` of a reference (or its optional) and `none`, or of `Ball`
// and `Ball?`, meets in the optional in the elaborator (S1) but types
// Unknown in today's checker (chain_misuse.rs ▸ branches), which then
// judges no access through it.
#[test]
fn f2_an_if_of_a_reference_and_none_is_optional_in_both() {
    for body in [
        "proc a(c: Ball?, t: bool) {\n  let d = if t { c } else { none }\n  n = d.hp\n}\n",
        "proc a(c: Ball, t: bool) {\n  let d = if t { none } else { c }\n  n = d.hp\n}\n",
        "proc a(c: Ball, g: Ball?, t: bool) {\n  let d = if t { c } else { g }\n  n = d.hp\n}\n",
        "proc a(c: Ball, t: bool) {\n  let d = if t { c } else { none }\n  d.hp = 2\n}\n",
        "proc a(c: Ball, t: bool) {\n  let d = if t { none } else { c }\n  kill d\n}\n",
        "proc a(c: Ball, t: bool) {\n  n = (if t { c } else { none }).hp\n}\n",
    ] {
        both_refuse(body);
    }
}

// F3: a kill of `none`, or of an `if` with a `none` branch: today's
// checker accepts (of_kill needs an optional reference type).
#[test]
fn f3_a_kill_that_may_be_none_by_a_none_branch_is_refused_by_today() {
    for body in [
        "proc a(c: Ball, t: bool) {\n  kill if t { c } else { none }\n}\n",
        "proc a(c: Ball) {\n  kill if n > 1 { none } else { c }\n}\n",
        "proc a() {\n  kill none\n}\n",
    ] {
        let s = seen(body);
        assert!(
            s.today.iter().any(|d| d.contains("D-")),
            "today accepts: {body}"
        );
    }
}

// F4: the elaborator's remedy for the `none` branch of a kill's `if`:
// `none may be none here`, `if let b = none { kill b }`.
#[test]
fn f4_no_remedy_binds_none() {
    for body in [
        "proc a(c: Ball, t: bool) {\n  kill if t { c } else { none }\n}\n",
        "proc a(c: Ball?, t: bool) {\n  kill if t { c } else { none }\n}\n",
    ] {
        let s = seen(body);
        for d in s.elab.iter().chain(&s.today) {
            assert!(!d.contains("none may be none"), "{d}");
            assert!(!d.contains("= none {"), "{d}");
        }
    }
}

// F5: the `guard let` remedy after an early exit, followed, still leaves
// the use refused: a reassignment between (the guard's name becomes a
// `let` the elaborator refuses to assign, and today's walk ends the
// unwrap), or a wait of a kind some kill can kill.
#[test]
fn f5_a_guard_let_remedy_is_offered_only_where_following_it_compiles() {
    for body in [
        "proc a(b: Ball?, c: Ball?) {\n  var d: Ball? = b\n  if d == none {\n    return\n  }\n  d = c\n  n = d.hp\n}\n",
        "task a(b: Ball?) {\n  if b == none { return }\n  wait 1\n  n = b.hp\n}\nproc z(x: Ball) {\n  kill x\n}\n",
    ] {
        let s = seen(body);
        for d in s.elab.iter().chain(&s.today) {
            assert!(!d.contains("guard let"), "{d}\n{body}");
        }
    }
}

fn time_check(src: &str) -> (std::time::Duration, usize) {
    let parses = [parse(src)];
    let mut count = 0;
    let best = (0..3)
        .map(|_| {
            let t = std::time::Instant::now();
            count = ldh_check::check(&parses).diagnostics.len();
            t.elapsed()
        })
        .min()
        .expect("three runs");
    (best, count)
}

/// One item with many fresh-binder remedies (`fresh` splits the item's
/// whole text per call), and many items with one each (`item_scope`
/// walks the file's items per call).
#[test]
#[ignore = "pre-release: a timing bound, which needs a quiet core"]
fn prerelease_timing_rv66b_many_fresh_binder_remedies_are_linear() {
    let one_item = |n: usize| {
        let mut s = String::from(HEAD);
        s.push_str("proc p(x: Ball) {\n");
        for _ in 0..n {
            s.push_str("  n = x.mate.hp\n  kill x.mate\n");
        }
        s.push_str("}\n");
        s
    };
    let many_items = |n: usize| {
        let mut s = String::from(HEAD);
        for k in 0..n {
            s.push_str(&format!("proc p{k}(x: Ball) {{\n  n = x.mate.hp\n}}\n"));
        }
        s
    };
    let control_locals = |n: usize| {
        let mut s = String::from(HEAD);
        s.push_str("proc p(b: Ball?) {\n");
        for _ in 0..n {
            s.push_str("  n = b.hp\n  kill b\n");
        }
        s.push_str("}\n");
        s
    };
    let control_clean = |n: usize| {
        let mut s = String::from(HEAD);
        s.push_str("proc p(x: Ball) {\n");
        for _ in 0..n {
            s.push_str("  n = x.hp\n  n = x.mate?.hp ?? 0\n");
        }
        s.push_str("}\n");
        s
    };
    let mut results = Vec::new();
    for (what, mk) in [
        ("one item", &one_item as &dyn Fn(usize) -> String),
        ("many items", &many_items),
        ("control: locals, no fresh binder", &control_locals),
        ("control: no error", &control_clean),
    ] {
        let (a, ca) = time_check(&mk(250));
        let (b, cb) = time_check(&mk(1000));
        eprintln!("{what}: 250 {a:?} ({ca}), 1000 {b:?} ({cb})");
        results.push((what, a, b));
    }
    for (what, a, b) in results {
        let a = a.max(std::time::Duration::from_millis(2));
        assert!(
            b.as_secs_f64() <= a.as_secs_f64() * 4.0 * 2.0,
            "{what}: {a:?} then {b:?}"
        );
    }
}
