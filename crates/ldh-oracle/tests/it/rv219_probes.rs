//! Review rv219 of e3a84a65 (the kernels' cold HRAM words moved to WRAM
//! the lowering places; patterns.md Errata 402): probes of what its own
//! tests leave out. The lowering decides the kernels' words on the LIR it
//! makes, the emitter on the LIR ldh-opt's passes leave, so the words
//! must cover every kernel the optimized program links; and no word may
//! share a byte with any other symbol, cross a page, reach the stack, or
//! cross WRAMX's first byte, wherever the state before them ends.

use std::fs;
use std::path::{Path, PathBuf};

use ldh_ir::lir::{self, Kernel};

fn repo() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// `source` checked and lowered, or None when it does not check or lower
/// without its host's art.
fn lower(name: &str, source: &str) -> Option<lir::Program> {
    let parses = vec![ldh_syntax::check(name, source)];
    let checked = ldh_check::check(&parses);
    checked.runnable()?;
    ldh_lower::lower(&checked).ok()
}

/// Whether symbol `s` lies in the scene union, whose arms overlay.
fn in_union(m: &lir::Memory, s: &lir::Symbol) -> bool {
    s.address >= m.union_start && s.address < m.union_start + m.union_len
}

/// Every placement rule of the kernels' words, on `p` as lowered and as
/// optimized.
fn assert_kernel_words_sound(what: &str, p: &lir::Program) {
    let m = &p.memory;
    let word = |n: &str| {
        Kernel::ALL
            .iter()
            .any(|k| k.words().iter().any(|(w, _)| *w == n))
    };
    let end = |s: &lir::Symbol| u32::from(s.address) + u32::from(s.bytes);
    for k in Kernel::ALL {
        let placed = m.symbol(k.words()[0].0).is_some();
        assert_eq!(placed, k.linked(p), "{what}: {k:?} placed {placed}");
        if !placed {
            continue;
        }
        let first = m.symbol(k.words()[0].0).unwrap().address;
        let mut at = u32::from(first);
        for (name, bytes) in k.words() {
            let s = m
                .symbol(name)
                .unwrap_or_else(|| panic!("{what}: no {name}"));
            assert_eq!(
                (u32::from(s.address), s.bytes),
                (at, *bytes),
                "{what}: {name}"
            );
            at += u32::from(*bytes);
        }
        assert_eq!(
            u32::from(first) >> 8,
            (at - 1) >> 8,
            "{what}: {k:?} crosses a page"
        );
        assert!(at <= 0xDF00, "{what}: {k:?} reaches the stack");
        assert!(
            !(u32::from(first) < 0xD000 && at > 0xD000),
            "{what}: {k:?} crosses WRAMX"
        );
    }
    // No kernel's word shares a byte with any other symbol.
    for a in m.symbols.iter().filter(|s| word(&s.name)) {
        for b in m.symbols.iter().filter(|s| s.name != a.name) {
            if in_union(m, b) && in_union(m, a) {
                continue;
            }
            let overlap = a.address < b.address + b.bytes && b.address < a.address + a.bytes;
            assert!(
                !overlap || b.bytes == 0,
                "{what}: {} ${:04X}+{} overlaps {} ${:04X}+{}",
                a.name,
                a.address,
                a.bytes,
                b.name,
                b.address,
                b.bytes
            );
        }
        assert!(
            end(a) <= u32::from(m.end),
            "{what}: {} past the end",
            a.name
        );
    }
    // The optimized program links no kernel the lowering gave no words.
    let opt = crate::built_roms::optimized(p.clone());
    for k in Kernel::ALL.into_iter().filter(|k| k.linked(&opt)) {
        assert!(
            k.linked(p),
            "{what}: {k:?} linked only after optimizing, with no words"
        );
    }
    if let Err(e) = ldh_gb::emit(&opt) {
        // ROM0 limits are the ROM's, not the words'; the words' refusals
        // name a word or WRAMX.
        let e = format!("{e:?}");
        assert!(
            !(e.contains("words") || e.contains("crosses")),
            "{what}: {e}"
        );
    }
}

/// Every example game and fixture program that lowers without its art.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_every_example_and_fixtures_kernel_words_are_sound() {
    let mut files = Vec::new();
    for dir in ["examples", "fixtures/programs"] {
        for e in fs::read_dir(repo().join(dir)).unwrap().flatten() {
            let path = e.path();
            if path.is_dir() {
                for f in fs::read_dir(&path).unwrap().flatten() {
                    files.push(f.path());
                }
            } else {
                files.push(path);
            }
        }
    }
    files.retain(|f| f.extension().is_some_and(|x| x == "ldh"));
    files.sort();
    let mut lowered = Vec::new();
    for f in &files {
        let name = f.file_name().unwrap().to_string_lossy().into_owned();
        let Some(p) = lower(&name, &fs::read_to_string(f).unwrap()) else {
            continue;
        };
        assert_kernel_words_sound(&name, &p);
        lowered.push(name);
    }
    eprintln!("lowered: {lowered:?}");
    assert!(
        lowered.len() >= 8,
        "only {lowered:?} of {} lowered",
        files.len()
    );
}

/// Every kernel at once, with state before the words padded so that
/// they land across every page boundary up to WRAMX's first byte and past
/// it.
#[test]
fn every_kernels_words_are_sound_wherever_the_state_ends() {
    let body = |pad: u32, high: u32| {
        format!(
            "game P {{ target: dmg, edition: 1 }}\nvar n: u8 = 7\nvar c: u16 = 9\n\
             var w: u32 = 70000\nvar f: fx = 1.5\nlet NAMES: text[2] = [\"AB\", \"CD\"]\n\
             var pad: u8[{pad}] = [for i in 0..{pad}: 0]\n\
             var high: u8[{high}] = [for i in 0..{high}: 0]\nsong tune\ncanvas cv 8x8\nsprite brush 8x8 (a)\n\
             tiles ts (a, b)\nanimtiles swirl (a, b) every 2\nmap m cell 8 tiles ts legend {{ \'.\': a }} \"\"\"\n.\n\"\"\"\n\
             scene S {{\n  map m\n  plot(cv, 0, 0, 1)\n  stamp(cv, brush, 0, 0, 0)\n  text \"{{f:.1}}{{c}}{{w}}{{NAMES[n % 2]}}\" at (0, 0)\n  \
             every frame {{ w = w * (n as u32) }}\n  cut fade 2 {{ n = 2 }}\n  goto T\n}}\n\
             scene T {{\n  messages rows 4 at row 14\n  music tune\n  await say \"HI\"\n  loop {{ yield }}\n}}\nstart S\n"
        )
    };
    let mut seen_pages = std::collections::BTreeSet::new();
    let mut high_side = false;
    for (pad, high) in (1..=40)
        .map(|p| (p, 1))
        .chain((41..4200).step_by(61).map(|p| (p, 1)))
        .chain((1..=300).step_by(11).map(|h| (3000, h)))
        .chain((1..=300).step_by(11).map(|h| (3500, h)))
    {
        let Some(p) = lower("pad.ldh", &body(pad, high)) else {
            continue;
        };
        for k in Kernel::ALL {
            assert!(k.linked(&p), "pad {pad} high {high}: {k:?} unlinked");
        }
        let a = p.memory.symbol("wShownBacklog").unwrap().address;
        seen_pages.insert(a >> 8);
        high_side |= a >= 0xD000;
        assert_kernel_words_sound(&format!("pad {pad} high {high}"), &p);
    }
    assert!(high_side, "no layout put the words past WRAMX's first byte");
    assert!(seen_pages.len() > 4, "{seen_pages:?}");
}

/// The kernels' words past WRAMX's first byte, on the ROM: four-byte and
/// fixed-point `*`, `/` and `%` (math32.asm, Div32's eight-byte shift by
/// `inc l`), fixed-point, integer and `u16` holes (textfixed.asm's
/// decimals by their low byte, text16.asm) and the trace's `display`
/// (queue.asm's words through HL) agree with the interpreter, fields and
/// screen cells both.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_kernels_words_in_wramx_agree_on_the_rom() {
    let pad = 3300;
    let src = format!(
        "game P {{ target: dmg, edition: 1 }}\nvar pad: u8[{pad}] = [for i in 0..{pad}: 0]\n\
         var u: u32 = 1\nvar q: u32 = 0\nvar r: u32 = 0\nvar s: i32 = -7\nvar t: i32 = 0\n\
         var f: fx = 1.25\nvar g: fx = 0.0\nvar c: u16 = 9\n\
         scene S {{\n  loop {{\n    text \"{{f:.3}} {{g:.2}}\" at (0, 0)\n    \
         text \"{{u}} {{s:+}} {{c}}\" at (0, 1)\n    \
         u = (u % 50000000) * 37 + 12345\n    q = u / 977\n    r = u % 1013\n    \
         s = (s % 1000000) * -13 - 5\n    t = s / -7 + s % 9\n    \
         f = f * 1.5 - f / 3.0\n    if f > 90.0 {{ f = -1.75 }}\n    if f < -90.0 {{ f = 1.25 }}\n    g = f * -0.5\n    \
         c = c % 9000 * 7 + 1\n    yield\n  }}\n}}\nstart S\n"
    );
    let p = lower("wramx.ldh", &src).expect("lowers");
    for w in ["wM32A", "wFixFrac", "wTextDig", "wShownBacklog"] {
        let a = p.memory.symbol(w).unwrap().address;
        assert!(a >= 0xD000, "{w} at ${a:04X}, not in WRAMX");
    }
    crate::rv114_probes::must_agree("rv219-wramx", &src, &crate::rv114_probes::ticks(40));
    for n in [5, 17, 33] {
        if let Some(d) = crate::text_cells::cell_differences("rv219-wramx-cells", &src, n) {
            assert!(d.is_empty(), "after {n}:\n{}", d.join("\n"));
        }
    }
}

/// math32.asm's per-bit loop of Mul32 (`.bit`, which the commit's rule
/// keeps HRAM's: hM32T "which hot loops read") also read the
/// multiplicand's high half from WRAM at each set multiplier bit, `ld a,
/// [wM32A + 2]` and `[wM32A + 3]`, a cycle each more than `ldh`: up to 64
/// M more for a four-byte or fixed-point `*`. Fixed by storing that half
/// in HRAM with the operand (math32.rs ▸ bin), which this and the
/// caller-store probe below pin.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_mul32s_bit_loop_reads_no_wram() {
    let asm = fs::read_to_string(repo().join("crates/ldh-gb/src/math32.asm")).unwrap();
    let at = asm.find("\n.bit\n").expect("Mul32's .bit loop");
    let to = at + asm[at..].find("\tret\n").expect("its ret");
    let wram: Vec<&str> = asm[at..to]
        .lines()
        .filter(|l| l.contains("[wM32"))
        .collect();
    assert!(wram.is_empty(), "Mul32's bit loop reads WRAM: {wram:?}");
}

/// The fix rv219 F1 took: the multiplicand's high half rides in HRAM
/// (hM32H), stored with the operand by the emitted caller (math32.rs ▸
/// bin), never into wM32A's bytes 2 and 3 — the walk's mul sites hold no
/// such store; the only ones left are Mul32's result write-back and
/// Div32's dividend shift — and Mul32S reads the multiplicand's sign
/// from it and negates it in place, its low half in WRAM. A copy inside
/// Mul32 would run once a multiply and cost the music app's four sparse
/// multipliers (0 to 2 set bits) more than the reads it saves, so the
/// bytes are placed where the loop reads them.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_mul32s_caller_stores_the_high_half_in_hram_not_wram() {
    let src = "game P { target: dmg, edition: 1 }\nvar w: u32 = 70000\nvar s: i32 = -7\nvar n: u8 = 3\n\
               scene S {\n  every frame {\n    w = w * (n as u32)\n    s = s * -13\n  }\n}\nstart S\n";
    let p = lower("mul-site.ldh", src).expect("lowers");
    let asm = ldh_gb::emit(&p).expect("emits");
    let walk = &asm[asm.find("S.every frame").expect("the walk's section")..];
    for byte in [0, 1] {
        assert!(
            walk.contains(&format!("ldh [hM32H + {byte}], a")),
            "no store of the operand's high half into HRAM"
        );
    }
    assert!(
        !walk.contains("ld [wM32A + 2], a") && !walk.contains("ld [wM32A + 3], a"),
        "a mul site stores the operand's high half into WRAM"
    );
    assert!(
        asm.contains("ldh a, [hM32H + 1]\n\tld b, a"),
        "Mul32S no longer reads the multiplicand's sign from HRAM"
    );
}
