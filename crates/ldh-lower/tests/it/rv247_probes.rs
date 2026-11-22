//! Review rv247's probes of the scene union's page realignment (commit
//! e47c0d29; program.rs ▸ lower, statics.rs ▸ UnionAlign). Each asserts
//! what the rule requires (06 ▸ Memory layout ▸ Placement inside the
//! scene union), so a red probe is a finding.

use crate::support::{lower_text, scene};

/// A 90-byte scene record behind `pad` bytes of statics, in a program
/// whose one statement stages six texts at once, so the text layout's
/// second pass grows the statics by two staging values (text_store.rs ▸
/// STAGES) after the first pass has judged the union's start.
fn staged(pad: u16) -> String {
    format!(
        "game P {{ target: dmg, edition: 1 }}\n\
         var pad: u8[{pad}]\n\
         var got: u8 = 0\n\
         var who: text = \"BO\"\n\
         var last: text = \"\"\n\
         proc six(a: text, b: text, c: text, d: text, e: text, f: text) {{\n  \
           last = a\n  last = b\n  last = c\n  last = d\n  last = e\n  last = f\n  \
           if got > 250 {{ goto T }}\n\
         }}\n\
         scene T {{\n  loop {{ yield }}\n}}\n\
         scene Big {{\n  \
           cells: u8[88]\n  \
           loop {{\n    \
             let d = got\n    \
             six(\"a{{d}}{{d}}{{d}}{{d}}{{d}}{{d}}{{d}}{{d}}{{d}}{{d}}{{d}}{{d}}{{d}}{{d}}{{d}}{{d}}\", \"b{{d}}{{d}}{{d}}{{d}}{{d}}{{d}}{{d}}{{d}}{{d}}{{d}}{{d}}{{d}}{{d}}{{d}}{{d}}{{d}}\", \"c{{d}}{{d}}{{d}}{{d}}{{d}}{{d}}{{d}}{{d}}{{d}}{{d}}{{d}}{{d}}{{d}}{{d}}{{d}}{{d}}\", \"d{{d}}{{d}}{{d}}{{d}}{{d}}{{d}}{{d}}{{d}}{{d}}{{d}}{{d}}{{d}}{{d}}{{d}}{{d}}{{d}}\", \"e{{d}}{{d}}{{d}}{{d}}{{d}}{{d}}{{d}}{{d}}{{d}}{{d}}{{d}}{{d}}{{d}}{{d}}{{d}}{{d}}\", \"f{{d}}{{d}}{{d}}{{d}}{{d}}{{d}}{{d}}{{d}}{{d}}{{d}}{{d}}{{d}}{{d}}{{d}}{{d}}{{d}}\")\n    \
             cells[87] = cells[87] + 1\n    got = cells[87]\n    yield\n  }}\n\
         }}\n\
         start Big\n"
    )
}

/// The end of the statics: the last byte below the union, plus one.
fn statics_end(p: &ldh_ir::lir::Program) -> u16 {
    p.memory
        .symbols
        .iter()
        .filter(|s| s.address < p.memory.union_start)
        .map(|s| s.address + s.bytes)
        .max()
        .unwrap_or(0)
}

/// Every start lowers with the record on one page, and the union moves to
/// a page only where the 16-byte start after the final statics would put
/// the record across one ("a union that fits keeps its start").
#[test]
fn rv247_a_union_judged_on_a_stale_text_layout_keeps_its_start() {
    let mut moved_needlessly = Vec::new();
    let mut realigned = 0;
    for pad in 1..=300u16 {
        let p = lower_text("p", &staged(pad)).unwrap_or_else(|e| panic!("pad {pad}: {e:?}"));
        let stage = p.memory.symbols.iter().find(|s| s.name.contains("Stage"));
        assert!(
            stage.is_some_and(|s| s.bytes >= 6 * 16),
            "pad {pad}: the probe stages no more than four: {stage:?} {:?}",
            p.memory
                .symbols
                .iter()
                .map(|s| (&s.name, s.bytes))
                .collect::<Vec<_>>()
        );
        let s = scene(&p, "Big");
        let (first, last) = (s.record, s.record + s.record_size - 1);
        assert_eq!(first / 256, last / 256, "pad {pad}");
        let owner = statics_end(&p).div_ceil(16) * 16;
        if p.memory.union_start != owner {
            realigned += 1;
            let fits = owner % 256 + s.record_size <= 256;
            if fits {
                moved_needlessly.push((pad, owner, p.memory.union_start));
            }
        }
    }
    assert!(realigned > 0, "the sweep never realigns");
    assert!(
        moved_needlessly.is_empty(),
        "unions moved to a page though the 16-byte start fits \
         (pad, 16-byte start, start): {moved_needlessly:x?}"
    );
}

/// No reference game's union is on a page it did not need.
#[test]
fn rv247_no_reference_union_is_realigned_needlessly() {
    let mut out = Vec::new();
    for path in [
        "fixtures/programs/pong.ldh",
        "fixtures/programs/plat.ldh",
        "examples/pong/pong.ldh",
        "examples/platformer/platformer.ldh",
        "examples/sokoban/sokoban.ldh",
        "examples/scroller/scroller.ldh",
        "examples/adventure/adventure.ldh",
        "examples/rpg/rpg.ldh",
    ] {
        let file = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../..")
            .join(path);
        let Ok(source) = std::fs::read_to_string(&file) else {
            out.push(format!("{path}: missing"));
            continue;
        };
        let parses = vec![ldh_syntax::check(path, &source)];
        let checked = ldh_check::check(&parses);
        let p = match ldh_lower::lower(&checked) {
            Ok(p) => p,
            Err(e) => {
                out.push(format!("{path}: unlowered: {e}"));
                continue;
            }
        };
        let owner = statics_end(&p).div_ceil(16) * 16;
        let biggest = p.scenes.iter().map(|s| s.record_size).max().unwrap_or(0);
        out.push(format!(
            "{path}: start {:#06x}, 16-byte {owner:#06x}, biggest {biggest}",
            p.memory.union_start
        ));
        if p.memory.union_start != owner {
            assert!(
                owner % 256 + biggest > 256,
                "{path}: moved from {owner:#06x} to {:#06x} with a {biggest}-byte arm",
                p.memory.union_start
            );
        }
    }
    eprintln!("{}", out.join("\n"));
}

/// Six text `var`s whose bytes grow with the copies' bytes the first pass
/// learns (text_store.rs ▸ text_bytes), with no staging value: the first
/// pass judges the union on statics about 100 bytes short.
fn copied(pad: u16) -> String {
    let holes = "{d}".repeat(16);
    format!(
        "game P {{ target: dmg, edition: 1 }}\n\
         var pad: u8[{pad}]\n\
         var got: u8 = 0\n\
         var n1: text = \"\"\nvar n2: text = \"\"\nvar n3: text = \"\"\n\
         var n4: text = \"\"\nvar n5: text = \"\"\nvar n6: text = \"\"\n\
         scene Big {{\n  \
           cells: u8[88]\n  \
           loop {{\n    \
             let d = got\n    \
             n1 = \"{holes}\"\n    \
             cells[87] = cells[87] + 1\n    got = cells[87]\n    yield\n  }}\n\
         }}\n\
         start Big\n"
    )
}

#[test]
fn rv247_a_union_judged_before_the_copies_are_learned_keeps_its_start() {
    let mut moved_needlessly = Vec::new();
    let mut realigned = 0;
    for pad in 1..=300u16 {
        let p = lower_text("p", &copied(pad)).unwrap_or_else(|e| panic!("pad {pad}: {e:?}"));
        let n1 = p.memory.symbols.iter().find(|s| s.name == "wVar_n1");
        assert!(n1.is_some_and(|s| s.bytes >= 16), "pad {pad}: {n1:?}");
        let s = scene(&p, "Big");
        let (first, last) = (s.record, s.record + s.record_size - 1);
        assert_eq!(first / 256, last / 256, "pad {pad}");
        let owner = statics_end(&p).div_ceil(16) * 16;
        if p.memory.union_start != owner {
            realigned += 1;
            if owner % 256 + s.record_size <= 256 {
                moved_needlessly.push((pad, owner, p.memory.union_start));
            }
        }
    }
    assert!(realigned > 0, "the sweep never realigns");
    assert!(
        moved_needlessly.is_empty(),
        "unions moved to a page though the 16-byte start fits \
         (pad, 16-byte start, start): {moved_needlessly:x?}"
    );
}
