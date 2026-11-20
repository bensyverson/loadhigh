//! Review rv197's probes of 03041fab (every WRAM placement through
//! statics::place, the overrun refused by name) near the top of the
//! address space: state that ends just below $FFFF, then items placed
//! after the vars (a callable's frame, a scene's union), whose addresses
//! later code adds offsets to in u16.

use crate::support::lower_text;

/// Three wide vars, the last `c` of `4000 + pad` bytes: page-aligned and
/// kept off $D000, they land at $D000, $E000 and $F000, so `c` ends at
/// $FFA0 + `pad`; then `tail`, which reads `c`.
fn edge(pad: u16, tail: &str) -> String {
    let c = 4000 + pad;
    format!(
        "game Edge {{ target: dmg, edition: 1 }}\nvar a: u8[4000]\nvar b: u8[4000]\nvar c: u8[{c}]\n{tail}"
    )
}

/// Lowers each `pad` in `pads`, collecting every outcome that is neither
/// a lowering nor a refusal naming WRAM (a panic, or another error).
fn sweep(pads: std::ops::RangeInclusive<u16>, tail: &str) -> (u32, Vec<String>) {
    let (mut refused, mut bad) = (0, Vec::new());
    for pad in pads {
        let src = edge(pad, tail);
        match std::panic::catch_unwind(|| lower_text("edge", &src)) {
            Ok(Err(e)) if e.to_string().contains("WRAM") => refused += 1,
            Ok(Ok(_)) => bad.push(format!("pad {pad}: lowered past WRAM")),
            Ok(Err(e)) => bad.push(format!("pad {pad}: {e}")),
            Err(_) => bad.push(format!("pad {pad}: the lowering panicked")),
        }
    }
    (refused, bad)
}

const FRAME_TAIL: &str = "var got: u16 = 0\nproc f(x: u16, y: u16) {\n  var l: u16 = x +% y\n  got = l\n}\nscene S {\n  every frame { c[0] +%= a[0] +% b[0] }\n  loop {\n    f(1, 2)\n    yield\n  }\n}\nstart S\n";

/// A proc with locals after vars that end just below $FFFF: its frame is
/// placed at PAST_END (statics::place saturates when the frame would
/// pass $FFFF), and frames.rs adds each slot's offset to that base in u16
/// (`base + o`, frames.rs:275), before the overrun check after
/// sprite_looks can refuse it. Red: pads 89 to 92 panic "attempt to add
/// with overflow" at frames.rs:275 (the commit's "any overrun is refused
/// by name" does not reach a frame placed after the vars).
#[test]
#[ignore = "red: rv197 F1"]
fn rv197_a_frame_placed_past_the_address_space_is_refused_by_name() {
    let (refused, bad) = sweep(70..=100, FRAME_TAIL);
    assert!(refused > 0 && bad.is_empty(), "{refused} refused; {bad:?}");
}

/// A scene with fields (the union) after vars ending just below $FFFF:
/// union_start rounds up to at most $FFF0, and program.rs adds the
/// union's length to it in u16 (`union.start + union.len`). Any refusal
/// passes: pads 65 to 80 are refused as "a scene record that would cross
/// a page", the rest by WRAM; none panics.
#[test]
fn rv197_a_union_past_the_address_space_is_refused_not_a_panic() {
    let tail = "scene S {\n  f0: u16\n  f1: u16\n  f2: u16\n  f3: u16\n  f4: u16\n  f5: u16\n  f6: u16\n  f7: u16\n  f8: u16\n  f9: u16\n  f10: u16\n  f11: u16\n  every frame { c[0] +%= a[0] +% b[0] }\n  loop {\n    f0 +%= 1\n    f11 +%= f0\n    yield\n  }\n}\nstart S\n";
    let (refused, bad) = sweep(30..=100, tail);
    let bad: Vec<_> = bad.iter().filter(|b| !b.contains("cross a page")).collect();
    assert!(refused > 0 && bad.is_empty(), "{refused} refused; {bad:?}");
}

/// Where the sweeps above land: the frame tail with 1000-byte vars (which
/// fit), its symbols printed under RV197_SHOW.
#[test]
fn rv197_the_sweeps_layout_at_a_size_that_fits() {
    let src = edge(1, FRAME_TAIL)
        .replace("u8[4000]", "u8[1000]")
        .replace("u8[4001]", "u8[1001]");
    let lir = lower_text("edge-fit", &src).expect("lowers");
    if std::env::var_os("RV197_SHOW").is_some() {
        for s in &lir.memory.symbols {
            eprintln!("{} ${:04X}+{}", s.name, s.address, s.bytes);
        }
    }
    assert!(!lir.memory.symbols.is_empty());
}
