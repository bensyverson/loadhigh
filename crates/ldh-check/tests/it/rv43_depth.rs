//! Review rv43's stack-depth probes of the Core desugarer and resolver
//! on long inputs, against today's checker (moved out of rv43_probes.rs
//! for length; green when written).

use ldh_check::core_lang::debug::resolved;

fn chain(n: usize, sep: &str) -> String {
    let mut s = String::from("a");
    for _ in 0..n {
        s.push_str(sep);
        s.push('a');
    }
    s
}

/// Today's checker types a long left-assoc chain by a loop; the Core holds
/// it as one Box per link, and dropping a Box<Expr> recurses per link.
#[test]
fn rv43_a_very_long_left_chain_survives_today_and_in_core() {
    let n = 100_000usize;
    let src = format!(
        "var a: u8 = 1\nproc f() {{\n  let x = {}\n}}\n",
        chain(n, " + ")
    );
    let parses = [ldh_syntax::check("t.ldh", &src)];
    let _ = ldh_check::check(&parses);
    eprintln!("today survives {n}");
    let _ = resolved(&parses);
    eprintln!("core survives {n}");
}

/// The deepest block nesting holding the deepest call nesting the parser
/// accepts together.
#[test]
fn rv43_deep_calls_inside_deep_blocks_survive_in_core() {
    let mk = |b: usize, c: usize| {
        format!(
            "fn g(x: u8) -> u8 {{ return x }}\nvar a: u8 = 1\nproc f() {{\n{}a = {}a{}\n{}}}\n",
            "if true {\n".repeat(b),
            "g(".repeat(c),
            ")".repeat(c),
            "}\n".repeat(b)
        )
    };
    let ok = |b, c| ldh_syntax::check("t.ldh", &mk(b, c)).errors().is_empty();
    let mut b = 1;
    while ok(b + 1, 1) && b < 1000 {
        b += 1;
    }
    let mut c = 1;
    while ok(b, c + 1) && c < 3000 {
        c += 1;
    }
    eprintln!("blocks {b}, calls {c}");
    let parses = [ldh_syntax::check("t.ldh", &mk(b, c))];
    let _ = ldh_check::check(&parses);
    eprintln!("today survives");
    let _ = resolved(&parses);
    eprintln!("core survives");
}

/// Deeply nested blocks: today's checker against the desugarer and resolver.
#[test]
fn rv43_deeply_nested_blocks_survive_today_and_in_core() {
    for (open, close) in [
        ("if true {\n", "}\n"),
        ("while true max 3 {\n", "}\n"),
        ("guard true else {\n", "return\n}\n"),
    ] {
        let mk = |n: usize| {
            format!(
                "proc f() {{\n{}let x = 1\n{}}}\n",
                open.repeat(n),
                close.repeat(n)
            )
        };
        // The deepest nesting the parser accepts.
        let (mut lo, mut hi) = (1usize, 1000usize);
        while lo + 1 < hi {
            let mid = (lo + hi) / 2;
            if ldh_syntax::check("t.ldh", &mk(mid)).errors().is_empty() {
                lo = mid;
            } else {
                hi = mid;
            }
        }
        {
            let n = lo;
            let src = mk(n);
            let parses = [ldh_syntax::check("t.ldh", &src)];
            let _ = ldh_check::check(&parses);
            eprintln!("{open:?} {n}: today survives");
            let _ = resolved(&parses);
            eprintln!("{open:?} {n}: core survives");
        }
    }
}
