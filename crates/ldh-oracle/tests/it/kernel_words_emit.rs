//! Leaf zfeQSz (patterns.md Errata 402): the emitter reads the words of
//! the kernels whose words are WRAM's at the lowering's memory symbols,
//! keeps no HRAM section for them, and refuses by name a program that
//! links such a kernel and lacks one of its words. The ROMs' agreement is
//! each kernel's own tests'.

use ldh_ir::lir::{self, Kernel};

/// The program `source`, lowered and optimized as `ldh build` does it.
fn lir_of(source: &str) -> lir::Program {
    let parses = vec![ldh_syntax::check("k.ldh", source)];
    let checked = ldh_check::check(&parses);
    crate::built_roms::optimized(ldh_lower::lower(&checked).expect("lowers"))
}

/// A program linking every kernel whose words are WRAM's.
const EVERY: &str = r#"game P { target: dmg, edition: 1 }
var n: u8 = 7
var c: u16 = 9
var w: u32 = 70000
var f: fx = 1.5
let NAMES: text[2] = ["AB", "CD"]
song tune
canvas cv 8x8
sprite brush 8x8 (a)
tiles ts (a, b)
animtiles swirl (a, b) every 2
map m cell 8 tiles ts legend { '.': a } """
.
"""
scene S {
  map m
  plot(cv, 0, 0, 1)
  stamp(cv, brush, 0, 0, 0)
  text "{f:.1}{c}{NAMES[n % 2]}" at (0, 0)
  every frame { w = w * (n as u32) }
  cut { n = 2 }
  goto T
}
scene T {
  messages rows 4 at row 14
  music tune
  await say "HI"
  loop { yield }
}
start S
"#;

/// The kernels that kept their words in an HRAM section of their own and
/// now keep none.
const HRAM_SECTIONS: [&str; 4] = [
    "\"cut.asm:",
    "\"textfixed.asm:",
    "\"text16.asm:",
    "\"textstore.asm:",
];

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_every_kernels_words_are_wram_labels_and_no_hram_section_holds_them() {
    let p = lir_of(EVERY);
    for k in Kernel::ALL {
        assert!(k.linked(&p), "{k:?} is not linked");
    }
    let asm = ldh_gb::emit(&p).expect("emits");
    let wram_label = |name: &str| asm.contains(&format!(":hardware layer {name}\", WRAM"));
    for k in Kernel::ALL {
        for (name, _) in k.words() {
            assert!(wram_label(name), "{name} of {k:?} is no WRAM label");
        }
    }
    let hram = |s: &str| asm.lines().any(|l| l.contains(s) && l.contains("HRAM"));
    for s in HRAM_SECTIONS {
        assert!(!hram(s), "{s} is still HRAM's");
    }
    assert!(
        !asm.contains("hShownBacklog"),
        "queue.asm keeps hShownBacklog"
    );
    assert!(!asm.contains("hTwMarked"), "textwait.asm keeps hTwMarked");
    // The measuring build too, which HRAM's overflow showed first.
    let measuring = ldh_gb::emit_measuring(&p).expect("measuring assembly").asm;
    assert!(!measuring.contains("hM32A"), "math32.asm keeps hM32A");
    // math32.asm's loop count and the multiplicand's high half stay HRAM's:
    // Mul32 reads and writes the count at each multiplier bit, Div32 at
    // each quotient bit, and the half at each set multiplier bit (review
    // rv219 F1), the emitted caller storing it with the operand
    // (math32.rs ▸ bin) and Mul32S negating it in place.
    let section = |a: &str, label: &str| {
        let at = a
            .find(&format!("\n{label}::"))
            .unwrap_or_else(|| panic!("no {label}"));
        let head = a[..at].rfind("SECTION").expect("a section");
        a[head..at].lines().next().unwrap().to_owned()
    };
    assert!(
        section(&asm, "hM32T").contains("HRAM"),
        "{}",
        section(&asm, "hM32T")
    );
    assert!(
        section(&asm, "hM32H").contains("HRAM"),
        "{}",
        section(&asm, "hM32H")
    );
}

#[test]
fn a_kernel_whose_words_are_missing_is_refused_by_name() {
    let p = lir_of(EVERY);
    for k in Kernel::ALL {
        for (name, _) in k.words() {
            let mut q = p.clone();
            q.memory.symbols.retain(|s| s.name != *name);
            match ldh_gb::emit(&q) {
                Err(ldh_gb::EmitError::Lir(why)) => assert!(why.contains(name), "{name}: {why}"),
                other => panic!("{name}: {:?}", other.map(|_| "emitted")),
            }
        }
    }
}
