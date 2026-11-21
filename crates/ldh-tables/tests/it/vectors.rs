//! fixtures/traces/numeric/vectors.jsonl, the S2 numeric torture test: every
//! vector's value comes out of ldh-tables, and its bytes are the value's
//! little-endian bytes as `rom/num` wrote them (fixtures/README.md ▸
//! traces/numeric). The `op` names are S2's retired `num.py`'s; `dispatch`
//! maps each to the primitive it exercises, as `num.expect` does. The
//! vectors are the hard line's (rulings ▸ Fifty-second round 1 to 4), so the
//! arithmetic goes through [`ldh_tables::one_type`].

use std::path::Path;

use ldh_tables::one_type::{self, WrapOp};
use ldh_tables::{
    ArithError, BinOp, RandStream, SIN, SatOp, Scalar, Value, aim, ceil, convert, fixed_literal,
    floor, round, shr,
};
use serde_json::Value as Json;

fn vectors() -> Vec<Json> {
    let path =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/traces/numeric/vectors.jsonl");
    std::fs::read_to_string(&path)
        .unwrap_or_else(|e| panic!("{}: {e}", path.display()))
        .lines()
        .map(|l| serde_json::from_str(l).expect("a JSON vector"))
        .collect()
}

fn int(v: &Json, key: &str) -> i64 {
    v[key].as_i64().unwrap_or_else(|| panic!("{key} in {v}"))
}

fn scalar(v: &Json, key: &str) -> Scalar {
    let name = v[key].as_str().unwrap_or_else(|| panic!("{key} in {v}"));
    name.parse()
        .unwrap_or_else(|_| panic!("{name} is a scalar type"))
}

fn want(v: &Json) -> Vec<u8> {
    v["want"]
        .as_array()
        .expect("want")
        .iter()
        .map(|b| u8::try_from(b.as_u64().expect("a byte")).expect("a byte"))
        .collect()
}

/// The low `n` bytes of `raw`, little-endian, as the ROM's output buffer
/// holds a value wider or narrower than its type.
fn le(raw: i64, n: usize) -> Vec<u8> {
    (0..n).map(|i| (raw >> (8 * i)) as u8).collect()
}

/// The value's own bytes at its type's width, then the ROM's sign or zero
/// extension to `want`'s length.
fn assert_bytes(value: Value, want: &[u8], what: &str) {
    let own = value.ty().to_le_bytes(value.raw());
    assert_eq!(own.len(), value.ty().bytes(), "{what}: width");
    assert_eq!(&want[..own.len()], own.as_slice(), "{what}: own bytes");
    assert_eq!(le(value.raw(), want.len()), want, "{what}: extended bytes");
}

fn binary(op: &str) -> Option<BinOp> {
    Some(match op {
        "+" => BinOp::Add,
        "-" => BinOp::Sub,
        "*i" | "*f" | "mul8" | "fxmul16" => BinOp::Mul,
        "/i" | "/f" | "div16s" => BinOp::Div,
        "%" | "mod16s" => BinOp::Rem,
        "<" => BinOp::Lt,
        "==" => BinOp::Eq,
        _ => return None,
    })
}

/// The wrapping operator whose value a plain `+`, `-` or `*` reports when
/// it overflows.
fn wrapping_of(op: BinOp) -> Option<WrapOp> {
    Some(match op {
        BinOp::Add => WrapOp::Add,
        BinOp::Sub => WrapOp::Sub,
        BinOp::Mul => WrapOp::Mul,
        _ => return None,
    })
}

/// The operands of a binary vector: the ROM routines named for a type run
/// in that type (mul8 on u8, fxmul16 on fx, div16s and mod16s on i16).
fn operands(v: &Json) -> (Value, Value) {
    let ty = |key| match v["op"].as_str().expect("op") {
        "mul8" => Scalar::U8,
        "fxmul16" => Scalar::Fx,
        "div16s" | "mod16s" => Scalar::I16,
        _ => scalar(v, key),
    };
    (
        Value::new(int(v, "a"), ty("ta")),
        Value::new(int(v, "b"), ty("tb")),
    )
}

/// The result of one arith vector, by the primitive `num.expect` names: a
/// value, or `Overflow` carrying the wrapped value the ROM wrote.
fn dispatch(v: &Json) -> Result<Value, ArithError> {
    let op = v["op"].as_str().expect("op");
    if let Some(bin) = binary(op) {
        let (a, b) = operands(v);
        if !bin.compares() {
            // A compound assignment is exactly `x = x op e`, so it runs in
            // the one type too, which is the vector's tc. (A comparison's
            // tc is the ROM's; two integer types compare in its 48 bits.)
            let tc = scalar(v, "tc");
            assert_eq!(one_type::common(bin, a.ty(), b.ty()), Ok(tc), "{v}");
        }
        return one_type::binop(bin, a, b);
    }
    let (tb, tc) = (scalar(v, "tb"), scalar(v, "tc"));
    let a = Value::new(int(v, "a"), scalar(v, "ta"));
    let b = Value::new(int(v, "b"), tb);
    match op {
        "+|" => one_type::saturating(SatOp::Add, a, b),
        "-|" => one_type::saturating(SatOp::Sub, a, b),
        "max" => one_type::max(convert(a, tc), convert(b, tc)),
        "asint" | "cast" => Ok(convert(a, tb)),
        "neg" => one_type::neg(a),
        "shr" => Ok(shr(a, u32::try_from(b.raw()).expect("a shift count"))),
        "floor" => Ok(floor(a)),
        "ceil" => Ok(ceil(a)),
        "round" => Ok(round(a)),
        _ => panic!("unknown op {op}"),
    }
}

#[test]
fn every_arith_vector_is_reproduced_value_and_bytes() {
    let (mut seen, mut overflows) = (0, 0);
    for v in vectors().iter().filter(|v| v["kind"] == "arith") {
        let row = v["row"].as_str().expect("row");
        let op = v["op"].as_str().expect("op");
        seen += 1;
        if matches!(op, "div16s" | "mod16s") && int(v, "b") == 0 {
            // The ROM's divide-by-zero convention (all-ones, 0); the
            // interpreter stops with an error instead (04 ▸ 6, integer `/`).
            assert_eq!(dispatch(v), Err(ArithError::DivisionByZero), "{row}");
            let rom = if op == "div16s" { -1 } else { 0 };
            assert_eq!(int(v, "value"), rom, "{row}: the ROM's convention");
            continue;
        }
        let overflow = v["overflow"].as_bool().expect("overflow");
        let got = match dispatch(v) {
            Ok(got) => {
                assert!(!overflow, "{row}: the vector overflows");
                got
            }
            Err(ArithError::Overflow { wrapped }) => {
                assert!(overflow, "{row}: the vector fits");
                overflows += 1;
                wrapped
            }
            Err(e) => panic!("{row}: {e:?}"),
        };
        assert_eq!(got.ty(), scalar(v, "type"), "{row}: type");
        assert_eq!(got.raw(), int(v, "value"), "{row}: value");
        assert_bytes(got, &want(v), row);
        // `+%`, `-%` and `*%` give the value the ROM wrote, and never an
        // overflow.
        if let Some(w) = binary(op).and_then(wrapping_of) {
            let (a, b) = operands(v);
            assert_eq!(one_type::wrapping(w, a, b), Ok(got), "{row}: wrapping");
        }
    }
    assert_eq!(seen, 234, "every arith vector");
    assert_eq!(overflows, 99, "every overflowing vector");
}

/// `rom/num` builds the design's table, round(256·sin) (04 ▸ 6; ruling 30,
/// rulings ▸ Twenty-eighth round 7), so the sin and aim vectors prove `SIN`.
#[test]
fn every_sin_vector_is_reproduced_by_sin() {
    let table = SIN;
    let mut seen = 0;
    for v in vectors().iter().filter(|v| v["kind"] == "sin") {
        seen += 1;
        let t = u16::try_from(int(v, "t")).expect("t is u16");
        let p = u8::try_from(int(v, "period")).expect("period is u8");
        let index = ldh_tables::sin_index(t, p).expect("a nonzero period");
        let (s, c) = (table.sin(t, p).unwrap(), table.cos(t, p).unwrap());
        assert_eq!(i64::from(index), int(v, "index"), "{v}");
        assert_eq!(s.raw(), int(v, "sin"), "{v}");
        assert_eq!(c.raw(), int(v, "cos"), "{v}");
        let mut bytes = vec![index];
        bytes.extend(s.ty().to_le_bytes(s.raw()));
        bytes.extend(c.ty().to_le_bytes(c.raw()));
        assert_eq!(bytes, want(v), "{v}");
    }
    assert_eq!(seen, 15);
}

#[test]
fn every_aim_vector_is_reproduced_by_sin() {
    let table = SIN;
    let mut seen = 0;
    for v in vectors().iter().filter(|v| v["kind"] == "aim") {
        seen += 1;
        let speed_text = v["speed"].to_string();
        let speed = fixed_literal(&speed_text, Scalar::Fx).expect("an fx speed");
        let dx = i16::try_from(int(v, "dx")).unwrap();
        let dy = i16::try_from(int(v, "dy")).unwrap();
        let dirs = u16::try_from(int(v, "dirs")).unwrap();
        let got = aim(&table, dx, dy, Value::new(speed.raw, Scalar::Fx), dirs).expect("valid dirs");
        assert_eq!(i64::from(got.angle), int(v, "angle"), "{v}");
        assert_eq!(got.vx.raw(), int(v, "vx"), "{v}");
        assert_eq!(got.vy.raw(), int(v, "vy"), "{v}");
        let mut bytes = vec![got.angle];
        bytes.extend(got.vx.ty().to_le_bytes(got.vx.raw()));
        bytes.extend(got.vy.ty().to_le_bytes(got.vy.raw()));
        assert_eq!(bytes, want(v), "{v}");
    }
    assert_eq!(seen, 36);
}

#[test]
fn every_rand_vector_is_reproduced_in_stream_order() {
    // num.interp_vectors seeds stream 0 with 1 and stream 1 with 7.
    let mut streams = [RandStream::new(1).unwrap(), RandStream::new(7).unwrap()];
    let mut seen = 0;
    for v in vectors().iter().filter(|v| v["kind"] == "rand") {
        seen += 1;
        let s = &mut streams[usize::try_from(int(v, "stream")).unwrap()];
        let lo = i16::try_from(int(v, "lo")).unwrap();
        let hi = i16::try_from(int(v, "hi")).unwrap();
        let got = s.rand(lo, hi);
        assert_eq!(i64::from(got), int(v, "value"), "{v}");
        assert_eq!(i64::from(s.state()), int(v, "state"), "{v}");
        let mut bytes = got.to_le_bytes().to_vec();
        bytes.extend(s.state().to_le_bytes());
        assert_eq!(bytes, want(v), "{v}");
    }
    assert_eq!(seen, 36);
}

#[test]
fn every_literal_vector_is_reproduced_with_its_exactness() {
    let mut seen = 0;
    for v in vectors().iter().filter(|v| v["kind"] == "literal") {
        seen += 1;
        let text = v["text"].as_str().unwrap();
        let got = fixed_literal(text, Scalar::Fx).unwrap_or_else(|e| panic!("{text}: {e:?}"));
        assert_eq!(got.raw, int(v, "value"), "{text}");
        assert_eq!(Some(got.exact), v["exact"].as_bool(), "{text}");
        assert_eq!(Scalar::Fx.to_le_bytes(got.raw), want(v), "{text}");
    }
    assert_eq!(seen, 20);
}

/// The hard line refuses two different numeric types (but `fx` with `px`,
/// and integers compared): each pair is D-MIXED-TYPES, naming both.
#[test]
fn every_mixed_types_vector_is_refused_naming_both_types() {
    let mut seen = 0;
    for v in vectors().iter().filter(|v| v["kind"] == "mixed-types") {
        seen += 1;
        assert_eq!(v["code"], "D-MIXED-TYPES", "{v}");
        let op = binary(v["op"].as_str().expect("op")).expect("a binary op");
        let (a, b) = (scalar(v, "ta"), scalar(v, "tb"));
        let refused = ArithError::MixedTypes { a, b };
        assert_eq!(one_type::common(op, a, b), Err(refused), "{v}");
        let got = one_type::binop(op, Value::new(1, a), Value::new(1, b));
        assert_eq!(got, Err(refused), "{v}");
    }
    assert_eq!(seen, 23);
}
