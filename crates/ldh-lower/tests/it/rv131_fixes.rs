//! Leaf Xzv78R (review rv131): a `var` holding a reference where a `goto`
//! can end its scene, refused by name until leaf 2pEmZm (Errata 161; the other places it refused where an
//! actor can end keep a generation since question 710 (a): stored_refs.rs;
//! patterns.md Errata 61); a statement spawn into a `recycle` pool, whose
//! replacement was not built then (leaf aDB6to built it); and `/` of a
//! fixed-point value (leaf qwbBR9 built it).

use ldh_lower::LowerError;

use crate::support::lower_text;

fn refused(text: &str, why: &str) {
    match lower_text("p", text) {
        Err(LowerError::Unsupported { what, .. }) => assert!(what.contains(why), "{what}"),
        other => panic!("not refused for {why}: {other:?}"),
    }
}

const HEAD: &str = "game P { target: dmg, edition: 1 }\n";

/// A `var` outlives every scene, so a scene's end leaves its reference
/// stale even in a program with no `kill`. Refused here until leaf
/// 2pEmZm, which empties it at every scene start (patterns.md Errata
/// 161): it lowers, its address among `scene_clears`.
#[test]
fn a_var_holding_a_reference_in_a_program_with_a_goto_lowers_cleared() {
    let p = lower_text(
        "p",
        &format!(
            "{HEAD}var last: Spark? = none\nactor Spark 8x8 {{ v: u8 = 0 }}\npool sparks: Spark[1]\nfn first() -> Spark? {{\n  for s in sparks {{ return s }}\n  return none\n}}\nscene S {{\n  spawn Spark() in sparks\n  on press a {{ goto S }}\n  every frame {{ last = first() }}\n  loop {{ yield }}\n}}\nstart S\n"
        ),
    )
    .expect("it lowers");
    let at = p.memory.symbol("wVar_last").expect("the var").address;
    assert_eq!(p.scene_clears, vec![at]);
}

/// Where no actor can end before its scene does, a scene field's
/// reference cannot go stale, and it still lowers.
#[test]
fn a_scene_field_reference_where_no_actor_ends_lowers() {
    let text = format!(
        "{HEAD}var n: u8 = 0\nactor Spark 8x8 {{ v: u8 = 0 }}\npool sparks: Spark[1]\nfn first() -> Spark? {{\n  for s in sparks {{ return s }}\n  return none\n}}\nproc look() {{\n  if let s = S.last {{ n = s.v }}\n}}\nscene S {{\n  last: Spark?\n  spawn Spark(v: 3) in sparks\n  on press a {{ goto S }}\n  every frame {{\n    last = first()\n    look()\n  }}\n  loop {{ yield }}\n}}\nstart S\n"
    );
    if let Err(e) = lower_text("p", &text) {
        panic!("refused: {e}");
    }
}

/// 04 ▸ 3's replacement of a full pool's oldest member was refused here
/// until leaf aDB6to built it (recycle_spawns.rs; ldh-oracle
/// recycle_rom.rs compares it with the interpreter): the scene's spawn now
/// lowers.
#[test]
fn a_statement_spawn_into_a_recycle_pool_lowers() {
    let text = format!(
        "{HEAD}actor Spark 8x8 {{ v: u8 = 0 }}\npool sparks: Spark[1] recycle\nscene S {{\n  every frame {{ spawn Spark() in sparks }}\n  loop {{ yield }}\n}}\nstart S\n"
    );
    if let Err(e) = lower_text("p", &text) {
        panic!("refused: {e}");
    }
}

/// `fx` and `px` division (04 §6: the dividend shifted by its fraction
/// bits) had no row in ldh-gb and was refused here; leaf qwbBR9 lowers it
/// as math32.asm's quotient (patterns.md Errata 154; ldh-oracle
/// lang_arith.rs compares it with the interpreter).
#[test]
fn a_fixed_point_division_lowers() {
    let text = format!(
        "{HEAD}var a: fx = 1.5\nvar b: fx = 0.5\nscene S {{\n  every frame {{ a = a / b }}\n  loop {{ yield }}\n}}\nstart S\n"
    );
    if let Err(e) = lower_text("p", &text) {
        panic!("refused: {e}");
    }
}
