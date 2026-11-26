//! Leaf zfeQSz (patterns.md Errata 402): the words of the kernels a
//! program links that no hot path leans on are WRAM's, placed by the
//! lowering as memory symbols past everything else it placed, each
//! kernel's in order on one page; a kernel the program does not link
//! gets none.

use ldh_ir::lir::{self, Kernel};
use ldh_lower::LowerError;

use crate::support::lower_text;

const HEAD: &str = "game P { target: dmg, edition: 1 }\nvar n: u8 = 7\nvar c: u16 = 9\n\
                    var w: u32 = 70000\nvar f: fx = 1.5\nlet NAMES: text[2] = [\"AB\", \"CD\"]\n";

fn program(body: &str) -> lir::Program {
    lower_text("p", &format!("{HEAD}{body}")).unwrap_or_else(|e| panic!("{body}: {e}"))
}

/// A scene `S` holding `body`, then waiting forever.
fn scene(body: &str) -> lir::Program {
    program(&format!(
        "scene S {{\n{body}\n  loop {{ yield }}\n}}\nstart S\n"
    ))
}

/// Whether `k`'s words are placed: each a symbol of its bytes, one after
/// another in order, on one page, past every symbol that is no kernel's,
/// within the memory's end.
fn placed(p: &lir::Program, k: Kernel) -> bool {
    let words = k.words();
    let Some(first) = p.memory.symbol(words[0].0) else {
        return false;
    };
    let mut at = first.address;
    for (name, bytes) in words {
        let s = p
            .memory
            .symbol(name)
            .unwrap_or_else(|| panic!("{name} of {k:?} is missing"));
        assert_eq!((s.address, s.bytes), (at, *bytes), "{name} of {k:?}");
        at += bytes;
    }
    assert_eq!(
        first.address >> 8,
        (at - 1) >> 8,
        "{k:?}'s words cross a page"
    );
    assert!(at <= p.memory.end, "{k:?}'s words pass the memory's end");
    let kernel_word = |n: &str| {
        Kernel::ALL
            .iter()
            .any(|k| k.words().iter().any(|(w, _)| *w == n))
    };
    let others = p.memory.symbols.iter().filter(|s| !kernel_word(&s.name));
    let last = others.map(|s| s.address + s.bytes).max().unwrap_or(0);
    assert!(
        first.address >= last,
        "{k:?}'s words are not past the state"
    );
    true
}

/// The kernels whose words `p` holds.
fn kernels(p: &lir::Program) -> Vec<Kernel> {
    Kernel::ALL.into_iter().filter(|k| placed(p, *k)).collect()
}

#[test]
fn a_shown_literal_places_the_queues_words_alone() {
    let p = scene("  text \"A\" at (0, 0)");
    assert_eq!(kernels(&p), [Kernel::Queue]);
}

/// The trace's `display` is read from the queue's WRAM words, which the
/// layout map names.
#[test]
fn the_layout_maps_display_reads_the_queues_wram_words() {
    let p = scene("  text \"A\" at (0, 0)");
    let layout = ldh_lower::layout_map(&p);
    let display = layout.items.iter().find_map(|i| match i {
        ldh_ir::LayoutItem::Display(d) => Some(d),
        _ => None,
    });
    let names: Vec<String> = (display.expect("a display").iter())
        .map(|(_, f)| match &f.address.base {
            ldh_ir::AddressBase::Symbol(s) => s.clone(),
            other => panic!("{other:?}"),
        })
        .collect();
    assert_eq!(names, ["wShownBacklog", "wShownTear", "wShownBlocked"]);
}

#[test]
fn a_program_drawing_nothing_places_no_kernels_words() {
    let p = scene("  n = 1");
    assert_eq!(kernels(&p), []);
}

#[test]
fn a_cut_places_its_words() {
    let p = scene("  text \"A\" at (0, 0)\n  cut fade 4 { n = 2 }");
    assert_eq!(kernels(&p), [Kernel::Queue, Kernel::Cut]);
}

#[test]
fn a_fixed_point_hole_places_textfixeds_words() {
    let p = scene("  text \"{f:.2}\" at (0, 0)");
    assert_eq!(kernels(&p), [Kernel::Queue, Kernel::TextFixed]);
}

#[test]
fn an_integer_hole_textint_shows_places_textfixeds_words() {
    let p = scene("  text \"{w}\" at (0, 0)");
    assert_eq!(kernels(&p), [Kernel::Queue, Kernel::TextFixed]);
}

#[test]
fn a_u16_hole_places_text16s_words() {
    let p = scene("  text \"{c}\" at (0, 0)");
    assert_eq!(kernels(&p), [Kernel::Queue, Kernel::Text16]);
}

#[test]
fn a_stored_text_shown_places_textstores_words() {
    let p = scene("  text \"{NAMES[n % 2]}\" at (0, 0)");
    assert!(
        kernels(&p).contains(&Kernel::TextStore),
        "{:?}",
        kernels(&p)
    );
}

#[test]
fn a_say_places_the_text_waits_word() {
    let p = scene("  messages rows 4 at row 14\n  await say \"HI\"");
    assert!(kernels(&p).contains(&Kernel::TextWait), "{:?}", kernels(&p));
}

#[test]
fn four_byte_arithmetic_places_math32s_words() {
    let p = scene("  every frame { w = w * (n as u32) }");
    assert_eq!(kernels(&p), [Kernel::Math32]);
    let p = scene("  every frame { f = f / f }");
    assert_eq!(kernels(&p), [Kernel::Math32]);
}

/// canvas_stamp.asm's words are linked by a `stamp` alone, beside the
/// canvas kernel's, on one page like every kernel's.
#[test]
fn a_stamp_places_the_stamp_kernels_words_and_a_plot_does_not() {
    let sheet = lir::SheetArt {
        name: "brush".into(),
        tiles: vec![0xFF; 32],
        width: 8,
        height: 16,
        frames: vec![vec![lir::ArtObject {
            dx: 0,
            dy: 0,
            tile: 0,
            flip_x: false,
            flip_y: false,
        }]],
    };
    let text = |stmt: &str| {
        format!(
            "game P {{ target: dmg, edition: 1 }}\ncanvas pad 16x16\nsprite brush 8x8 (a)\nscene S {{\n  {stmt}\n  loop {{ yield }}\n}}\nstart S\n"
        )
    };
    let lowered = |stmt: &str| {
        let parses = vec![ldh_syntax::check("k.ldh", &text(stmt))];
        let checked = ldh_check::check(&parses);
        ldh_lower::lower_with_art(&checked, std::slice::from_ref(&sheet)).unwrap()
    };
    assert_eq!(
        kernels(&lowered("stamp(pad, brush, 0, 1, 1)")),
        [Kernel::Queue, Kernel::Canvas, Kernel::Stamp]
    );
    assert_eq!(
        kernels(&lowered("plot(pad, 1, 1, 1)")),
        [Kernel::Queue, Kernel::Canvas]
    );
}

#[test]
fn two_byte_arithmetic_places_no_math32_words() {
    let p = scene("  every frame { c = c * (n as u16) / 3 }");
    assert_eq!(kernels(&p), []);
}

/// However much state comes before them, no kernel's words cross a page:
/// math32.asm walks its dividend and remainder with `inc l`.
#[test]
fn no_kernels_words_cross_a_page_whatever_the_state_before_them() {
    for pad in 1..=40 {
        let p = program(&format!(
            "var pad: u8[{pad}] = [for i in 0..{pad}: 0]\nsong tune\ncanvas cv 8x8\nsprite brush 8x8 (a)\ntiles ts (a, b)\nanimtiles swirl (a, b) every 2\nmap m cell 8 tiles ts legend {{ \'.\': a }} \"\"\"\n.\n\"\"\"\nscene S {{\n  map m\n  plot(cv, 0, 0, 1)\n  stamp(cv, brush, 0, 0, 0)\n  text \"{{f:.1}}{{c}}{{NAMES[n % 2]}}\" at (0, 0)\n  \
             every frame {{ w = w * (n as u32) }}\n  cut {{ n = 2 }}\n  goto T\n}}\n\
             scene T {{\n  messages rows 4 at row 14\n  music tune\n  await say \"HI\"\n  loop {{ yield }}\n}}\nstart S\n"
        ));
        assert_eq!(kernels(&p), Kernel::ALL, "pad {pad}");
    }
}

/// A program whose state leaves no room for its kernels' words beside
/// the stack is refused by name. WRAM's state ends on 16-byte steps (the
/// scene union starts on one), so a scene field of each length from 1 to
/// 16 puts the most state that lowers at each distance from the stack,
/// some nearer than math32.asm's 13 bytes.
#[test]
fn kernels_words_past_wram_are_refused_by_name() {
    // Two arrays, since one never crosses WRAMX's first byte.
    let with = |low: u32, high: u32, field: u32, every: &str| {
        let text = format!(
            "{HEAD}var low: u8[{low}] = [for i in 0..{low}: 0]\n\
             var high: u8[{high}] = [for i in 0..{high}: 0]\n\
             scene S {{\n  extra: u8[{field}] = [for i in 0..{field}: 0]\n  \
             every frame {{ {every} }}\n  loop {{ yield }}\n}}\nstart S\n"
        );
        lower_text("p", &text)
    };
    // Two-byte arithmetic links no kernel's words; four-byte, math32's.
    const NARROW: &str = "c = c * (n as u16)";
    const WIDE: &str = "w = w * (n as u32)";
    let most = |fits: &dyn Fn(u32) -> bool| {
        let (mut lo, mut hi) = (1, 4096);
        while hi - lo > 1 {
            let mid = (lo + hi) / 2;
            if fits(mid) { lo = mid } else { hi = mid }
        }
        lo
    };
    let low = most(&|n| with(n, 1, 1, NARROW).is_ok());
    let mut refused = false;
    for field in 1..=16 {
        let high = most(&|n| with(low, n, field, NARROW).is_ok());
        match with(low, high, field, WIDE) {
            Ok(p) => assert!(placed(&p, Kernel::Math32), "field {field}"),
            Err(LowerError::Overrun(o)) => {
                let what = &o.what;
                assert!(
                    what.contains("kernels' words overrun WRAM"),
                    "field {field}: {what}"
                );
                refused = true;
                break;
            }
            Err(e) => panic!("field {field}: {e}"),
        }
    }
    assert!(refused, "no state left math32's words too little room");
}
