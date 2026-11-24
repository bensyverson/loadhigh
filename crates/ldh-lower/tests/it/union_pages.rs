//! Leaf BvPSPT: a scene record no wider than a page never crosses one
//! (06 ▸ Memory layout ▸ Placement inside the scene union). The union
//! starts on the 16-byte boundary after the statics; where the biggest
//! scene arm would cross a page from there, the union starts on the next
//! page instead. `examples/rpg`'s `Overworld` (90 bytes) met it at
//! `$CEC0`. A record wider than a page has no layout yet, and its refusal
//! names the scene.

use ldh_lower::LowerError;

use crate::support::{lower_text, scene};

/// A 90-byte scene record behind `pad` bytes of statics.
fn padded(pad: u16) -> String {
    format!(
        "game P {{ target: dmg, edition: 1 }}\n\
         var pad: u8[{pad}]\n\
         var got: u8 = 0\n\
         scene Big {{\n  \
           cells: u8[88]\n  \
           loop {{\n    cells[87] = cells[87] + 1\n    got = cells[87]\n    yield\n  }}\n\
         }}\n\
         start Big\n"
    )
}

#[test]
fn a_scene_record_lowers_from_every_union_start() {
    let (mut realigned, mut kept) = (0, 0);
    for pad in (1..=256).step_by(16) {
        let p = lower_text("p", &padded(pad)).unwrap_or_else(|e| panic!("pad {pad}: {e:?}"));
        let s = scene(&p, "Big");
        assert!(s.record_size >= 89, "pad {pad}: {} bytes", s.record_size);
        let (first, last) = (s.record, s.record + s.record_size - 1);
        assert_eq!(
            first / 256,
            last / 256,
            "pad {pad}: {first:#06x}..={last:#06x}"
        );
        assert_eq!(s.record, p.memory.union_start, "pad {pad}");
        assert!(p.memory.union_start.is_multiple_of(16), "pad {pad}");
        if p.memory.union_start.is_multiple_of(256) {
            realigned += 1;
        } else {
            kept += 1;
        }
    }
    // The sweep reaches starts the record would cross a page from, and a
    // union that fits keeps its 16-byte start, so no reference game's
    // layout moves.
    assert!(
        realigned > 0 && kept > 0,
        "{realigned} realigned, {kept} kept"
    );
}

#[test]
fn a_scene_record_past_a_page_names_the_scene() {
    let text = "game P { target: dmg, edition: 1 }\n\
                scene Huge {\n  cells: u8[300]\n  loop { yield }\n}\n\
                start Huge\n";
    match lower_text("p", text) {
        Err(LowerError::Unsupported { what, at }) => {
            assert!(what.contains("scene record"), "{what}");
            assert!(at.ends_with(":2"), "{at:?}");
        }
        other => panic!("not refused: {other:?}"),
    }
}
