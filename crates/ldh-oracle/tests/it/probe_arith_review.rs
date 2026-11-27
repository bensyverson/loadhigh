//! Reviewer probes for commit 736f4e72 (reviewer-arith): boundaries the
//! leaf's own tests omit. Each compares the ROM with the interpreter.

use crate::rv114_probes::{must_agree, ticks};

fn consts(ty: &str, name: &str, vals: &[i64], factors: &[i64]) -> String {
    let table = vals
        .iter()
        .map(i64::to_string)
        .collect::<Vec<_>>()
        .join(", ");
    let n = vals.len();
    let mut vars = String::new();
    let mut body = String::new();
    for (i, k) in factors.iter().enumerate() {
        let id = format!("p{i}");
        vars += &format!("var r{id}: {ty} = 0\nvar l{id}: {ty} = 0\nvar c{id}: {ty} = 0\n");
        let kk = if *k < 0 {
            format!("({k})")
        } else {
            k.to_string()
        };
        body += &format!(
            "    r{id} = x *% {kk}\n    l{id} = {kk} *% x\n    c{id} = x\n    c{id} *%= {kk}\n"
        );
    }
    format!(
        r#"game {name} {{ target: dmg, edition: 1 }}
let VALS: {ty}[{n}] = [{table}]
var t: u8 = 0
var x: {ty} = 0
{vars}scene S {{
  every frame {{
    x = VALS[t % {n}]
{body}    t += 1
  }}
  loop {{ yield }}
}}
start S
"#
    )
}

#[test]
#[ignore = "pre-release: exhaustive arithmetic probes, each builds a ROM"]
fn prerelease_probe_i16_negative_and_big_factors() {
    let src = consts(
        "i16",
        "PI16",
        &[
            0, 1, -1, 2, -2, 255, 256, -256, 32767, -32768, 12345, -12345,
        ],
        &[
            -1, -2, -3, -128, -129, -256, -32768, 32767, 16384, 4, 8, 1, 0, 255,
        ],
    );
    must_agree("probe-i16-neg", &src, &ticks(14));
}

#[test]
#[ignore = "pre-release: exhaustive arithmetic probes, each builds a ROM"]
fn prerelease_probe_u16_boundary_factors() {
    let src = consts(
        "u16",
        "PU16",
        &[0, 1, 2, 255, 256, 257, 32767, 32768, 65535, 12345],
        &[
            2, 4, 128, 255, 256, 257, 511, 512, 32767, 32768, 32769, 65535, 65534, 49152, 3,
        ],
    );
    must_agree("probe-u16-bound", &src, &ticks(12));
}

#[test]
#[ignore = "pre-release: exhaustive arithmetic probes, each builds a ROM"]
fn prerelease_probe_i8_negative_factors() {
    let src = consts(
        "i8",
        "PI8",
        &[0, 1, -1, 2, -2, 63, -64, 127, -128, 100, -100],
        &[-1, -2, -3, -127, -128, 127, 64, 128 - 256, 2, 1, 0, 85],
    );
    must_agree("probe-i8-neg", &src, &ticks(13));
}

#[test]
#[ignore = "pre-release: exhaustive arithmetic probes, each builds a ROM"]
fn prerelease_probe_u8_boundary_factors() {
    let src = consts(
        "u8",
        "PU8",
        &[0, 1, 2, 127, 128, 129, 255, 85, 170],
        &[2, 4, 64, 128, 129, 192, 255, 254, 253, 127, 3, 1, 0],
    );
    must_agree("probe-u8-bound", &src, &ticks(11));
}

/// Scale and shift-by on places of every addressing mode (actor fields
/// through the base, a `for` item through the saved base, a hit's other).
const PLACES: &str = r#"game Places { target: dmg, edition: 1 }
var t: u8 = 0
var k: u8 = 0
var kw: u16 = 0
var sa: u16 = 0
var sb: u8 = 0
var sc: i16 = 0
var sd: i16 = 0
var se: u16 = 0
var sf: u16 = 0
let KS: u8[8] = [0, 1, 3, 7, 8, 9, 16, 200]
let KW: u16[8] = [0, 1, 15, 16, 17, 255, 256, 300]
actor K 8x8 {
  w: u16 = 3
  b: u8 = 5
  s: i16 = -5
  loop {
    w = w *% 35 +% 1
    b = b *% 141
    s = s *% (-3)
    w = w << k
    b = b >> k
    s = s >> kw
    s = s << k
    yield
  }
}
pool ks: K[3]
actor Hitter 8x8 {
  on hit Target as o {
    sa = o.w *% 141
    sb = o.b *% 7
    sc = o.s *% (-1)
    sd = o.s >> k
  }
}
actor Target 8x8 {
  w: u16 = 1000
  b: u8 = 200
  s: i16 = -300
  every frame { w +%= 1 }
}
scene S {
  spawn K() in ks
  spawn K() in ks
  spawn Hitter(pos: (8, 8))
  spawn Target(pos: (10, 8))
  loop {
    k = KS[t % 8]
    kw = KW[t % 8]
    se = 0
    sf = 0
    for q in ks {
      se +%= q.w *% 35
      sf +%= q.w << k
      q.w = q.w >> k
    }
    t += 1
    yield
  }
}
start S
"#;

#[test]
#[ignore = "pre-release: exhaustive arithmetic probes, each builds a ROM"]
fn prerelease_probe_places() {
    must_agree("probe-places", PLACES, &ticks(24));
}

fn shifts(ty: &str, vals: &str, cty: &str, counts: &str, n: usize) -> String {
    format!(
        r#"game ShiftProbe {{ target: dmg, edition: 1 }}
let COUNTS: {cty}[{n}] = [{counts}]
let VALS: {ty}[5] = [{vals}]
var t: u8 = 0
var k: {cty} = 0
var x: {ty} = 0
var l: {ty} = 0
var r: {ty} = 0
var c: {ty} = 0
var d: {ty} = 0
scene S {{
  every frame {{
    k = COUNTS[t % {n}]
    x = VALS[t % 5]
    l = x << k
    r = x >> k
    c = x
    c >>= k
    d = x
    d <<= k
    t += 1
  }}
  loop {{ yield }}
}}
start S
"#
    )
}

#[test]
#[ignore = "pre-release: exhaustive arithmetic probes, each builds a ROM"]
fn prerelease_probe_u16_counts_past_the_byte() {
    let counts = "0, 1, 7, 8, 15, 16, 17, 255, 256, 257, 300, 65535";
    for (ty, vals) in [
        ("u8", "0, 1, 0x81, 255, 0x34"),
        ("i8", "0, 1, -1, -128, 127"),
        ("u16", "0, 1, 0x8001, 0xFFFF, 0x1234"),
        ("i16", "0, 1, -1, -32768, 0x1234"),
        ("u32", "0, 1, 0x80000001, 0xFFFFFFFF, 0x12345678"),
        ("i32", "0, 1, -1, -2147483648, 0x12345678"),
    ] {
        let src = shifts(ty, vals, "u16", counts, 12);
        must_agree(&format!("probe-shift-{ty}-u16c"), &src, &ticks(60));
    }
}

#[test]
#[ignore = "pre-release: exhaustive arithmetic probes, each builds a ROM"]
fn prerelease_probe_u8_counts_to_width_boundaries() {
    let counts = "0, 1, 2, 4, 6, 7, 8, 9, 15, 16, 17, 23, 24, 25, 31, 32, 33, 64, 128, 254, 255";
    for (ty, vals) in [
        ("u8", "0, 1, 0x81, 255, 0x34"),
        ("i8", "0, 1, -1, -128, 127"),
        ("u16", "0, 1, 0x8001, 0xFFFF, 0x1234"),
        ("i16", "0, 1, -1, -32768, 0x1234"),
        ("u32", "0, 1, 0x80000001, 0xFFFFFFFF, 0x12345678"),
        ("i32", "0, 1, -1, -2147483648, 0x12345678"),
    ] {
        let src = shifts(ty, vals, "u8", counts, 21);
        must_agree(&format!("probe-shift-{ty}-u8c"), &src, &ticks(105));
    }
}

#[test]
#[ignore = "pre-release: exhaustive arithmetic probes, each builds a ROM"]
fn prerelease_probe_fixed_whole_powers() {
    let src = r#"game FxProbe { target: dmg, edition: 1 }
var f: fx = -1.5
var p: px = -3.25
var t: u8 = 0
var a1: fx = 0
var a2: fx = 0
var a3: fx = 0
var a4: fx = 0
var a5: fx = 0
var a6: fx = 0
var a7: fx = 0
var b1: px = 0
var b2: px = 0
var b3: px = 0
var b4: px = 0
var b5: px = 0
var b6: px = 0
var b7: px = 0
var b8: px = 0
scene S {
  every frame {
    a1 = f *% 1.0
    a2 = f *% 2
    a3 = f *% 64.0
    a4 = f *% 0.5
    a5 = 0.00390625 *% f
    a7 = f *% 0.0
    b1 = p *% 1.0
    b2 = p *% 2.0
    b3 = p *% 16384.0
    b4 = p *% 4096.0
    b5 = 128.0 *% p
    b6 = p *% 0.25
    b7 = p *% (-2.0)
    f +%= 0.1171875
    p +%= 1.375
    t += 1
  }
  loop { yield }
}
start S
"#;
    must_agree("probe-fx", src, &ticks(40));
}

/// A callee that emits an event whose handler writes the array the
/// record argument came from.
const EMIT: &str = r#"game EmitAlias { target: dmg, edition: 1 }
record Cell { v: u8[12], tag: u8 = 0 }
var cells: Cell[4]
var one: Cell
var t: u8 = 0
var a: u8 = 0
var b: u8 = 0
proc touch(x: Cell) {
  emit Poke
  a = x.tag +% x.v[0]
}
proc touch1(x: Cell) {
  emit Poke
  b = x.tag +% x.v[0]
}
scene S {
  on Poke {
    cells[2].tag +%= 3
    one.tag +%= 5
  }
  every frame {
    cells[t & 3].v[0] = t
    cells[t & 3].tag = t +% 2
    cells[2].v[0] = t
    one.tag = t
    touch(cells[(t + 2) & 3])
    touch1(one)
    t += 1
  }
  loop { yield }
}
start S
"#;

/// Constant (ROM) record tables at computed indexes, passed by address.
const ROMREC: &str = r#"game RomRec { target: dmg, edition: 1 }
enum Mood { calm, angry, sad }
record Cell { lit: bool = false, d: i8 = 0, m: Mood = Mood.calm, w: i16 = 0, f: fx = 0.5 }
record Row { cells: Cell[2], tag: u8 = 1 }
let ROWS: Row[3] = [
  Row(cells: [Cell(lit: true, d: -3, m: Mood.sad, w: -300, f: 1.25), Cell(d: 100, w: 32767)], tag: 9),
  Row(cells: [Cell(m: Mood.angry, w: -32768, f: -2.5), Cell(lit: true, d: -128)]),
  Row(cells: [Cell(), Cell(d: -1, w: -1, f: 0.0)], tag: 200),
]
var t: u8 = 0
var a: i16 = 0
var b: i16 = 0
var c: u8 = 0
var e: fx = 0.0
fn cw(x: Cell) -> i16 { return x.w +% (x.d as i16) }
fn rt(r: Row) -> u8 { return r.tag +% r.cells[0].m as u8 }
fn cf(x: Cell, n: u8) -> fx { return x.f +% (n as fx) }
scene S {
  every frame {
    a = cw(ROWS[t % 3].cells[t % 2])
    b = cw(ROWS[(t + 1) % 3].cells[(t + 1) % 2])
    c = rt(ROWS[(t + 2) % 3])
    e = cf(ROWS[t % 3].cells[(t / 3) % 2], t)
    t += 1
  }
  loop { yield }
}
start S
"#;

#[test]
#[ignore = "pre-release: exhaustive arithmetic probes, each builds a ROM"]
fn prerelease_probe_rom_records_by_address() {
    must_agree("probe-romrec", ROMREC, &ticks(14));
}

/// Arrays past a page: every element at a computed index, a record that
/// straddles a page boundary among them, read by the callee through the
/// pointer it was given.
const PAGES: &str = r#"game Pages { target: dmg, edition: 1 }
record R { a: u8, tag: u8, v: u8[10] = [0, 0, 0, 0, 0, 0, 0, 0, 0, 0], z: u8 }
let TAB: R[40] = [for i in 0..40: R(a: i as u8, tag: (i as u8) *% 7, z: (i as u8) *% 3 +% 1)]
var arr: R[40]
var t: u8 = 0
var s: u8 = 0
var u: u8 = 0
var w: u8 = 0
var x: u8 = 0
fn pick(r: R) -> u8 { return r.a +% r.tag +% r.v[9] +% r.z }
fn pickz(r: R, k: u8) -> u8 { return r.z +% k +% r.v[0] }
scene S {
  every frame {
    arr[t % 40].a = t
    arr[t % 40].tag = t *% 5
    arr[t % 40].v[9] = t +% 1
    arr[t % 40].z = t *% 11
    arr[(t + 39) % 40].v[0] = t
    s = pick(arr[t % 40])
    u = pickz(arr[(t + 13) % 40], pick(arr[(t + 27) % 40]))
    w = pick(TAB[t % 40])
    x = pickz(TAB[(t + 5) % 40], pickz(TAB[(t + 31) % 40], 3))
    t += 1
  }
  loop { yield }
}
start S
"#;

#[test]
#[ignore = "pre-release: exhaustive arithmetic probes, each builds a ROM"]
fn prerelease_probe_pages() {
    must_agree("probe-pages", PAGES, &ticks(82));
}

/// A shift whose count is its own destination or its value's place, in
/// globals, a routine's locals, an `inout` parameter, and a unary-minus
/// of fixed-width values.
const SELF: &str = r#"game SelfShift { target: dmg, edition: 1 }
var t: u8 = 0
var x: u8 = 0
var y: u16 = 0
var z: i16 = 0
var k: u8 = 0
var m: u16 = 0
var r1: u8 = 0
var r2: u16 = 0
var r3: u8 = 0
var big: u32 = 0
var bk: u8 = 0
proc sh(inout v: u16, n: u8) {
  v = v << n
  v = v >> (n +% 1)
  v <<= v
}
fn loc(a: u8, b: u16) -> u16 {
  let c = b << a
  let d = c >> (a +% 2)
  return d +% (c << (d as u8))
}
scene S {
  every frame {
    x = (t *% 37) +% 1
    y = (t as u16) *% 301 +% 7
    z = (t as i16) *% (-317)
    k = (t % 12) as u8
    m = (t as u16) % 19
    x = x << x
    x = x >> k
    r1 = x << x
    y = y << k
    y = y >> y
    z = z >> m
    z = z << m
    k = k << k
    m = m >> m
    sh(&y, k)
    r2 = loc(k, y)
    r3 = loc(k, y) as u8
    bk = (t % 34) as u8
    big = (big *% 3 +% 1) << bk
    big = big >> bk
    t += 1
  }
  loop { yield }
}
start S
"#;

#[test]
#[ignore = "pre-release: exhaustive arithmetic probes, each builds a ROM"]
fn prerelease_probe_self_referential_shifts() {
    must_agree("probe-self-shift", SELF, &ticks(70));
}

/// A record argument below a pointer (a parameter's field), below an
/// actor's base, and below a pool item.
const NESTED: &str = r#"game Nested { target: dmg, edition: 1 }
record Inner { a: u8, b: u8 }
record Outer { items: Inner[4], tag: u8 }
var os: Outer[3]
var t: u8 = 0
var r1: u8 = 0
var r2: u8 = 0
var r3: u8 = 0
var r4: u8 = 0
fn ia(i: Inner, n: u8) -> u8 { return i.a +% i.b *% 3 +% n }
fn oa(o: Outer, k: u8) -> u8 {
  return ia(o.items[k & 3], 1) +% ia(o.items[(k + 1) & 3], ia(o.items[(k + 2) & 3], 2))
}
actor K 8x8 {
  inners: Inner[4]
  tag: u8 = 0
  every frame {
    inners[tag & 3].a = tag *% 9
    inners[tag & 3].b = tag +% 4
    r2 = ia(inners[tag & 3], tag) +% ia(inners[(tag + 1) & 3], ia(inners[(tag + 3) & 3], 1))
    tag += 1
  }
}
pool ks: K[2]
scene S {
  spawn K() in ks
  spawn K() in ks
  every frame {
    os[t % 3].items[t & 3].a = t
    os[t % 3].items[(t + 1) & 3].b = t *% 5
    os[(t + 1) % 3].items[(t + 2) & 3].a = t *% 7
    r1 = oa(os[t % 3], t)
    r3 = oa(os[(t + 1) % 3], oa(os[t % 3], t))
    r4 = 0
    t += 1
  }
  loop { yield }
}
start S
"#;

#[test]
#[ignore = "pre-release: exhaustive arithmetic probes, each builds a ROM"]
fn prerelease_probe_nested_record_arguments() {
    must_agree("probe-nested", NESTED, &ticks(20));
}

/// Every byte value times every byte factor, both signednesses: the
/// factors in chunks, `x` counting through all 256 values.
fn counting(ty: &str, name: &str, factors: &[i64], ticks_n: u32) {
    let mut body = String::new();
    let mut vars = String::new();
    for (i, k) in factors.iter().enumerate() {
        let kk = if *k < 0 {
            format!("({k})")
        } else {
            k.to_string()
        };
        vars += &format!("var r{i}: {ty} = 0\nvar l{i}: {ty} = 0\nvar c{i}: {ty} = 0\n");
        body += &format!(
            "    r{i} = x *% {kk}\n    l{i} = {kk} *% x\n    c{i} = x\n    c{i} *%= {kk}\n"
        );
    }
    let src = format!(
        "game {name} {{ target: dmg, edition: 1 }}\nvar t: u16 = 0\nvar x: {ty} = 0\n{vars}scene S {{\n  every frame {{\n    x = {}\n{body}    t += 1\n  }}\n  loop {{ yield }}\n}}\nstart S\n",
        if ty == "i8" {
            "(((t % 256) as i16) - 128) as i8"
        } else if ty == "i16" {
            "(t as i16) *% 257"
        } else if ty == "u16" {
            "t *% 257"
        } else {
            "(t % 256) as u8"
        }
    );
    must_agree(&name.to_lowercase(), &src, &ticks(ticks_n));
}

#[test]
#[ignore = "pre-release: exhaustive arithmetic probes, each builds a ROM"]
fn prerelease_probe_all_u8_by_all_u8() {
    let all: Vec<i64> = (0..256).collect();
    for (n, chunk) in all.chunks(16).enumerate() {
        counting("u8", &format!("AllU8x{n}"), chunk, 258);
    }
}

#[test]
#[ignore = "pre-release: exhaustive arithmetic probes, each builds a ROM"]
fn prerelease_probe_all_i8_by_all_i8() {
    let all: Vec<i64> = (-128..128).collect();
    for (n, chunk) in all.chunks(16).enumerate() {
        counting("i8", &format!("AllI8x{n}"), chunk, 258);
    }
}

#[test]
#[ignore = "pre-release: exhaustive arithmetic probes, each builds a ROM"]
fn prerelease_probe_words_by_scattered_factors() {
    let mut ks: Vec<i64> = vec![
        0, 1, 2, 3, 0x5555, 0xAAAA, 0xFFFF, 0x8000, 0x8001, 0x7FFF, 0x0100, 0x00FF, 0x0101,
    ];
    for b in 0..16 {
        ks.push(1 << b);
        ks.push((1 << b) - 1 + 1);
        ks.push(0xFFFF ^ (1 << b));
    }
    ks.sort_unstable();
    ks.dedup();
    for (n, chunk) in ks.chunks(14).enumerate() {
        counting("u16", &format!("WordU16x{n}"), chunk, 600);
    }
    let sk: Vec<i64> = ks.iter().map(|k| (*k as u16) as i16 as i64).collect();
    for (n, chunk) in sk.chunks(14).enumerate() {
        counting("i16", &format!("WordI16x{n}"), chunk, 600);
    }
}

#[test]
#[ignore = "pre-release: exhaustive arithmetic probes, each builds a ROM"]
fn prerelease_probe_emit_writes_the_record_argument() {
    must_agree("probe-emit", EMIT, &ticks(10));
}
