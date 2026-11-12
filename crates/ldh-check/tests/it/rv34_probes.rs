//! Review rv34's probes of the hard line in ldh-check (commits 2d6f7ee,
//! a1a85d5 and 9598e47): D-MIXED-TYPES and its remedies, comparisons by
//! value, one-type built-ins, compound assignment, literal locals and the
//! untyped top-level `let`.

use ldh_diag::Diagnostic;

fn checked(src: &str) -> Vec<Diagnostic> {
    let p = ldh_syntax::check("t.ldh", src);
    assert!(p.errors().is_empty(), "{src}\n{:?}", p.errors());
    ldh_check::check(&[p]).diagnostics
}

const DECLS: &str = "var n: u8 = 0
var m: u8 = 0
var w: u16 = 0
var s: i8 = 0
var h: i16 = 0
var t: u32 = 0
var big: i32 = 0
var f: fx = 0
var p: px = 0
var pos: v2 = (0, 0)
var vel: vel2 = (0, 0)
var d: Dir = .up
";

fn in_proc(body: &str) -> String {
    format!("{DECLS}proc go() {{\n{body}}}\n")
}

fn all(body: &str) -> Vec<String> {
    checked(&in_proc(body))
        .iter()
        .map(|d| {
            format!(
                "{}: {} | {}",
                d.code.name(),
                d.message,
                d.remedy.clone().unwrap_or_default()
            )
        })
        .collect()
}

/// The one diagnostic of `body`'s remedy.
fn remedy(body: &str) -> String {
    let d = checked(&in_proc(body));
    assert_eq!(d.len(), 1, "{body}: {d:?}");
    d[0].remedy.clone().unwrap_or_default()
}

/// `body` with its one D-MIXED-TYPES's `expr` replaced by the remedy's
/// expression (its `write ` and trailing notes dropped), and that body's
/// diagnostics.
fn followed(body: &str, expr: &str) -> (String, Vec<String>) {
    let r = remedy(body);
    let fix = r
        .strip_prefix("write ")
        .unwrap_or(&r)
        .trim_end_matches(", or use px")
        .trim_end_matches(" (interpreter-checked)");
    assert!(body.contains(expr), "{body} has no {expr}");
    let new = body.replacen(expr, fix, 1);
    let diags = all(&new);
    (new, diags)
}

fn codes(body: &str) -> Vec<&'static str> {
    checked(&in_proc(body))
        .iter()
        .map(|d| d.code.name())
        .collect()
}

// ---- F1: a compound assignment written without spaces mangles the remedy --

#[test]
#[ignore = "rv34 F1: x op= e written without spaces gives a remedy that repeats the operand and does not parse"]
fn f1_compound_remedy_without_spaces() {
    assert_eq!(remedy("  w+=n\n"), "write w += n as u16");
    assert_eq!(
        remedy("  n-=w\n"),
        "write n -= w as u8 (interpreter-checked)"
    );
    assert_eq!(
        remedy("  f+=p\n"),
        "write f += p as fx (interpreter-checked)"
    );
}

// ---- F2: the second wording's remedy casts only the last operand ----------

#[test]
#[ignore = "rv34 F2: `f += p + p` gets `write f += p + p as fx`, which casts only the last p and draws the same error"]
fn f2_compound_place_type_remedy_is_unparenthesized() {
    for body in ["  f += p + p\n", "  f += p * 2\n", "  vel.x += pos.x - p\n"] {
        let expr = body.trim();
        let (new, diags) = followed(body, expr);
        assert_eq!(diags, Vec::<String>::new(), "{body} followed: {new}");
    }
}

// ---- F3: a compound assignment's literal is never held to the place --------

#[test]
#[ignore = "rv34 F3: x op= literal accepts a literal x's type cannot hold, where x = x op literal is D-LITERAL-RANGE"]
fn f3_compound_literal_out_of_range_is_accepted() {
    // The plain form is refused, as 04 §6's literal row says.
    assert_eq!(codes("  n = n + 300\n"), ["D-LITERAL-RANGE"]);
    let mut silent = Vec::new();
    for body in [
        "  n += 300\n",
        "  n += 256\n",
        "  n -= -1\n",
        "  n *= 300\n",
        "  s += 200\n",
        "  w += 70000\n",
        "  n +%= 300\n",
        "  n -|= 300\n",
        "  n &= 0x1FF\n",
    ] {
        if !codes(body).contains(&"D-LITERAL-RANGE") {
            silent.push(body.trim());
        }
    }
    assert_eq!(silent, Vec::<&str>::new());
}

#[test]
#[ignore = "rv34 F3: a literal-only local stepped by k += 300 stays u8, where k = k + 300 makes it u16"]
fn f3_compound_step_types_a_literal_local_as_the_plain_step_does() {
    let plain = codes("  var k = 0\n  k = k + 300\n  let b: u8 = k\n");
    assert_eq!(plain, ["D-NARROWING"]);
    let compound = codes("  var k = 0\n  k += 300\n  let b: u8 = k\n");
    assert_eq!(compound, plain);
}

// ---- F4: min/max/clamp's remedy fixes two arguments of three --------------

#[test]
#[ignore = "rv34 F4: max(n, s, w) gets write max((n as i16), (s as i16), w), which mixes i16 with u16"]
fn f4_one_type_remedy_covers_every_argument() {
    let (new, diags) = followed("  let a = max(n, s, w)\n", "max(n, s, w)");
    assert_eq!(diags, Vec::<String>::new(), "followed: {new}");
    let (new, diags) = followed("  let a = min(w, n, s)\n", "min(w, n, s)");
    assert_eq!(diags, Vec::<String>::new(), "followed: {new}");
}

// ---- F5: a vector with a scalar under + - == is untyped and silent ---------

#[test]
#[ignore = "rv34 F5 (older than the hard line): pos + n, pos + 3, pos -= f, pos == n check clean and type Unknown"]
fn f5_vector_with_scalar_under_plus_is_accepted() {
    let mut silent = Vec::new();
    for body in [
        "  let a: u8 = pos + n\n",
        "  let a = pos + 3\n",
        "  let a = vel - f\n",
        "  pos += n\n",
        "  pos -= f\n",
        "  let a = pos == n\n",
        "  let a = d * d\n",
    ] {
        if codes(body).is_empty() {
            silent.push(body.trim());
        }
    }
    assert_eq!(silent, Vec::<&str>::new());
}

// ---- F6: a literal beside fixed point that the type cannot hold ------------

#[test]
#[ignore = "rv34 F6 (older than the hard line): f + 200 checks clean though 200 does not fit fx, where f < 200 is D-LITERAL-RANGE"]
fn f6_literal_beside_fixed_point_out_of_range() {
    assert_eq!(codes("  let a = f < 200\n"), ["D-LITERAL-RANGE"]);
    for body in [
        "  let a = f + 200\n",
        "  let a = f * 1000\n",
        "  let a = p + 40000\n",
    ] {
        assert_eq!(codes(body), ["D-LITERAL-RANGE"], "{body}");
    }
}

// ---- F7: D-LITERAL-RANGE on an integer suggests px -------------------------

#[test]
#[ignore = "rv34 F7 (older than the hard line, reached by more sites now): an integer D-LITERAL-RANGE's remedy says use px"]
fn f7_integer_literal_range_remedy_names_px() {
    for body in [
        "  let a: u8 = 255 + 1\n",
        "  let a = n < 256\n",
        "  let a = t == -1\n",
    ] {
        let r = remedy(body);
        assert!(!r.contains("px"), "{body}: {r}");
    }
}

// ---- Sound: shapes that must stay as they are ------------------------------

#[test]
fn sound_remedies_followed_check_clean() {
    for (body, expr) in [
        ("  let a = n + w\n", "n + w"),
        ("  let a = n + s\n", "n + s"),
        ("  let a = w + s\n", "w + s"),
        ("  let a = t - h\n", "t - h"),
        ("  let a = big + t\n", "big + t"),
        ("  let a = n + f\n", "n + f"),
        ("  let a = h + p\n", "h + p"),
        ("  let a = n + 0.5\n", "n + 0.5"),
        ("  let a = n < f\n", "n < f"),
        ("  let a = d * n\n", "d * n"),
        ("  let a = h * d\n", "h * d"),
        ("  let a = vel * n\n", "vel * n"),
        ("  let a = n * vel\n", "n * vel"),
        ("  let a = pos * n\n", "pos * n"),
        ("  let a = min(n, w)\n", "min(n, w)"),
        ("  let a = clamp(w, n, 300)\n", "clamp(w, n, 300)"),
        ("  let a = n * m + w\n", "n * m + w"),
        ("  let a = (n) + w\n", "(n) + w"),
        ("  let a = n & s\n", "n & s"),
        ("  let a = n -% w\n", "n -% w"),
        ("  let a = n +| w\n", "n +| w"),
        ("  let a = abs(s) + n\n", "abs(s) + n"),
        ("  let a = sign(h) * 0.5\n", "sign(h) * 0.5"),
        ("  let a = p + n * 2\n", "p + n * 2"),
        ("  for i in n..=s {\n  }\n", "n..=s"),
        ("  w += n\n", "w += n"),
        ("  n -= w\n", "n -= w"),
        ("  pos.x += s\n", "pos.x += s"),
        ("  vel *= n\n", "vel *= n"),
        ("  n +%= w\n", "n +%= w"),
        ("  f += p\n", "f += p"),
    ] {
        let (new, diags) = followed(body, expr);
        assert_eq!(diags, Vec::<String>::new(), "{body} followed: {new}");
    }
}

#[test]
fn sound_comparisons_of_two_integer_types_are_clean() {
    for body in [
        "  let a = n < s\n",
        "  let a = n == w\n",
        "  let a = big < t\n",
        "  let a = s >= w\n",
    ] {
        assert_eq!(codes(body), Vec::<&str>::new(), "{body}");
    }
}
