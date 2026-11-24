//! Review rv265's probes of commit 634102f1: `bag.reseed(n)`'s constant
//! zero (D-RNG-SEED-ZERO) and D-SHOW-BESIDE-DOUBLE.

const HEAD: &str = "rng bag seeded 7\nrng dice seeded 9\nvar w: u16 = 3\nvar n: u8 = 0\n";

fn codes_of(src: &str) -> Vec<String> {
    let p = ldh_syntax::check("t.ldh", src);
    assert!(p.errors().is_empty(), "{:?}\n{src}", p.errors());
    ldh_check::check(&[p])
        .diagnostics
        .iter()
        .map(|d| format!("{} {}:{}", d.code.name(), d.primary.line, d.primary.col))
        .collect()
}

fn codes(src: &str) -> Vec<String> {
    codes_of(&format!("{HEAD}{src}"))
}

fn scene(body: &str) -> String {
    format!("scene S {{\n{body}\n  loop {{ yield }}\n}}\nstart S\n")
}

/// Sound: the constant seeds of 0 the fold sees are D-RNG-SEED-ZERO.
#[test]
fn rv265_constant_seeds_of_zero_the_fold_sees() {
    for (pre, body) in [
        ("", "  bag.reseed(0x0)"),
        ("", "  bag.reseed(0 as u16)"),
        ("let Z: u8 = 0\n", "  bag.reseed(Z as u16)"),
        ("", "  bag.reseed(2 - 2)"),
        ("", "  bag.reseed(min(0, 5))"),
    ] {
        let got = codes(&format!("{pre}{}", scene(body)));
        assert_eq!(got.len(), 1, "{body}: {got:?}");
        assert!(got[0].starts_with("D-RNG-SEED-ZERO"), "{body}: {got:?}");
    }
}

const SHOW_HEAD: &str = "tiles ts (empty, wall)
map flip cell 8 ram double legend { '.': empty } \"\"\"
..
\"\"\"
map flat cell 8 legend { '.': empty } \"\"\"
..
\"\"\"
raster veil show {
  lines 0..144: false
}
var stage: u8 = 0
";

/// Sound: a map named directly, and an array literal with a typed or
/// constant index, are refused.
#[test]
fn rv265_show_beside_double_direct_paths() {
    for body in [
        "let A: map[2] = [flat, flip]\nscene Room {\n  map A[stage]\n  raster veil\n  wait 9\n}\nstart Room\n",
        "let A = [flat, flip]\nscene Room {\n  map A[0]\n  raster veil\n  wait 9\n}\nstart Room\n",
    ] {
        assert_eq!(show_codes(body).0, ["D-SHOW-BESIDE-DOUBLE"], "{body}");
    }
}

fn show_codes(body: &str) -> (Vec<String>, bool) {
    let src = format!("{SHOW_HEAD}{body}");
    let p = ldh_syntax::check("t.ldh", &src);
    assert!(p.errors().is_empty(), "{:?}", p.errors());
    let files = [p];
    let checked = ldh_check::check(&files);
    let codes = checked
        .diagnostics
        .iter()
        .map(|d| d.code.name().to_owned())
        .collect();
    (codes, checked.runnable().is_some())
}

/// F1: a scene's map reached through a top-level `let` that names the
/// double map (`let M = flip`, `map M`), through an array whose element
/// is such a `let`, or through a `let` alias of the array, shows a show
/// band beside a double map, and the checker accepts it and hands the
/// interpreter a typed AST.
#[test]
fn rv265_f1_show_beside_a_double_map_through_a_let() {
    for body in [
        "let M = flip\nscene Room {\n  map M\n  raster veil\n  wait 9\n}\nstart Room\n",
        "let A = [flat, flip]\nlet B = A\nscene Room {\n  map B[stage]\n  raster veil\n  wait 9\n}\nstart Room\n",
        "let M = flip\nlet A = [flat, M]\nscene Room {\n  map A[stage]\n  raster veil\n  wait 9\n}\nstart Room\n",
    ] {
        let (codes, runnable) = show_codes(body);
        assert_eq!(
            codes,
            ["D-SHOW-BESIDE-DOUBLE"],
            "{body} (runnable {runnable})"
        );
    }
}

/// F2: a seed that is constant arithmetic wrapping to 0 (`K +% 1`, `K` a
/// `let` of 65535) is no D-RNG-SEED-ZERO, while `K + 1` is: the fold
/// (constant_count.rs ▸ fold_int) has no row for `+%`, `-%` or `*%`. The
/// interpreter then stops with seed_zero where the ROM runs on at 0.
#[test]
fn rv265_f2_a_wrapping_constant_seed_of_zero() {
    for (pre, body) in [
        ("let K: u16 = 65535\n", "  bag.reseed(K +% 1)"),
        ("let K: u16 = 1\n", "  bag.reseed(K -% 1)"),
        ("let K: u16 = 256\n", "  bag.reseed(K *% 256)"),
    ] {
        let got = codes(&format!("{pre}{}", scene(body)));
        assert_eq!(got.len(), 1, "{body}: {got:?}");
        assert!(got[0].starts_with("D-RNG-SEED-ZERO"), "{body}: {got:?}");
    }
}

/// F1's other side: through the same lets, a scroll band beside a double
/// map and a show band beside a map that is not double stay accepted, and
/// a cycle of lets reaches no map and no hang.
#[test]
fn rv265_f1_lets_that_must_not_fire() {
    let scroll = "raster drift scroll.x {\n  lines 0..144: 0\n}\n";
    for body in [
        // a scroll band beside a double map, direct and through lets
        "let M = flip\nscene Room {\n  map M\n  raster drift\n  wait 9\n}\nstart Room\n",
        "let A = [flat, flip]\nlet B = A\nscene Room {\n  map B[stage]\n  raster drift\n  wait 9\n}\nstart Room\n",
        // a show band beside a map that is not double, through lets
        "let M = flat\nscene Room {\n  map M\n  raster veil\n  wait 9\n}\nstart Room\n",
        "let M = flat\nlet A = [flat, M]\nlet B = A\nscene Room {\n  map B[stage]\n  raster veil\n  wait 9\n}\nstart Room\n",
        // a let that names no map
        "let N = 3\nlet M = flat\nscene Room {\n  map M\n  raster veil\n  wait 9\n}\nstart Room\n",
    ] {
        let src = format!("{scroll}{body}");
        assert_eq!(show_codes(&src).0, Vec::<String>::new(), "{src}");
    }
}

/// F1: the lets are followed whatever their order or file, `let` chains
/// of any depth, parenthesized or indexed (`let M = A[0]`), and a cycle
/// of lets ends.
#[test]
fn rv265_f1_let_chains_in_any_shape() {
    for body in [
        "let B = M\nlet M = flip\nscene Room {\n  map B\n  raster veil\n  wait 9\n}\nstart Room\n",
        "let M = (flip)\nscene Room {\n  map M\n  raster veil\n  wait 9\n}\nstart Room\n",
        "let A = [flat, flip]\nlet M = A[1]\nscene Room {\n  map M\n  raster veil\n  wait 9\n}\nstart Room\n",
    ] {
        assert_eq!(show_codes(body).0, ["D-SHOW-BESIDE-DOUBLE"], "{body}");
    }
    // A cycle of lets: other diagnostics may name it, this rule never
    // fires on it and the check returns.
    let cyc =
        "let A = B\nlet B = A\nscene Room {\n  map A\n  raster veil\n  wait 9\n}\nstart Room\n";
    let (codes, _) = show_codes(cyc);
    assert!(
        !codes.iter().any(|c| c == "D-SHOW-BESIDE-DOUBLE"),
        "{codes:?}"
    );
}

/// The diagnostic names the double map reached through the lets.
#[test]
fn rv265_f1_the_diagnostic_names_the_map() {
    let src = format!(
        "{SHOW_HEAD}let M = flip\nscene Room {{\n  map M\n  raster veil\n  wait 9\n}}\nstart Room\n"
    );
    let p = ldh_syntax::check("t.ldh", &src);
    let files = [p];
    let checked = ldh_check::check(&files);
    let d = checked
        .diagnostics
        .iter()
        .find(|d| d.code.name() == "D-SHOW-BESIDE-DOUBLE")
        .expect("refused");
    assert!(format!("{d:?}").contains("flip"), "{d:?}");
}

fn code_names(src: &str) -> Vec<String> {
    codes_of(src)
        .into_iter()
        .map(|c| c.split(' ').next().unwrap_or("").to_owned())
        .collect()
}

/// F2: each wrapping operator folds in its operand type's width, signed
/// and unsigned, a seed of 0.
#[test]
fn rv265_f2_wrapping_seeds_of_zero_at_every_width() {
    for (pre, seed) in [
        ("let K: u8 = 255\n", "(K +% 1) as u16"),
        ("let K: u8 = 0\n", "(K -% 0) as u16"),
        ("let K: u8 = 16\n", "(K *% 16) as u16"),
        ("let K: i8 = 127\n", "(K +% 1 -% -128) as u16"),
        ("let K: i8 = -128\n", "(K -% 1 +% 1 -% -128) as u16"),
        ("let K: i8 = 64\n", "(K *% 2 +% -128) as u16"),
        ("let K: u16 = 65535\n", "K +% 1"),
        ("let K: u16 = 1\n", "K -% 1"),
        ("let K: u16 = 256\n", "K *% 256"),
        ("let K: i16 = 32767\n", "(K +% 1 -% -32768) as u16"),
        ("let K: i16 = -32768\n", "(K -% 1 -% 32767) as u16"),
        ("let K: i16 = 256\n", "(K *% 256) as u16"),
        ("let K: u32 = 4294967295\n", "(K +% 1) as u16"),
        ("let K: u32 = 65536\n", "(K *% 65536) as u16"),
        ("let K: u32 = 0\n", "(K -% 0) as u16"),
        // The fold nests, and takes literals and parentheses.
        ("let K: u16 = 65535\n", "(K +% 1) *% 3"),
        ("let K: u16 = 65535\n", "K +% K +% 2"),
        ("let K: u16 = 65535\n", "(K +% 1) +% (K -% 65535)"),
    ] {
        let body = format!("  bag.reseed({seed})");
        let got = code_names(&format!("{HEAD}{pre}{}", scene(&body)));
        assert_eq!(got, ["D-RNG-SEED-ZERO"], "{pre}{body}: {got:?}");
    }
}

/// F2's other side: a wrapping operation that lands on a nonzero value is
/// accepted at every width, and the plain operator's constant seed is
/// what it was (`K + 1` with `K = 65535` is no seed of 0: the sum is past
/// u16, not wrapped).
#[test]
fn rv265_f2_wrapping_seeds_that_are_not_zero() {
    for (pre, seed) in [
        ("let K: u8 = 255\n", "(K +% 2) as u16"),
        ("let K: i8 = 127\n", "(K +% 1 -% -128 +% 1) as u16"),
        ("let K: u16 = 65535\n", "K +% 2"),
        ("let K: u16 = 1\n", "K -% 2"),
        ("let K: u16 = 256\n", "K *% 255"),
        ("let K: i16 = 32767\n", "(K +% 1 -% -32768 +% 1) as u16"),
        ("let K: u32 = 4294967295\n", "(K +% 2) as u16"),
        ("let K: u32 = 65537\n", "(K *% 65536) as u16"),
        ("let K: u16 = 5\n", "K *% 7"),
    ] {
        let body = format!("  bag.reseed({seed})");
        let got = code_names(&format!("{HEAD}{pre}{}", scene(&body)));
        assert_eq!(got, Vec::<String>::new(), "{pre}{body}: {got:?}");
    }
}

/// The plain operators fold as before: a seed that is `K + 1` with `K =
/// 65535` is a seed of 0 as the target computes it (constant_count.rs ▸
/// wrapped_value wraps each operation in its type), and `K + 2` is not.
#[test]
fn rv265_f2_plain_operators_are_unchanged() {
    let zero = code_names(&format!(
        "{HEAD}let K: u16 = 65535\n{}",
        scene("  bag.reseed(K + 1)")
    ));
    assert_eq!(zero, ["D-RNG-SEED-ZERO"]);
    let fine = code_names(&format!(
        "{HEAD}let K: u16 = 65535\n{}",
        scene("  bag.reseed(K + 2)")
    ));
    assert_eq!(fine, Vec::<String>::new());
}

/// F2: the same fold makes a constant divisor of 0 behind `+%`, `-%` or
/// `*%` D-DIVIDE-BY-ZERO, in `/`, `%` and their compound forms, and
/// leaves a nonzero one alone.
#[test]
fn rv265_f2_wrapping_divisors_of_zero() {
    for (pre, expr) in [
        ("let K: u16 = 65535\n", "5 / (K +% 1)"),
        ("let K: u16 = 65535\n", "5 % (K +% 1)"),
        ("let K: u16 = 1\n", "w / (K -% 1)"),
        ("let K: u8 = 16\n", "w % ((K *% 16) as u16)"),
        ("let K: i8 = 127\n", "w / ((K +% 1 -% -128) as u16)"),
        ("let K: u32 = 4294967295\n", "w / ((K +% 1) as u16)"),
    ] {
        let body = format!("  n = ({expr}) as u8");
        let got = code_names(&format!("{HEAD}{pre}{}", scene(&body)));
        assert_eq!(got, ["D-DIVIDE-BY-ZERO"], "{pre}{body}: {got:?}");
    }
    for (pre, expr) in [
        ("let K: u16 = 65535\n", "5 / (K +% 2)"),
        ("let K: u16 = 65535\n", "5 / (K -% 1)"),
        ("let K: u8 = 16\n", "w % ((K *% 17) as u16)"),
    ] {
        let body = format!("  n = ({expr}) as u8");
        let got = code_names(&format!("{HEAD}{pre}{}", scene(&body)));
        assert_eq!(got, Vec::<String>::new(), "{pre}{body}: {got:?}");
    }
}

/// F2: the wait count's zero rule reads the same fold, so `wait K +% 1`
/// with `K = 65535` is D-WAIT-ZERO.
#[test]
fn rv265_f2_a_wrapping_wait_count_of_zero() {
    let src = format!(
        "{HEAD}let K: u16 = 65535\nscene S {{\n  wait K +% 1\n  loop {{ yield }}\n}}\nstart S\n"
    );
    assert_eq!(code_names(&src), ["D-WAIT-ZERO"], "{src}");
}

/// F2, what the fold makes newly reachable: a wrapping count is a constant
/// where a constant count is read (a shift's count at or past the width is
/// D-LITERAL-RANGE; `x /= K +% 1` and `x %= K +% 1` divide by zero), and
/// a wrapped count in range stays accepted.
#[test]
fn rv265_f2_wrapping_constants_where_counts_are_read() {
    for (pre, body, want) in [
        (
            "let K: u8 = 0\n",
            "  n = n << (K +% 8)",
            &["D-LITERAL-RANGE"][..],
        ),
        ("let K: u8 = 0\n", "  n = n << (K +% 7)", &[]),
        (
            "let K: u8 = 255\n",
            "  n /= (K +% 1)",
            &["D-DIVIDE-BY-ZERO"],
        ),
        (
            "let K: u8 = 255\n",
            "  n %= (K +% 1)",
            &["D-DIVIDE-BY-ZERO"],
        ),
        ("let K: u8 = 255\n", "  n /= (K +% 2)", &[]),
    ] {
        let got = code_names(&format!("{HEAD}{pre}{}", scene(body)));
        assert_eq!(got, want, "{pre}{body}");
    }
}

/// A divisor the checker folds to 0 through plain operators is
/// D-DIVIDE-BY-ZERO too (08: "a divisor the checker folds to 0"), while a
/// divisor whose plain fold leaves its type has no value and stays
/// accepted as it was.
#[test]
fn rv265_f2_folded_divisors_through_plain_operators() {
    for (pre, expr, want) in [
        ("let Z: u16 = 0\n", "5 / (Z + 0)", &["D-DIVIDE-BY-ZERO"][..]),
        ("let Z: u16 = 0\n", "5 / (Z * 3)", &["D-DIVIDE-BY-ZERO"]),
        ("let Z: u16 = 3\n", "5 / (Z - 3)", &["D-DIVIDE-BY-ZERO"]),
        ("let K: u16 = 65535\n", "5 / (K + 1)", &[]),
        ("let Z: u16 = 3\n", "5 / (Z + 1)", &[]),
    ] {
        let body = format!("  n = ({expr}) as u8");
        let got = code_names(&format!("{HEAD}{pre}{}", scene(&body)));
        assert_eq!(got, want, "{pre}{body}");
    }
}
