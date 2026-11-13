//! More expression forms that kept corpus programs from a typed AST (leaf
//! Gq9lnJ, agent gap68), each built as 03/04/05 state it.

use super::core_elab_stmts::{probe, refused, typed};

#[track_caller]
fn has(t: &str, want: &str) {
    assert!(t.contains(want), "wanted {want} in:\n{t}");
}

#[test]
fn a_compound_write_through_an_index_named_by_a_name_reads_the_array() {
    // round3-battle.ldh's `party[who].mp -= 4`: the hidden copy of the
    // place reads `party`, not the index's name.
    let t = typed(
        "record Member { hp: u8, mp: u8 }\nvar party: Member[2]\nproc spend(who: party.Index, i: u8) {\n  party[who].mp -= 4\n  party[i].hp += 1\n}",
    );
    has(&t, "party[who].mp = (party[who].mp - 4u8");
    has(&t, "party[i].hp = (party[i].hp + 1u8");
}

const SPELLS: &str = "record Spell { name: text, mp: u8 }\ntable spells: Spell (name, mp) {\n  FIRE: \"FIRE\" 4\n  HEAL: \"HEAL\" 3\n}\n";

#[test]
fn a_table_subscript_reads_its_row_record() {
    // 03 ▸ Tables: `foe_kinds[i].atk`, by the table's own row or an
    // integer (round3-battle.ldh's `spells[sp].mp`).
    let t = typed(&format!(
        "{SPELLS}fn cost(sp: spells.Row, j: u8) -> u8 {{\n  return spells[sp].mp + spells[j].mp\n}}"
    ));
    has(&t, "spells[sp].mp");
    has(&t, "spells[j].mp");
}

#[test]
fn a_tables_literal_index_is_an_integer() {
    // A literal never makes a row (03 ▸ Tables), and today's checker reads
    // `items[0].name` (rv18's probes) as an integer index.
    let t = typed(&format!("{SPELLS}var probe: Spell = spells[0]"));
    has(&t, "spells[0u8]");
}

#[test]
fn a_table_subscript_by_another_tables_row_is_a_mismatch() {
    // 03 ▸ Tables, question 332.
    let d = refused(&format!(
        "{SPELLS}table other: Spell (name, mp) {{\n  A: \"A\" 1\n}}\nfn cost(r: other.Row) -> u8 {{\n  return spells[r].mp\n}}"
    ));
    assert!(d.starts_with("D-TYPE-MISMATCH"), "{d}");
    assert!(d.contains("spells.Row"), "{d}");
}

const LEVEL: &str = "tiles level_tiles (empty, wall, door_open)\ntiles other (rock)\nmap level cell 8 ram legend { '.': empty, '#': wall } \"\"\"\n.#\n\"\"\"\n";

#[test]
fn settiles_tile_is_a_kind_of_its_maps_tileset() {
    // 05 ▸ settile(m: map, x: i16, y: i16, tile): `tile` is a kind of the
    // map's tileset (plat.ldh's `settile(level, 19, 11, level_tiles.door_open)`).
    let t = typed(&format!(
        "{LEVEL}proc open() {{\n  settile(level, 19, 11, level_tiles.door_open)\n}}"
    ));
    has(&t, "settile(level, 19i16, 11i16, level_tiles.door_open)");
}

#[test]
fn settile_of_another_tilesets_kind_is_a_mismatch() {
    let d = refused(&format!(
        "{LEVEL}proc open() {{\n  settile(level, 19, 11, other.rock)\n}}"
    ));
    assert!(d.starts_with("D-TYPE-MISMATCH"), "{d}");
    assert!(d.contains("level_tiles.Tile"), "{d}");
}

#[test]
fn tile_at_is_a_kind_of_its_maps_tileset() {
    // 05 ▸ tile_at: "the cell's current tile kind, of the map's tileset's
    // type" (platformer.ldh's `tile_at(level, 19, 11) == level_tiles.door_open`).
    let t = typed(&format!(
        "{LEVEL}fn is_open() -> bool {{\n  let k = tile_at(level, 19, 11)\n  return k == level_tiles.door_open\n}}"
    ));
    has(&t, "let k: level_tiles.Tile = tile_at(level, 19i16, 11i16)");
}

const SHOTS: &str = "protocol Projectile { vel: vel2 }\nactor Shot: Projectile 8x8 {\n  vel: vel2 = (0, 0)\n}\nactor Rock 8x8 {\n  hp: u8 = 1\n}\npool shots: Shot[4]\npool rocks: Rock[2]\n";

#[test]
fn a_pool_parameter_of_a_protocol_walks_its_conformers() {
    // 03 ▸ Pool parameters: `into: pool Projectile`, walked by `for` with
    // the protocol's fields, and killed through (05-kernel-shmup.L135).
    let t = typed(&format!(
        "{SHOTS}proc advance(into: pool Projectile) {{\n  for b in into {{\n    b.pos += b.vel\n    kill b\n  }}\n}}\nproc tick() {{\n  advance(shots)\n}}"
    ));
    has(&t, "into: pool Projectile");
    has(&t, "advance(shots)");
}

#[test]
fn a_pool_parameter_of_actor_takes_any_pool() {
    // 03 ▸ Pool parameters: "`pool Actor` takes any pool".
    let t = typed(&format!(
        "{SHOTS}proc cull(into: pool Actor) {{\n  for b in into {{\n    kill b\n  }}\n}}\nproc tick() {{\n  cull(shots)\n  cull(rocks)\n}}"
    ));
    has(&t, "into: pool Actor");
    has(&t, "cull(rocks)");
}

#[test]
fn a_pool_parameter_of_a_kind_takes_its_pool() {
    let t = typed(&format!(
        "{SHOTS}fn live(into: pool Rock) -> bool {{\n  return any(into, it.hp > 0)\n}}\nfn probe() -> bool {{\n  return live(rocks)\n}}"
    ));
    has(&t, "into: pool Rock");
}

#[test]
fn a_pool_of_a_kind_that_does_not_conform_is_a_mismatch() {
    // 03 ▸ Pool parameters: "a pool of another kind is D-TYPE-MISMATCH".
    let d = refused(&format!(
        "{SHOTS}proc advance(into: pool Projectile) {{\n  for b in into {{\n    kill b\n  }}\n}}\nproc tick() {{\n  advance(rocks)\n}}"
    ));
    assert!(d.starts_with("D-TYPE-MISMATCH"), "{d}");
    assert!(d.contains("pool Projectile"), "{d}");
}

#[test]
fn a_pool_parameter_of_a_type_no_declaration_gives_is_unknown() {
    // ThirtyFirstRound.a_pool_type_takes_a_path: `pool foes.Foe` with no
    // `foes`, as `x: foes.Index` is refused (symbols.rs ▸ resolve_type).
    let p = probe("proc cull(into: pool foes.Foe) {\n}");
    assert!(p.defects.is_empty(), "{:?}", p.defects);
    assert_eq!(p.diags.len(), 1, "{:?}", p.diags);
    assert!(p.diags[0].starts_with("D-UNKNOWN-NAME"), "{:?}", p.diags);
}

const LEAD: &str = "sprite lead 32x32 from \"lead.png\" (rest, sing)\n  part who (froggy, mimi, moss)\n  part trick from \"t.png\" (plain, shades)\n";

#[test]
fn a_sprite_part_is_a_place_of_its_parts_enum() {
    // 03 ▸ A sprite's parts: `lead.trick = .shades`, `x as lead.Who`
    // (05-kernel-sequencer.L115), and the part read back.
    let t = typed(&format!(
        "{LEAD}proc wear(n: u8) {{\n  lead.trick = .shades\n  lead.who = min(n, 2) as lead.Who\n  let t = lead.trick\n  let same = lead.who == .mimi\n}}"
    ));
    has(&t, "lead.trick = lead.Trick.shades");
    has(&t, "let t: lead.Trick = lead.trick");
    has(&t, "enum lead.Who");
}

#[test]
fn a_parted_sprites_pending_is_a_read_only_bool() {
    // 03 ▸ A sprite's parts: "The sprite also has a read-only pending".
    let t = typed(&format!(
        "{LEAD}proc probe() {{\n  let p = lead.pending\n}}"
    ));
    has(&t, "let p: bool = lead.pending");
    let d = refused(&format!("{LEAD}proc probe() {{\n  lead.pending = true\n}}"));
    assert!(d.starts_with("D-BUILTIN-READONLY"), "{d}");
}

#[test]
fn a_variant_its_part_lacks_is_unknown() {
    let d = refused(&format!("{LEAD}proc wear() {{\n  lead.trick = .fedora\n}}"));
    assert!(d.starts_with("D-UNKNOWN-NAME"), "{d}");
}

#[test]
fn clear_takes_a_layer() {
    // `clear(fixed)` (rpg.ldh, shmup.ldh, 01's race), `clear(bg)` (08's
    // remedy of W-SCENE-INHERITS-SCREEN): a statement with no value.
    let t = typed("proc wipe() {\n  clear(fixed)\n  clear(bg)\n}");
    has(&t, "clear(fixed)");
    has(&t, "clear(bg)");
}

#[test]
fn clear_of_anything_but_a_layer_is_a_mismatch() {
    let d = refused("proc wipe() {\n  clear(x)\n}");
    assert!(d.starts_with("D-TYPE-MISMATCH"), "{d}");
    assert!(d.contains("bg or fixed"), "{d}");
}

#[test]
fn rand_takes_exactly_two_arguments() {
    // Review rv50 S4: 02, 03 and 05 only ever give `rand(a, b)`; another
    // count is D-ARG-COUNT, in its catalog wording.
    for (src, passes) in [("rand(1)", "1"), ("rand(1, 2, 3)", "3")] {
        let d = refused(&format!("proc go() {{\n  x = {src}\n}}"));
        assert!(
            d.starts_with(&format!(
                "D-ARG-COUNT [{src}] rand takes 2 arguments; this call passes {passes}"
            )),
            "{d}"
        );
    }
}

#[test]
fn a_std_modules_table_is_a_value_as_a_programs_is() {
    // 05-kernel-sequencer.L115's `sequencer.keys[k].name`.
    let t = typed(
        "use std.sequencer\nfn key_name(k: u8) -> text {\n  return sequencer.keys[k].name\n}",
    );
    has(&t, "sequencer.keys[k].name");
}

#[test]
fn a_table_is_an_array_of_its_row_records() {
    // 03 ▸ Tables: "a ROM array of records"; today's checker passes a
    // table where an array of its records is expected.
    let t = typed(&format!(
        "{SPELLS}fn total(xs: Spell[2]) -> u8 {{\n  return xs[0].mp\n}}\nfn all_mp() -> u8 {{\n  return total(spells)\n}}"
    ));
    has(&t, "total(spells)");
}
