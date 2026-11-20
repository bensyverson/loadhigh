//! Sprite cycling and the object table (04 §7 ▸ Sprites; rulings ▸
//! Thirty-first round 2; 03 ▸ hardware limits): `sprites cycle keep K, …`
//! names kinds (D-UNKNOWN-NAME otherwise), their capacities × objects per
//! sprite over the table's 40 is D-CYCLE-KEEP-OVER and over a line's 10
//! W-CYCLE-KEEP-LINE, and a scene with no cycle whose capacities can exceed
//! the table is W-OAM-OVERSUBSCRIBED. Declaration checks, so today's
//! checker's alone (src/shadow.rs). A pool counts in a scene only where the
//! scene can spawn into it (04 §7, Revision 141), so each body that keeps a
//! pooled kind spawns into its pool.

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
        today(&scene(
            "  sprites cycle keep Boss, Guard\n  spawn Guard() in guards else { return }"
        )),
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
    let d = today(&scene(
        "  sprites cycle keep Post, Boss\n  spawn Post() in posts else { return }",
    ));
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
    // 03 ▸ Pool parameters: the callee's "spawns into" parameter n is
    // attributed at each call to the pool passed, so the OAM bound sees
    // through the call. (Its `fire` read the pool, until leaf wENkWA: a
    // pool passed to a callee that never spawns into it holds nothing in
    // the scene, held_kinds.rs.)
    let src = format!(
        "{HEAD}proc fire(into: pool Actor) {{\n  spawn Actor() in into else {{ return }}\n}}\nscene Stage {{\n  spawn Guard() in guards else {{ return }}\n  fire(shots)\n}}\nstart Stage\n"
    );
    let d = today(&src);
    assert_eq!(d.len(), 1, "{d:?}");
    assert!(
        d[0].starts_with("W-OAM-OVERSUBSCRIBED [Stage] scene Stage can show 52 objects at once (pool guards 18 × 2, pool shots 16 × 1)"),
        "{d:?}"
    );
}

// D-CYCLE-ACTOR-TOO-BIG (rulings ▸ Seventy-seventh round 1): keeping
// Guard takes 36 of 40, leaving room for 4 objects; Wide is 4 (32x16),
// Wider 5 (40x16), Shot 1.
const KEEP_LINE: &str = "W-CYCLE-KEEP-LINE [sprites cycle keep Guard] scene Stage keeps 36 objects (pool guards 18 × 2); a line shows 10, so a kept sprite can still drop out | keep 10 objects or fewer to guarantee they never flicker";

fn big(body: &str) -> String {
    scene(body).replace(
        "actor Ship 16x16",
        "sprite wide 32x16 (a)\nsprite wider 40x16 (a)\nactor Wide 32x16 sprite wide {}\nactor Wider 40x16 sprite wider {}\npool wides: Wider[2]\nactor Ship 16x16",
    )
}

fn too_big(scene: &str, kind: &str, n: u64, kept: u64, at: &str) -> String {
    let objects = if n == 1 { "object" } else { "objects" };
    format!(
        "D-CYCLE-ACTOR-TOO-BIG [{at}] actor {kind} ({n} {objects}) can never be drawn in scene {scene}: kept kinds take {kept} of 40 | keep fewer kinds, or shrink the sprite"
    )
}

#[test]
fn an_actor_exactly_filling_the_room_left_is_clean() {
    // Boss and Wider are declared but the scene cannot hold them, so
    // neither is judged.
    assert_eq!(
        today(&big(
            "  sprites cycle keep Guard\n  spawn Guard() in guards else { return }\n  spawn Wide()"
        )),
        [KEEP_LINE]
    );
}

#[test]
fn an_actor_one_object_over_the_room_left_can_never_be_drawn() {
    // At the `sprites cycle` line, as D-CYCLE-KEEP-OVER: the scene's keep
    // is what leaves too little room, and the kind may fit elsewhere.
    assert_eq!(
        today(&big(
            "  sprites cycle keep Guard\n  spawn Guard() in guards else { return }\n  spawn Wider() in wides else { return }"
        )),
        [
            KEEP_LINE.to_string(),
            too_big("Stage", "Wider", 5, 36, "sprites cycle keep Guard"),
        ]
    );
}

#[test]
fn each_kind_is_reported_once_per_scene_in_declaration_order() {
    let src = big(
        "  sprites cycle keep Guard\n  spawn Guard() in guards else { return }\n  spawn Boss()\n  spawn Wider() in wides else { return }\n  spawn Wider() in wides else { return }",
    );
    assert_eq!(
        today(&src),
        [
            KEEP_LINE.to_string(),
            too_big("Stage", "Wider", 5, 36, "sprites cycle keep Guard"),
            too_big("Stage", "Boss", 8, 36, "sprites cycle keep Guard"),
        ]
    );
}

#[test]
fn each_scene_is_judged_on_its_own_keep() {
    let src = big("  sprites cycle keep Guard\n  spawn Guard() in guards else { return }\n  spawn Boss()").replace(
        "start Stage\n",
        "scene Hall {\n  sprites cycle keep Guard\n  spawn Guard() in guards else { return }\n  spawn Boss()\n}\nscene Yard {\n  sprites cycle keep Ship\n  spawn Boss()\n}\nstart Stage\n",
    );
    let d = today(&src);
    let hall = KEEP_LINE.replace("scene Stage", "scene Hall");
    assert_eq!(
        d,
        [
            KEEP_LINE.to_string(),
            too_big("Stage", "Boss", 8, 36, "sprites cycle keep Guard"),
            hall,
            too_big("Hall", "Boss", 8, 36, "sprites cycle keep Guard"),
        ]
    );
}

#[test]
fn a_kind_with_no_sprite_is_never_too_big() {
    assert_eq!(
        today(&big(
            "  sprites cycle keep Guard\n  spawn Guard() in guards else { return }\n  spawn Brain() in brains else { return }"
        )),
        [KEEP_LINE]
    );
}

#[test]
fn a_kind_spawned_through_a_pool_parameter_is_in_the_scene() {
    let src = big(
        "  sprites cycle keep Guard\n  spawn Guard() in guards else { return }\n  fire(wides)",
    )
    .replace(
        "scene Stage",
        "proc fire(into: pool Actor) {\n  spawn Actor() in into else { return }\n}\nscene Stage",
    );
    assert_eq!(
        today(&src),
        [
            KEEP_LINE.to_string(),
            too_big("Stage", "Wider", 5, 36, "sprites cycle keep Guard"),
        ]
    );
}

#[test]
fn a_kept_kind_is_exempt_and_a_full_keep_leaves_no_room() {
    // Guard 36 + Wide 4 = 40: a kept kind is counted in what the keep
    // takes, so it is never judged against the room left, while Shot's
    // one object has none.
    let src = big(
        "  sprites cycle keep Guard, Wide\n  spawn Guard() in guards else { return }\n  spawn Wide()\n  spawn Shot() in shots else { return }",
    );
    assert_eq!(
        today(&src),
        [
            "W-CYCLE-KEEP-LINE [sprites cycle keep Guard, Wide] scene Stage keeps 40 objects (pool guards 18 × 2, Wide 4); a line shows 10, so a kept sprite can still drop out | keep 10 objects or fewer to guarantee they never flicker".to_string(),
            too_big("Stage", "Shot", 1, 40, "sprites cycle keep Guard, Wide"),
        ]
    );
}

#[test]
fn a_keep_over_the_table_is_its_one_error() {
    // D-CYCLE-KEEP-OVER is the cause; every other kind would follow it.
    let d = today(&big(
        "  sprites cycle keep Boss, Guard\n  spawn Guard() in guards else { return }\n  spawn Wide()",
    ));
    assert_eq!(d.len(), 1, "{d:?}");
    assert!(d[0].starts_with("D-CYCLE-KEEP-OVER"), "{d:?}");
}

#[test]
fn a_scene_without_a_cycle_is_never_too_big() {
    assert_eq!(
        today(&big(
            "  spawn Boss()\n  spawn Wider() in wides else { return }\n  spawn Wide()"
        )),
        Vec::<String>::new()
    );
}
