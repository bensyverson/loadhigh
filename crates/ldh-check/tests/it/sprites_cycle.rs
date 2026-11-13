//! Sprite cycling and the object table (04 §7 ▸ Sprites; rulings ▸
//! Thirty-first round 2; 03 ▸ hardware limits): `sprites cycle keep K, …`
//! names kinds (D-UNKNOWN-NAME otherwise), their capacities × objects per
//! sprite over the table's 40 is D-CYCLE-KEEP-OVER and over a line's 10
//! W-CYCLE-KEEP-LINE, and a scene with no cycle whose capacities can exceed
//! the table is W-OAM-OVERSUBSCRIBED. Declaration checks, so today's
//! checker's alone (src/shadow.rs).

fn parse(src: &str) -> [ldh_syntax::Parse; 1] {
    let p = ldh_syntax::check("t.ldh", src);
    assert!(p.errors().is_empty(), "{:?}\n{src}", p.errors());
    [p]
}

/// Today's checker's diagnostics: `CODE [text at the primary span] message | remedy`.
fn today(src: &str) -> Vec<String> {
    let parses = parse(src);
    ldh_check::check(&parses)
        .diagnostics
        .iter()
        .map(|d| {
            let at = src[d.primary.start..d.primary.end].trim();
            let remedy = d.remedy.as_deref().unwrap_or("");
            format!("{} [{at}] {} | {remedy}", d.code.name(), d.message)
        })
        .collect()
}

// Objects per sprite: a 16x16 frame is 2 objects in 8×16 mode, 32x32 is
// 8, 8x8 is 1, 8x24 is 2 (09 ▸ Metasprites).
const HEAD: &str = "sprite ship 16x16 (a)
sprite boss 32x32 (a)
sprite dot 8x8 (a)
sprite bar 8x24 (a)
actor Ship 16x16 sprite ship {}
actor Boss 32x32 sprite boss {}
actor Option 16x16 sprite ship {}
actor Guard 16x16 sprite ship {}
actor Shot 8x8 sprite dot {}
actor Post 8x24 sprite bar {}
actor Brain 8x8 {}
pool guards: Guard[18]
pool shots: Shot[16]
pool posts: Post[3]
pool brains: Brain[30]
";

fn scene(body: &str) -> String {
    format!("{HEAD}scene Stage {{\n{body}\n}}\nstart Stage\n")
}

#[test]
fn a_kept_name_no_kind_has_is_unknown() {
    assert_eq!(
        today(&scene("  sprites cycle keep Shp")),
        [
            "D-UNKNOWN-NAME [Shp] Shp is not declared; nearest: Ship | declare it, or fix the spelling"
        ]
    );
}

#[test]
fn a_kept_pool_or_sprite_is_no_kind() {
    // 04 §7: "A kind named by `keep` must be a kind (D-UNKNOWN-NAME)",
    // as `raster` names only a band (raster.rs).
    let d = today(&scene("  sprites cycle keep guards, ship"));
    assert_eq!(d.len(), 2, "{d:?}");
    assert!(
        d[0].starts_with("D-UNKNOWN-NAME [guards] guards is not declared"),
        "{d:?}"
    );
    assert!(
        d[1].starts_with("D-UNKNOWN-NAME [ship] ship is not declared"),
        "{d:?}"
    );
}

#[test]
fn kept_kinds_over_the_table_are_refused() {
    // 08's own example: Boss 8 + pool guards 18 × 2 = 44.
    assert_eq!(
        today(&scene("  sprites cycle keep Boss, Guard")),
        [
            "D-CYCLE-KEEP-OVER [sprites cycle keep Boss, Guard] scene Stage keeps 44 objects (Boss 8, pool guards 18 × 2); the object table holds 40 | keep fewer kinds, or shrink a kept pool"
        ]
    );
}

#[test]
fn kept_kinds_over_a_line_are_warned() {
    assert_eq!(
        today(&scene("  sprites cycle keep Ship, Boss, Option")),
        [
            "W-CYCLE-KEEP-LINE [sprites cycle keep Ship, Boss, Option] scene Stage keeps 12 objects (Ship 2, Boss 8, Option 2); a line shows 10, so a kept sprite can still drop out | keep 10 objects or fewer to guarantee they never flicker"
        ]
    );
}

#[test]
fn kept_kinds_a_line_holds_are_clean() {
    // Exactly 10, the static meaning of "never flickers"; a kind with no
    // sprite keeps no object.
    assert_eq!(
        today(&scene("  sprites cycle keep Ship, Boss, Brain")),
        Vec::<String>::new()
    );
}

#[test]
fn a_tall_sprite_counts_each_row_of_objects() {
    // 8x24 is two objects stacked: pool posts 3 × 2 = 6, plus Boss 8.
    let d = today(&scene("  sprites cycle keep Post, Boss"));
    assert_eq!(d.len(), 1, "{d:?}");
    assert!(
        d[0].starts_with("W-CYCLE-KEEP-LINE [sprites cycle keep Post, Boss] scene Stage keeps 14 objects (pool posts 3 × 2, Boss 8)"),
        "{d:?}"
    );
}

#[test]
fn a_kind_kept_twice_counts_once() {
    assert_eq!(
        today(&scene("  sprites cycle keep Boss, Boss")),
        Vec::<String>::new()
    );
}

const CROWD: &str = "  spawn Ship(pos: (1, 1))\n  spawn Guard() in guards else { return }\n  spawn Shot() in shots else { return }";

#[test]
fn a_scene_that_can_show_more_than_the_table_is_warned() {
    // Ship 2 + pool guards 18 × 2 + pool shots 16 × 1 = 54, in the kinds'
    // declaration order, at the scene's name.
    assert_eq!(
        today(&scene(CROWD)),
        [
            "W-OAM-OVERSUBSCRIBED [Stage] scene Stage can show 54 objects at once (Ship 2, pool guards 18 × 2, pool shots 16 × 1); OAM holds 40 | shrink a pool, or declare sprites cycle in the scene so the excess takes turns"
        ]
    );
}

#[test]
fn a_scene_that_declares_a_cycle_is_not_warned() {
    // 05-kernel-shmup ▸ Sprite cycling: "W-OAM-OVERSUBSCRIBED does not fire
    // for a scene that declares it".
    assert_eq!(
        today(&scene(&format!("  sprites cycle\n{CROWD}"))),
        Vec::<String>::new()
    );
    assert_eq!(
        today(&scene(&format!("  sprites cycle keep Ship\n{CROWD}"))),
        Vec::<String>::new()
    );
}

#[test]
fn a_scene_within_the_table_is_not_warned() {
    // Thirty brains show nothing; Ship 2 + pool posts 3 × 2 = 8.
    assert_eq!(
        today(&scene(
            "  spawn Ship(pos: (1, 1))\n  spawn Post() in posts else { return }\n  spawn Brain() in brains else { return }"
        )),
        Vec::<String>::new()
    );
}

#[test]
fn a_pool_passed_to_a_callee_counts_in_the_scene() {
    // 03 ▸ Pool parameters: the facts' "spawns into" parameter n is
    // attributed at each call to the pool passed, so the OAM bound sees
    // through the call.
    let src = format!(
        "{HEAD}proc fire(into: pool Actor) {{\n  for b in into {{\n    b.visible = true\n  }}\n}}\nscene Stage {{\n  spawn Guard() in guards else {{ return }}\n  fire(shots)\n}}\nstart Stage\n"
    );
    let d = today(&src);
    assert_eq!(d.len(), 1, "{d:?}");
    assert!(
        d[0].starts_with("W-OAM-OVERSUBSCRIBED [Stage] scene Stage can show 52 objects at once (pool guards 18 × 2, pool shots 16 × 1)"),
        "{d:?}"
    );
}
