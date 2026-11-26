//! Review rv154's probes of commit 4513f390 (leaf s0NPO7): `break` and
//! `continue` in a `for` body, and a fixed-point `*` by a constant 2^-n,
//! on the ROM. Each built probe is compared with the interpreter tick by
//! tick; a red probe is a finding.

use crate::rv114_probes::{must_agree, ticks};

/// `break` and `continue` in walks run from an actor's trail, where F1's
/// saved base is the owner's record: each walk is followed by a write of
/// an owner field through the restored `DE`, so a `break` that left `DE`
/// on the item (no `Op::LeaveFor`), or popped it twice, writes the wrong
/// record or unbalances the stack. Covers a protocol walk breaking in its
/// second group, `break` in both arms of an `if`, `continue` as the last
/// statement, a `for` inside a `repeat` and a `repeat` inside a `for`
/// (each `break` leaving only its own loop), a `for` inside a `repeat`,
/// and a pooled actor walking its own pool.
/// Kills the mutants: LeaveFor dropped from the break (owner writes land
/// on the item), the break aimed at its own group's `done` (the second
/// group runs after a break in the first), and a `continue` lowered as a
/// `break`.
const OWNER: &str = r#"game Rv154Owner { target: dmg, edition: 1 }
protocol Tag { v: u8 }
var t: u8 = 0
var log: u8 = 0
actor B: Tag 8x8 {
  v: u8 = 0
}
actor D: Tag 8x8 {
  v: u8 = 0
}
pool bs: B[3]
pool ds: D[2]
actor K 8x8 {
  id: u8 = 0
  seen: u8 = 0
  every frame {
    for o in ks {
      if o.id == id { break }
      seen +%= 1
    }
    seen +%= 1
  }
}
pool ks: K[3]
actor M 8x8 {
  n: u8 = 0
  m: u8 = 0
  w: u8 = 0
  every frame {
    t +%= 1
    for b in bs {
      b.v +%= 1
      if b.v % 3 == t % 3 { break }
      continue
    }
    n +%= 1
    for x in Tag {
      if x.v == t % 7 {
        m +%= 10
        break
      } else {
        m +%= 1
        if x.v > 200 { break }
      }
    }
    w +%= m
    var c: u8 = 0
    repeat 3 {
      for b in bs {
        if b.v > c { break }
      }
      c +%= 1
      n +%= 1
    }
    for b in bs {
      var i: u8 = 0
      repeat 9 {
        i +%= 1
        if i > b.v % 4 { break }
      }
      log +%= i
      if i == 2 { continue }
      w +%= 1
    }
    repeat 2 {
      for x in Tag {
        if x.v % 2 == 0 { continue }
        n +%= 1
        if n % 5 == 0 { break }
      }
      m +%= 1
    }
  }
}
scene S {
  spawn B(v: 0) in bs
  spawn B(v: 1) in bs
  spawn B(v: 2) in bs
  spawn D(v: 3) in ds
  spawn D(v: 5) in ds
  spawn K(id: 0) in ks
  spawn K(id: 1) in ks
  spawn K(id: 2) in ks
  spawn M
  loop { yield }
}
start S
"#;

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv154_break_and_continue_restore_the_owner_base() {
    must_agree("rv154-brk-owner", OWNER, &ticks(14));
}

/// A fixed-point `*` by 2^-n beyond the cases lang_fixed_mul.rs covers:
/// n = 8 into a flat place and into a pooled item's field (ldh-gb's
/// counted shift loop through `DE`), n = 4 on an owner field (the loop
/// through `DE`), n = 0 through F1's saved base, constants folded from a
/// top-level `let` and from an expression of them, both sides constant,
/// a product as a comparison's operand, compound `*=`, and the most
/// negative `fx`. Kills the mutants: `srl` for `sra` (negatives), a shift
/// by `frac - tz + 1`, and the counted loop's count off by one.
const FX: &str = r#"game Rv154Fx { target: dmg, edition: 1 }
let HALF: fx = 0.5
let QUARTER: fx = HALF * HALF
var f: fx = -1.0
var a: fx = 0
var b: fx = 0
var c: fx = 0
var d: fx = 0
var e: fx = 0
var g: fx = -100.0
var lo: fx = -127.99609375
var hit: u8 = 0
actor P 8x8 {
  v: fx = -3.0
  w: fx = 0
}
pool ps: P[2]
actor Q 8x8 {
  r: fx = -2.5
  s: fx = 0
  every frame {
    s = r * 0.0625
    r -= 0.3046875
    for p in ps {
      p.w = p.v * 0.00390625
      p.v -= 0.05078125
      s = s * 1.0
    }
  }
}
scene S {
  every frame {
    f -= 0.01953125
    a = f * 0.00390625
    b = f * QUARTER
    c = f * (HALF * HALF * HALF)
    d = 0.5 * 0.25
    e = lo * 0.5
    lo += 0.00390625
    if f * 0.5 < -0.5 { hit += 1 }
    g *= 0.5
  }
  spawn P in ps
  spawn P(v: 1.5) in ps
  spawn Q
  loop { yield }
}
start S
"#;

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv154_fixed_products_by_powers_of_two_agree() {
    must_agree("rv154-fxmul", FX, &ticks(12));
}

/// A program's lowering, or its refusal's text.
fn lowered(text: &str) -> Result<(), String> {
    let parses = vec![ldh_syntax::check("p.ldh", text)];
    assert!(parses[0].errors().is_empty(), "{:?}", parses[0].errors());
    let checked = ldh_check::check(&parses);
    let errs: Vec<_> = checked
        .diagnostics
        .iter()
        .filter(|d| d.severity == ldh_diag::Severity::Error)
        .map(|d| format!("{:?} {}", d.code, d.message))
        .collect();
    assert!(errs.is_empty(), "checker errors {errs:?}");
    ldh_lower::lower(&checked)
        .map(|_| ())
        .map_err(|e| e.to_string())
}

fn fx_program(line: &str) -> String {
    format!(
        "game G {{ target: dmg, edition: 1 }}\n\
         let HALF: fx = 0.5\n\
         var f: fx = 1.5\n\
         var g: fx = 0.5\n\
         var p: px = 1.5\n\
         var q: px = 0\n\
         var n: u8 = 2\n\
         var a: fx = 0\n\
         var b: fx = 0\n\
         var c: fx = 0\n\
         var d: fx = 0\n\
         var e: fx = 0\n\
         var h: fx = 0\n\
         var k: fx = 0\n\
         scene S {{\n  every frame {{ {line} }}\n}}\n\
         start S\n"
    )
}

/// A multiplier that is not a constant power of two at most 1 must not
/// take the shift: a `var` that happens to hold 0.5, a converted integer,
/// a negative or zero constant, and 2.0 (which would shift left). Review
/// rv154 asserted their refusal; leaf qwbBR9 lowers them as math32.asm's
/// product (patterns.md Errata 153), so each now runs on the ROM and is
/// compared with the interpreter.
/// Kills the mutants: a `var`'s start value folded as a constant, the
/// `raw > 0` test dropped (0 or a negative read as a power of two), and
/// the `raw <= 1 << frac` bound dropped.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv154_non_constant_or_non_power_multipliers_agree() {
    let lines = [
        "a = f * g",
        "b = g * f",
        "c = f * (n as fx)",
        "d = f * -0.5",
        "e = f * 0.0",
        "h = f * 2.0",
        "k = f * (HALF + HALF + HALF)",
        "f -= 0.13671875",
    ];
    let text = fx_program(&lines.join("\n    "));
    for line in &lines[..7] {
        lowered(&fx_program(line)).unwrap_or_else(|e| panic!("{line}: {e}"));
    }
    must_agree("rv154-fxmul-general", &text, &ticks(12));
}

/// A `px` product (three bytes) stays out of the two-byte path: math32.asm
/// computes it, compared with the interpreter.
#[test]
fn rv154_a_px_product_agrees() {
    must_agree(
        "rv154-pxmul",
        &fx_program("p = p * 0.75\n    q = p * f"),
        &ticks(8),
    );
}

/// The constants the shift accepts lower: 1.0, 2^-8, a `let`, an
/// expression of `let`s folding to a power of two.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv154_power_of_two_constants_lower() {
    for line in [
        "f = f * 1.0",
        "f = f * 0.00390625",
        "f = HALF * f",
        "f = f * (HALF * HALF)",
        "f = f * (HALF + HALF)",
    ] {
        lowered(&fx_program(line)).unwrap_or_else(|e| panic!("{line}: {e}"));
    }
}
