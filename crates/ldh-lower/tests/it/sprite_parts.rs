//! Sprite parts on the ROM (04 §7 ▸ Sprite parts; leaf 1gx7cK): a
//! parted sprite draws its slots under its look, kept in WRAM, one byte a
//! part for the sprite (the look belongs to the sprite, not an actor); a
//! part's read is that byte, an assignment `Op::PartSet` (the runtime's
//! stream), and `pending` `Op::PartPending`. Which scenes hold a sprite is
//! one function both executors' hosts read ([`ldh_lower::holds`],
//! question 803 (a)).

use ldh_ir::lir::{self, Op};

use crate::support::lower_text;

const HEAD: &str = "game P { target: dmg, edition: 1 }\n\
     sprite lead 8x16 (rest) part who (a, b) part hat from \"h.png\" (bare, wide)\n\
     actor Singer 8x16 sprite lead { }\nvar n: u8 = 0\nvar p: bool = false\n";

fn lowered(body: &str) -> lir::Program {
    let src = format!("{HEAD}scene S {{\n  spawn Singer\n{body}  loop {{ yield }}\n}}\nstart S\n");
    lower_text("p", &src).expect("lowers")
}

fn ops(p: &lir::Program) -> Vec<&Op> {
    p.scripts
        .iter()
        .flat_map(|s| &s.blocks)
        .flat_map(|b| &b.ops)
        .collect()
}

/// The look's word: the parts' bytes, then each part's tiles left, then
/// the reload flag.
fn look_word(p: &lir::Program) -> &lir::Symbol {
    p.memory
        .symbols
        .iter()
        .find(|s| s.name == "wLook_lead")
        .expect("the look's word")
}

#[test]
fn a_parts_assignment_lowers_to_a_part_set() {
    let p = lowered("  lead.hat = .wide\n");
    let w = look_word(&p);
    assert_eq!(w.bytes, 5, "two parts, two counts, the reload flag");
    let set = ops(&p)
        .into_iter()
        .find_map(|op| match op {
            Op::PartSet {
                sprite,
                part,
                look,
                value,
            } => Some((*sprite, *part, *look, value.clone())),
            _ => None,
        })
        .expect("a PartSet");
    assert_eq!((set.0, set.1, set.2), (0, 1, w.address + 1));
    assert!(
        matches!(set.3, lir::Operand::Imm { value: 1, .. }),
        "{:?}",
        set.3
    );
}

#[test]
fn a_parts_read_is_its_look_byte() {
    let p = lowered("  n = lead.who as u8\n");
    let w = look_word(&p).address;
    let reads = ops(&p).into_iter().any(|op| {
        matches!(op, Op::Copy { src: lir::Operand::Abs { address, .. }, .. }
            | Op::Cast { src: lir::Operand::Abs { address, .. }, .. } if *address == w)
    });
    assert!(reads, "{:?}", ops(&p));
}

#[test]
fn a_number_converts_to_a_variant_and_assigns() {
    let p = lowered("  n = 1\n  lead.hat = n as lead.Hat\n");
    assert!(ops(&p).iter().any(|op| matches!(op, Op::PartSet { .. })));
}

#[test]
fn pending_lowers_to_a_part_pending() {
    let p = lowered("  p = lead.pending\n");
    assert!(
        ops(&p)
            .iter()
            .any(|op| matches!(op, Op::PartPending { sprite: 0, .. })),
        "{:?}",
        ops(&p)
    );
}

/// A parted sprite no statement reads or assigns lowers, its word kept.
/// Leaf h22o4w: the layout map places each part's byte of the look as
/// the record's `stream.sprites.<sprite>.variants.<part>` (06 ▸ Trace
/// format ▸ Streaming in the trace), an enum of the part's variants, so
/// `ldh test --on rom` compares a part as it compares a var.
#[test]
fn the_layout_places_each_parts_byte_as_its_variant() {
    let p = lowered("");
    let w = look_word(&p).address;
    let layout = ldh_lower::layout_map(&p);
    let field = |path: &str| {
        layout.items.iter().find_map(|i| match i {
            ldh_ir::LayoutItem::Field { path: q, spec } if q == path => {
                Some((spec.address.clone(), spec.ty.to_string()))
            }
            _ => None,
        })
    };
    let at = ldh_ir::Address::absolute;
    assert_eq!(
        field("stream.sprites.lead.variants.who"),
        Some((at(w), "enum:a,b".to_owned()))
    );
    assert_eq!(
        field("stream.sprites.lead.variants.hat"),
        Some((at(w + 1), "enum:bare,wide".to_owned()))
    );
}

#[test]
fn a_parted_sprite_alone_lowers() {
    let p = lowered("");
    look_word(&p);
}

/// A program with no parted sprite keeps no look word, so no other
/// program's addresses move.
#[test]
fn no_parts_no_look_word() {
    let src = "game P { target: dmg, edition: 1 }\nscene S {\n  loop { yield }\n}\nstart S\n";
    let p = lower_text("p", src).expect("lowers");
    assert!(!p.memory.symbols.iter().any(|s| s.name.starts_with("wLook")));
}

fn holds(src: &str) -> std::collections::BTreeSet<(String, String)> {
    let parses = vec![ldh_syntax::check("h.ldh", src)];
    let checked = ldh_check::check(&parses);
    ldh_lower::holds(&checked).expect("holds")
}

/// A scene holds a sprite where its code, or code it reaches, spawns a
/// kind showing it, alive or not (04 §7 ▸ Sprite parts: "it declares an
/// actor or a pool that shows it"); a scene that spawns none does not.
#[test]
fn holds_names_the_scenes_whose_spawns_show_a_parted_sprite() {
    let src = format!(
        "{HEAD}actor Boss 8x16 sprite lead {{ }}\npool band: Singer[2]\n\
         scene S {{\n  spawn Singer in band\n  loop {{ yield }}\n}}\n\
         scene T {{\n  loop {{ yield }}\n}}\n\
         scene U {{\n  spawn Boss\n  loop {{ yield }}\n}}\nstart S\n"
    );
    let h = holds(&src);
    let want = [("S", "lead"), ("U", "lead")]
        .map(|(s, a)| (s.to_owned(), a.to_owned()))
        .into_iter()
        .collect();
    assert_eq!(h, want);
}

/// Only parted sprites are named: a plain sprite's scenes are no stream's.
#[test]
fn holds_leaves_out_unparted_sprites() {
    let src = "game P { target: dmg, edition: 1 }\nsprite dot 8x16 (a)\n\
               actor D 8x16 sprite dot { }\nscene S {\n  spawn D\n  loop { yield }\n}\nstart S\n";
    assert!(holds(src).is_empty());
}
