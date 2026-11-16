//! The checker at the parser's limits: the deepest expressions the parser
//! accepts, and recovered trees deeper still, check without overflowing the
//! test harness's 2 MiB thread stack in a debug build. Each overflow aborts
//! the whole binary, so run a failing one alone with `--exact`. From the
//! independent review of part 1 (its probes, copied).

fn chain(n: usize, sep: &str) -> String {
    let mut s = String::from("a");
    for _ in 0..n {
        s.push_str(sep);
        s.push('a');
    }
    s
}

fn bin_src(n: usize) -> String {
    format!(
        "var a: u8 = 1\nproc f() {{\n  let x = {}\n}}\n",
        chain(n, " + ")
    )
}

/// Checks `src`, syntax errors and all.
fn check_any(src: &str) -> usize {
    let parses = [ldh_syntax::check("t.ldh", src)];
    ldh_check::check(&parses).diagnostics.len()
}

#[test]
fn the_largest_accepted_binary_chain_checks() {
    // Binary search for the largest chain that parses clean: a linear walk
    // from 300 parsed some 200 chains and took 1.5 s.
    let parses = |n: usize| ldh_syntax::check("t.ldh", &bin_src(n)).errors().is_empty();
    let (mut lo, mut hi) = (300, 5000);
    assert!(parses(lo) && !parses(hi));
    while hi - lo > 1 {
        let mid = (lo + hi) / 2;
        if parses(mid) { lo = mid } else { hi = mid }
    }
    check_any(&bin_src(lo));
}

#[test]
fn a_recovered_binary_chain_of_600_checks() {
    check_any(&bin_src(600));
}

#[test]
fn a_long_and_chain_checks() {
    for n in [450, 600, 10000] {
        let src = format!(
            "var a: bool = true\ntask f() {{\n  if {} {{ yield }}\n}}\n",
            chain(n, " && ")
        );
        check_any(&src);
    }
}

#[test]
fn long_unary_and_paren_chains_check() {
    for n in [250, 600, 10000] {
        let src = format!(
            "var a: i8 = 1\nproc f() {{\n  let x = {}a\n}}\n",
            "-".repeat(n)
        );
        check_any(&src);
        let src = format!(
            "var a: i8 = 1\nproc f() {{\n  let x = {}a{}\n}}\n",
            "(".repeat(n),
            ")".repeat(n)
        );
        check_any(&src);
    }
}

/// Right-nested shapes the loops do not flatten: nested calls, `(1 + (1 +
/// …))` and `a + (a + (…))`, accepted (250) and recovered (600, 10000).
#[test]
fn right_nested_calls_and_sums_check() {
    for n in [250, 600, 10000] {
        let (open, close) = ("g(".repeat(n), ")".repeat(n));
        check_any(&format!(
            "fn g(x: u8) -> u8 {{ return x }}\nvar a: u8 = 1\nproc f() {{\n  let x = {open}a{close}\n}}\n"
        ));
        for open in ["(1 + ", "a + ("] {
            let src = format!(
                "var a: u8 = 1\nproc f() {{\n  let x = {}a{}\n}}\n",
                open.repeat(n),
                ")".repeat(n)
            );
            check_any(&src);
        }
    }
}

/// `g(a == g(a == … a))`, `a` and g's result a union: a refused union
/// comparison in each of a chain of nested calls (review rv13 H1; it
/// overflowed at 150 levels while the union path typed the other side from
/// inside the frame that built the diagnostic's strings). Also with the
/// variant on the left, `g(.Idle == g(…) && k)`, which types the right
/// side first.
#[test]
fn nested_union_comparisons_in_calls_check() {
    for n in [250, 600, 10000] {
        for (open, close) in [("g(a == ", ")"), ("g(.Idle == ", ") && k")] {
            check_any(&format!(
                "union Act {{ Idle, Move(by: i8) }}\nfn g(x: bool) -> Act {{ return .Idle }}\nvar a: Act = Act.Idle\nvar k: bool = true\nproc f() {{\n  let x = {}a{}\n}}\n",
                open.repeat(n),
                close.repeat(n)
            ));
        }
    }
}

/// program.rs: `resolutions` holds what each name reference resolves to; a
/// callee is one, and the effect pass's call graph reads it.
#[test]
fn callee_names_are_resolved() {
    let src = "proc g() {\n  pos_x = 1\n}\nvar pos_x: u8 = 0\nfn h() -> u8 {\n  return 1\n}\nproc f() {\n  g()\n  let x = h()\n}\n";
    let parses = [ldh_syntax::check("t.ldh", src)];
    let checked = ldh_check::check(&parses);
    let at = |off: usize| {
        checked
            .program
            .resolutions
            .iter()
            .filter(|(k, _)| k.start == off)
            .map(|(_, r)| r.clone())
            .collect::<Vec<_>>()
    };
    let g = src.find("  g()").unwrap() + 2;
    let h = src.find("h()\n").unwrap();
    use ldh_check::{Def, Resolution};
    assert_eq!(at(g), vec![Resolution::Item(Def::Proc)]);
    assert_eq!(at(h), vec![Resolution::Item(Def::Fn)]);
}

/// The largest `n` for which `make(n)` parses with no error: the parser's
/// real limit for that shape, whatever its tree-depth limit is.
fn deepest_accepted(make: &dyn Fn(usize) -> String) -> usize {
    let ok = |n: usize| ldh_syntax::check("t.ldh", &make(n)).errors().is_empty();
    let (mut lo, mut hi) = (1, 2);
    while ok(hi) && hi < 2048 {
        (lo, hi) = (hi, hi * 2);
    }
    while hi - lo > 1 {
        let mid = (lo + hi) / 2;
        if ok(mid) {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    lo
}

/// The shapes the fixes of the review of part 1 made guard-tracking or
/// recursive (`while` guards, if-expression guards, nested sub-patterns),
/// at the parser's real maximum and past it.
#[test]
fn nested_whiles_if_values_and_sub_patterns_check() {
    let kind = "actor T 8x8 {\n  hp: u8 = 0\n}\n";
    // A proc, not a task: the across-a-wait walk of a task re-walks each
    // loop body, so nested loops cost 2^depth there (reported, not fixed
    // here).
    let whiles = |n: usize| {
        format!(
            "{kind}proc f() {{\n  {}T.hp = 1{}\n}}\n",
            "while T.alive max 2 { ".repeat(n),
            " }".repeat(n)
        )
    };
    let ifs = |n: usize| {
        format!(
            "{kind}proc f() {{\n  let x = {}T.hp{}\n}}\n",
            "if T.alive { ".repeat(n),
            " } else { 0 }".repeat(n)
        )
    };
    let subs = |n: usize| {
        format!(
            "union Out {{ Wrap(i: u8), Nothing }}\nfn f(o: Out) -> u8 {{\n  match o {{\n    .Wrap({}n{}) => {{ return 1 }}\n    .Nothing => {{ return 0 }}\n  }}\n  return 0\n}}\n",
            "(n, ".repeat(n),
            ")".repeat(n)
        )
    };
    let shapes: [&dyn Fn(usize) -> String; 3] = [&whiles, &ifs, &subs];
    for make in shapes {
        let n = deepest_accepted(make);
        assert!(n > 1, "the shape parses: {}", make(1));
        check_any(&make(n));
        check_any(&make(n + 50));
    }
}
