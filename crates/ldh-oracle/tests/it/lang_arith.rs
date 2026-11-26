//! Leaf qwbBR9: fixed-point `*` and `/` (not only by a constant power of
//! two), `*`, `/` and `%` of `u32` and `i32`, a vector times or divided
//! by a scalar, and `wait n` of a computed count, on the ROM. Each
//! operator runs over boundary-value pairs of every type pair 04 §6 allows
//! (zero, one, -1, the type's minimum and maximum and their neighbors,
//! fractions near 0.5), one pair a tick, compared with the interpreter
//! (ldh-tables' rows) tick by tick. A pair the interpreter stops on (an
//! overflow of a checked operator, a division by zero) is left out of a
//! plain operator's table, so every tick compares; the wrapping `*%` takes
//! every pair.

use ldh_tables::one_type::{WrapOp, binop, wrapping};
use ldh_tables::{BinOp, Scalar, Value};

use crate::rv114_probes::{must_agree, ticks};

const FX: &[i64] = &[
    0, 1, -1, 3, 127, 128, -128, 129, 256, -256, 512, 32766, 32767, -32767, -32768,
];
const PX: &[i64] = &[
    0, 1, -1, 127, 128, -128, 129, 256, -256, 65536, -65536, 0x7F_FFFE, 0x7F_FFFF, -0x7F_FFFF,
    -0x80_0000,
];
const I32: &[i64] = &[
    0,
    1,
    -1,
    2,
    255,
    -256,
    65535,
    65536,
    12_345_678,
    -7,
    i32::MAX as i64 - 1,
    i32::MAX as i64,
    i32::MIN as i64 + 1,
    i32::MIN as i64,
];
const U32: &[i64] = &[
    0,
    1,
    2,
    3,
    255,
    256,
    65535,
    65536,
    12_345_678,
    0x8000_0000,
    0xFFFF_FFFE,
    0xFFFF_FFFF,
];

/// One operator's pairs: the table names, the pairs and the line computing
/// the pair at index `i`.
struct Row {
    name: &'static str,
    a: Scalar,
    b: Scalar,
    pairs: Vec<(i64, i64)>,
    line: &'static str,
}

/// Every pair of `xs` × `ys` (of types `a` and `b`) whose `op` the
/// interpreter computes without stopping.
fn pairs(xs: &[i64], a: Scalar, ys: &[i64], b: Scalar, op: Op) -> Vec<(i64, i64)> {
    let mut out = Vec::new();
    for &x in xs {
        for &y in ys {
            let (vx, vy) = (Value::new(x, a), Value::new(y, b));
            let ok = match op {
                Op::Plain(o) => binop(o, vx, vy).is_ok(),
                Op::Wrap(o) => wrapping(o, vx, vy).is_ok(),
            };
            if ok {
                out.push((vx.raw(), vy.raw()));
            }
        }
    }
    out
}

#[derive(Clone, Copy)]
enum Op {
    Plain(BinOp),
    Wrap(WrapOp),
}

/// A literal of `raw` in `t`: a fixed-point value's exact decimal.
fn lit(raw: i64, t: Scalar) -> String {
    if t.fixed() {
        let s = format!("{}", raw as f64 / 256.0);
        if s.contains('.') { s } else { format!("{s}.0") }
    } else {
        raw.to_string()
    }
}

/// A program running each row's pairs, one a tick: `A_name[i]`,
/// `B_name[i]` and the row's line, `i` the tick modulo the row's length.
fn program(game: &str, rows: &[Row], vars: &str) -> (String, u32) {
    let mut s = format!("game {game} {{ target: dmg, edition: 1 }}\n");
    for r in rows {
        let list = |v: Vec<String>| v.join(", ");
        let a = list(r.pairs.iter().map(|p| lit(p.0, r.a)).collect());
        let b = list(r.pairs.iter().map(|p| lit(p.1, r.b)).collect());
        let n = r.pairs.len();
        s += &format!("let A_{0}: {1}[{n}] = [{a}]\n", r.name, r.a.name());
        s += &format!("let B_{0}: {1}[{n}] = [{b}]\n", r.name, r.b.name());
    }
    s += "var t: u8 = 0\nvar i: u8 = 0\n";
    s += vars;
    s += "scene S {\n  every frame {\n";
    for r in rows {
        s += &format!("    i = t % {}\n    {}\n", r.pairs.len(), r.line);
    }
    s += "    t +%= 1\n  }\n}\nstart S\n";
    let longest = rows.iter().map(|r| r.pairs.len()).max().unwrap_or(1);
    (s, longest as u32)
}

fn agree(game: &str, rows: &[Row], vars: &str) {
    let (source, n) = program(game, rows, vars);
    assert!(n <= 256, "{game}: {n} pairs");
    must_agree(&game.to_lowercase(), &source, &ticks(n));
}

/// `fx` with `fx`: `*%` of every pair, `*` and `/` of every pair that does
/// not stop, and `*=` and `/=` in place.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_fx_products_and_quotients_agree_with_the_interpreter() {
    use Scalar::Fx;
    let rows = [
        Row {
            name: "w",
            a: Fx,
            b: Fx,
            pairs: pairs(FX, Fx, FX, Fx, Op::Wrap(WrapOp::Mul)),
            line: "w = A_w[i] *% B_w[i]",
        },
        Row {
            name: "m",
            a: Fx,
            b: Fx,
            pairs: pairs(FX, Fx, FX, Fx, Op::Plain(BinOp::Mul)),
            line: "m = A_m[i] * B_m[i]\n    mc = A_m[i]\n    mc *= B_m[i]",
        },
        Row {
            name: "d",
            a: Fx,
            b: Fx,
            pairs: pairs(FX, Fx, FX, Fx, Op::Plain(BinOp::Div)),
            line: "d = A_d[i] / B_d[i]\n    dc = A_d[i]\n    dc /= B_d[i]",
        },
    ];
    agree(
        "FxArith",
        &rows,
        "var w: fx = 0\nvar m: fx = 0\nvar mc: fx = 0\nvar d: fx = 0\nvar dc: fx = 0\n",
    );
}

/// `px` with `px`, and `fx` with `px` either way round (a `px`).
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_px_products_and_quotients_agree_with_the_interpreter() {
    use Scalar::{Fx, Px};
    let rows = [
        Row {
            name: "w",
            a: Px,
            b: Px,
            pairs: pairs(PX, Px, PX, Px, Op::Wrap(WrapOp::Mul)),
            line: "w = A_w[i] *% B_w[i]",
        },
        Row {
            name: "m",
            a: Px,
            b: Px,
            pairs: pairs(PX, Px, PX, Px, Op::Plain(BinOp::Mul)),
            line: "m = A_m[i] * B_m[i]",
        },
        Row {
            name: "d",
            a: Px,
            b: Px,
            pairs: pairs(PX, Px, PX, Px, Op::Plain(BinOp::Div)),
            line: "d = A_d[i] / B_d[i]",
        },
        Row {
            name: "fm",
            a: Fx,
            b: Px,
            pairs: pairs(&FX[..12], Fx, PX, Px, Op::Plain(BinOp::Mul)),
            line: "fm = A_fm[i] * B_fm[i]\n    mf = B_fm[i] *% A_fm[i]",
        },
        Row {
            name: "fd",
            a: Fx,
            b: Px,
            pairs: pairs(&FX[..12], Fx, PX, Px, Op::Plain(BinOp::Div)),
            line: "fd = A_fd[i] / B_fd[i]",
        },
        Row {
            name: "df",
            a: Px,
            b: Fx,
            pairs: pairs(PX, Px, &FX[..12], Fx, Op::Plain(BinOp::Div)),
            line: "df = A_df[i] / B_df[i]",
        },
    ];
    agree(
        "PxArith",
        &rows,
        "var w: px = 0\nvar m: px = 0\nvar d: px = 0\nvar fm: px = 0\nvar mf: px = 0\n\
         var fd: px = 0\nvar df: px = 0\n",
    );
}

/// `i32` and `u32`: `*%` of every pair, and `*`, `/` and `%` of every
/// pair that does not stop (`%` of the minimum by -1 is 0 and does not).
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_wide_integer_arithmetic_agrees_with_the_interpreter() {
    use Scalar::{I32, U32};
    let rows = [
        Row {
            name: "sw",
            a: I32,
            b: I32,
            pairs: pairs(self::I32, I32, self::I32, I32, Op::Wrap(WrapOp::Mul)),
            line: "sw = A_sw[i] *% B_sw[i]",
        },
        Row {
            name: "sm",
            a: I32,
            b: I32,
            pairs: pairs(self::I32, I32, self::I32, I32, Op::Plain(BinOp::Mul)),
            line: "sm = A_sm[i] * B_sm[i]",
        },
        Row {
            name: "sd",
            a: I32,
            b: I32,
            pairs: pairs(self::I32, I32, self::I32, I32, Op::Plain(BinOp::Div)),
            line: "sd = A_sd[i] / B_sd[i]",
        },
        Row {
            name: "sr",
            a: I32,
            b: I32,
            pairs: pairs(self::I32, I32, self::I32, I32, Op::Plain(BinOp::Rem)),
            line: "sr = A_sr[i] % B_sr[i]\n    src = A_sr[i]\n    src %= B_sr[i]",
        },
        Row {
            name: "uw",
            a: U32,
            b: U32,
            pairs: pairs(self::U32, U32, self::U32, U32, Op::Wrap(WrapOp::Mul)),
            line: "uw = A_uw[i] *% B_uw[i]",
        },
        Row {
            name: "ud",
            a: U32,
            b: U32,
            pairs: pairs(self::U32, U32, self::U32, U32, Op::Plain(BinOp::Div)),
            line: "ud = A_ud[i] / B_ud[i]\n    ur = A_ud[i] % B_ud[i]",
        },
    ];
    agree(
        "WideArith",
        &rows,
        "var sw: i32 = 0\nvar sm: i32 = 0\nvar sd: i32 = 0\nvar sr: i32 = 0\nvar src: i32 = 0\n\
         var uw: u32 = 0\nvar ud: u32 = 0\nvar ur: u32 = 0\n",
    );
}

/// A `v2` or `vel2` times a `px` or an `fx`, either side, `*%`, divided by
/// one, and in place (`*=`, `/=`, `*%=`); a `vel2` with a `px` is a `v2`.
const VECTORS: &str = r#"game VecScale { target: dmg, edition: 1 }
let SC: fx[8] = [0.5, -0.5, 1.0, -1.0, 0.49609375, 0.50390625, 2.0, -0.25]
let PP: px[8] = [0.5, -3.25, 100.0, -1.0, 0.00390625, -0.50390625, 7.0, 1.5]
var t: u8 = 0
var i: u8 = 0
var g: v2 = (100.5, -20.25)
var w: vel2 = (1.5, -0.25)
var a: v2 = (0, 0)
var b: v2 = (0, 0)
var c: vel2 = (0, 0)
var d: v2 = (0, 0)
var e: v2 = (0, 0)
var f: vel2 = (0, 0)
var h: v2 = (0, 0)
var k: v2 = (3, -4)
var m: vel2 = (2.0, -1.5)
var n: v2 = (0, 0)
scene S {
  every frame {
    i = t % 8
    a = g * PP[i]
    b = SC[i] * g
    c = w * SC[i]
    d = w * PP[i]
    e = g *% PP[i]
    f = w / SC[i]
    h = g / PP[i]
    n = PP[i] * w
    k = (3, -4)
    k *= SC[i]
    m = (2.0, -1.5)
    m /= SC[i]
    g *%= 1.0
    t +%= 1
  }
}
start S
"#;

#[test]
fn a_vector_times_or_divided_by_a_scalar_agrees_with_the_interpreter() {
    must_agree("vec-scale", VECTORS, &ticks(16));
}

/// `wait n` of a `u8` and a `u16` place, of an expression, and of a count
/// past 255, its high byte read: each script's steps land on the
/// interpreter's ticks.
const WAITS: &str = r#"game Waits { target: dmg, edition: 1 }
var n: u8 = 1
var w: u16 = 3
var k: u8 = 2
var a: u8 = 0
var b: u8 = 0
var c: u8 = 0
scene S {
  every frame {
    c +%= 1
  }
  loop {
    wait n
    a += 1
    n = n % 5 + 1
    wait w
    b += 1
    if w == 3 { w = 300 } else { w = 3 }
    wait k * 2 + 1
    k = k % 3 + 1
  }
}
start S
"#;

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_computed_waits_agree_with_the_interpreter_tick_for_tick() {
    must_agree("waits-computed", WAITS, &ticks(700));
}
