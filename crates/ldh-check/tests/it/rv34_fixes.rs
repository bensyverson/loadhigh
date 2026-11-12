//! Leaf `saTHJQ`: review rv34's findings, beyond its probes
//! (rv34_probes.rs): the suspected items it listed (a remedy that casts a
//! nested operand's leaves, `, or use px` on a `vel2`, the px-to-fx clamp)
//! and the shapes each fix must leave as they were.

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
var t: u32 = 0
var f: fx = 0
var p: px = 0
var pos: v2 = (0, 0)
var vel: vel2 = (0, 0)
";

fn in_proc(body: &str) -> String {
    format!("{DECLS}proc go() {{\n{body}}}\n")
}

fn codes(body: &str) -> Vec<&'static str> {
    checked(&in_proc(body))
        .iter()
        .map(|d| d.code.name())
        .collect()
}

/// The one diagnostic of `body`'s remedy.
fn remedy(body: &str) -> String {
    let d = checked(&in_proc(body));
    assert_eq!(d.len(), 1, "{body}: {d:?}");
    d[0].remedy.clone().unwrap_or_default()
}

// ---- S1: a lossless remedy casts a nested operand's leaves ----------------

#[test]
fn a_lossless_remedy_casts_the_leaves_of_a_nested_operand() {
    // `((n * 2) as u16)` keeps the u8 product, which stops for n >= 128.
    assert_eq!(remedy("  let a = w - n * 2\n"), "write w - (n as u16) * 2");
    assert_eq!(
        remedy("  let a = n * m + w\n"),
        "write (n as u16) * (m as u16) + w"
    );
    assert_eq!(
        remedy("  let a = (n + m) + w\n"),
        "write ((n as u16) + (m as u16)) + w"
    );
    assert_eq!(remedy("  let a = p + n * 2\n"), "write p + (n as px) * 2");
}

#[test]
fn a_wrap_a_saturation_a_complement_or_a_shift_is_cast_whole() {
    // Casting their leaves would change the value: `n +% 1` wraps at 255.
    assert_eq!(
        remedy("  let a = w + (n +% 1)\n"),
        "write w + ((n +% 1) as u16)"
    );
    assert_eq!(
        remedy("  let a = w + (n +| 1)\n"),
        "write w + ((n +| 1) as u16)"
    );
    assert_eq!(remedy("  let a = w + ~n\n"), "write w + ((~n) as u16)");
    assert_eq!(
        remedy("  let a = w + (n << 1)\n"),
        "write w + ((n << 1) as u16)"
    );
}

#[test]
fn a_lossy_remedy_still_casts_the_operand_whole() {
    assert_eq!(
        remedy("  let a = s - t * 2\n"),
        "write (s as i32) - ((t * 2) as i32) (interpreter-checked)"
    );
}

// ---- S3: `, or use px` beside a vel2; the px-to-fx clamp ------------------

#[test]
fn a_vel2_scaled_by_a_wide_integer_does_not_offer_px() {
    let r = remedy("  let a = vel * w\n");
    assert_eq!(r, "write vel * (w as fx) (interpreter-checked)");
}

#[test]
fn the_px_to_fx_clamp_keeps_all_of_fx() {
    let r = remedy("  let a: fx = p\n");
    assert!(r.contains("clamp(p, -128, 127.99609375)"), "{r}");
    // Followed, it checks clean.
    assert_eq!(
        codes("  let a: fx = clamp(p, -128, 127.99609375) as fx\n"),
        Vec::<&str>::new()
    );
}

// ---- What the fixes leave as it was ----------------------------------------

#[test]
fn a_complement_beside_a_compound_place_still_flips_within_it() {
    assert_eq!(codes("  n &= ~1\n"), Vec::<&str>::new());
}

#[test]
fn a_compound_literal_the_place_holds_is_clean() {
    for body in [
        "  n += 255\n",
        "  s -= -128\n",
        "  w += 65535\n",
        "  n -|= 1\n",
        "  f += 1\n",
        "  p += 300\n",
    ] {
        assert_eq!(codes(body), Vec::<&str>::new(), "{body}");
    }
}

#[test]
fn a_compound_literal_beside_fixed_point_is_held_to_it() {
    assert_eq!(codes("  f += 200\n"), ["D-LITERAL-RANGE"]);
}

#[test]
fn a_literal_local_stepped_by_a_wrong_type_is_still_refused() {
    assert_eq!(codes("  var k = 0\n  k += 0.5\n"), ["D-MIXED-TYPES"]);
    assert_eq!(codes("  var k = 0\n  k += w\n"), ["D-MIXED-TYPES"]);
}

#[test]
fn a_literal_local_stepped_within_its_type_keeps_it() {
    let src = "  var k = 0\n  k += 1\n  k -= 1\n  let b: u8 = k\n";
    assert_eq!(codes(src), Vec::<&str>::new());
    let src = "  var k = 0\n  k -= 1\n  let b: i16 = k\n";
    assert_eq!(codes(src), Vec::<&str>::new());
}

#[test]
fn a_vector_with_a_scalar_is_a_type_mismatch() {
    for body in [
        "  let a = pos + n\n",
        "  let a = 3 + pos\n",
        "  pos += n\n",
        "  pos -= f\n",
        "  let a = pos == n\n",
        "  let a = pos * pos\n",
    ] {
        assert_eq!(codes(body), ["D-TYPE-MISMATCH"], "{body}");
    }
    // What stays legal.
    for body in [
        "  let a = pos + vel\n",
        "  let a = pos * 2\n",
        "  let a = 2 * vel\n",
        "  let a = pos / f\n",
        "  pos += (1, 2)\n",
        "  pos *= 2\n",
        "  let a = pos == (0, 0)\n",
    ] {
        assert_eq!(codes(body), Vec::<&str>::new(), "{body}");
    }
}
