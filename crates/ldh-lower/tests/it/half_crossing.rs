//! No placed symbol straddles $D000, where WRAM's second 4 KB starts and
//! ldh-gb's emitter refuses any section across it: a wide `var`, a walk's
//! snapshot buffer and the symbols after them, over a sweep of the state
//! before them. A program that does not fit is refused by name instead.

use crate::support::lower_text;

fn source(pad: u16, width: u16) -> String {
    format!(
        r"game Half {{ target: dmg, edition: 1 }}
record P {{ a: u16, b: u16, c: u16, d: u16 }}
var pad: u8[{pad}]
var wide: P[{width}]
var big: P[48]
var s: u16 = 0
scene S {{
  every frame {{
    for (i, p) in big {{
      if i == 0 {{ big[47].a +%= 1 }}
      s +%= p.a
    }}
    s +%= pad[0] as u16 + wide[0].a
  }}
  loop {{ yield }}
}}
start S
"
    )
}

#[test]
fn no_symbol_straddles_d000_across_a_sweep_of_sizes() {
    let (mut built, mut bad) = (0, Vec::new());
    for pad in (2900..=4000u16).step_by(37) {
        for width in [1u16, 20, 33, 40, 64, 65, 96, 130] {
            let name = format!("half-{pad}-{width}");
            match lower_text(&name, &source(pad, width)) {
                Ok(lir) => {
                    built += 1;
                    for s in &lir.memory.symbols {
                        let (a, b) = (u32::from(s.address), u32::from(s.bytes));
                        if a < 0xD000 && a + b > 0xD000 {
                            bad.push(format!("{name}: {} at ${a:04X}+{b}", s.name));
                        }
                    }
                }
                Err(e) => assert!(e.to_string().contains("WRAM"), "{name}: {e}"),
            }
        }
    }
    assert!(built > 100, "only {built} programs built");
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// A state ending just below $FFFF (the window where rounding the union's
/// start up to 16 overflows a u16) is refused by name, never a panic.
#[test]
fn a_state_ending_just_below_ffff_is_refused_by_name() {
    let mut bad = Vec::new();
    let mut refused = 0;
    for pad in 1..=400u16 {
        let src = format!(
            "game Edge {{ target: dmg, edition: 1 }}\nvar a: u8[4000]\nvar b: u8[4000]\nvar c: u8[4000]\nvar d: u8[4000]\nvar pad: u8[{pad}]\nscene S {{\n  every frame {{ pad[0] +%= a[0] +% b[0] +% c[0] +% d[0] }}\n  loop {{ yield }}\n}}\nstart S\n"
        );
        match std::panic::catch_unwind(|| lower_text("edge", &src)) {
            Ok(Err(e)) if e.to_string().contains("WRAM") => refused += 1,
            Ok(other) => bad.push(format!("pad {pad}: {:?}", other.map(|_| ()))),
            Err(_) => bad.push(format!("pad {pad}: the lowering panicked")),
        }
    }
    assert!(refused > 0 && bad.is_empty(), "{refused} refused; {bad:?}");
}
