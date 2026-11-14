//! Compound assignment's widening (rulings ▸ Sixty-fourth round 1; 04 §6
//! ▸ compound assignment, Revision 107): in `x op= y` a narrower integer
//! `y` widens to `x`'s integer type when that type holds all of `y`'s
//! values, as a plain store does (Fifty-ninth round 1), under every
//! compound operator whose integer row is one type in and out. A shift's
//! count was never converted; other mixed widths stay refused.

use super::core_elab_stmts::{refused, typed};

/// Declarations past core_elab_stmts.rs's DECLS (`x: u8`, `w: u16`,
/// `f: fx`).
const MORE: &str = "var s: i8 = 0\nvar si: i16 = 0\nvar t: u32 = 0\nvar p: v2 = (0, 0)\n";

fn stmt(s: &str) -> String {
    format!("{MORE}proc go() {{\n  {s}\n}}")
}

#[track_caller]
fn has(t: &str, want: &str) {
    assert!(t.contains(want), "wanted {want} in:\n{t}");
}

#[test]
fn a_narrower_unsigned_value_widens_under_plus_and_minus() {
    has(&typed(&stmt("w += x")), "w = (w + widen<u16>(x) : u16)");
    has(&typed(&stmt("w -= x")), "w = (w - widen<u16>(x) : u16)");
    has(&typed(&stmt("t += w")), "t = (t + widen<u32>(w) : u32)");
}

#[test]
fn a_value_of_either_signedness_widens_into_a_type_holding_it() {
    // u8 into i16, i8 into i16 (rulings ▸ Fifty-ninth round 1).
    has(&typed(&stmt("si += x")), "si = (si + widen<i16>(x) : i16)");
    has(&typed(&stmt("si -= s")), "si = (si - widen<i16>(s) : i16)");
}

#[test]
fn every_one_type_compound_operator_widens_alike() {
    for op in ["*", "/", "%", "&", "|", "^", "+|", "-|", "+%", "-%", "*%"] {
        has(
            &typed(&stmt(&format!("w {op}= x"))),
            &format!("w = (w {op} widen<u16>(x) : u16)"),
        );
    }
}

#[test]
fn the_events_payload_widens_into_a_u16_score() {
    // crates/ldh-help/text/topics/events.md: a u8 payload into a u16.
    let t = typed(
        "var score: u16 = 0\nevent Scored(points: u8)\nscene Play {\n  on Scored(points) { score += points }\n  emit Scored(10)\n  wait 1\n}\nstart Play",
    );
    has(&t, "widen<u16>(points)");
}

#[test]
fn a_value_the_place_cannot_hold_stays_refused() {
    // Wider than the place, and a signed value into an unsigned place.
    let wider = refused(&stmt("x += w"));
    assert!(wider.starts_with("D-MIXED-TYPES"), "{wider}");
    let signed = refused(&stmt("w += s"));
    assert!(signed.starts_with("D-MIXED-TYPES"), "{signed}");
}

#[test]
fn an_integer_never_widens_into_fixed_point() {
    // rulings ▸ Fifty-ninth round 2.
    let d = refused(&stmt("f += x"));
    assert!(d.starts_with("D-MIXED-TYPES"), "{d}");
    let d = refused(&stmt("p.x += s"));
    assert!(d.starts_with("D-MIXED-TYPES"), "{d}");
}

#[test]
fn a_plain_operator_still_mixes_nothing() {
    // Only the compound's own operator widens; `w + x` written out, and an
    // operator inside the right side, stay D-MIXED-TYPES.
    let d = refused(&stmt("w = w + x"));
    assert!(d.starts_with("D-MIXED-TYPES"), "{d}");
    let d = refused(&stmt("w += x + w"));
    assert!(d.starts_with("D-MIXED-TYPES"), "{d}");
}

#[test]
fn a_shift_count_is_not_converted() {
    // A shift's count is any unsigned integer and was never converted.
    let t = typed(&stmt("w <<= x"));
    has(&t, "w = (w << x");
    assert!(!t.contains("widen<u16>(x)"), "{t}");
}
