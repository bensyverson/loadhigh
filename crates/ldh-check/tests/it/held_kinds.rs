//! The kinds a scene can hold, for D-SCENE-NOT-CURRENT, the sprite cycle's
//! rules and W-PARTS-SHARED, are ldh-ir spawns.rs's (leaf wENkWA), the walk
//! W-KIND-NEVER-SPAWNED and the lowering's slot groups read: a map chosen
//! from an array (`map LEVELS[i]`) spawns every legend's kinds, a kind
//! spawned into a pool passed to a callee that spawns into it is held, a
//! field's default runs where the scene starts, and a pool passed to a
//! callee that only reads it holds no member.

fn all(src: &str) -> Vec<String> {
    let parse = ldh_syntax::check("t.ldh", src);
    assert!(parse.errors().is_empty(), "{src}\n{:?}", parse.errors());
    let parses = [parse];
    ldh_check::check(&parses)
        .diagnostics
        .iter()
        .map(|d| {
            let at = src.get(d.primary.start..d.primary.end).unwrap_or("?");
            format!("{} [{at}] {}", d.code.name(), d.message)
        })
        .collect()
}

const MAPS: &str = "game G { target: dmg, edition: 1 }
tiles ts (empty, wall)
map one cell 8 legend { '.': empty } \"\"\"
....
\"\"\"
map two cell 8 legend { '.': empty, '@': empty spawn Coin in coins } \"\"\"
..@.
\"\"\"
let LEVELS = [one, two]
var level: u8 = 0
pool coins: Coin[4]
";

/// Scene Level with a field `won` that spawns Coin itself.
const LEVEL: &str = "scene Level {
  won: bool = false
  spawn Coin() in coins else { return }
  wait 99
}
start Level
";

const NOT_IN_BONUS: &str =
    "D-SCENE-NOT-CURRENT [Level.won] Coin can be spawned in Bonus, where Level.won does not exist";

fn coin(src_after: &str) -> String {
    format!(
        "actor Coin 8x8 {{\n  every frame {{\n    Level.won = true\n  }}\n}}\n{LEVEL}{src_after}"
    )
}

#[test]
fn a_kind_only_a_map_chosen_from_an_array_spawns_is_held_for_scene_current() {
    let src = format!(
        "{MAPS}{}",
        coin("scene Bonus {\n  map LEVELS[level]\n  wait 99\n}\n")
    );
    assert_eq!(all(&src), [NOT_IN_BONUS]);
}

#[test]
fn a_kind_spawned_into_a_pool_a_callee_fills_is_held_for_scene_current() {
    let src = coin(
        "pool coins: Coin[4]\nproc fill(into: pool Coin) {\n  spawn Coin() in into else { return }\n}\nscene Bonus {\n  fill(coins)\n  wait 99\n}\n",
    );
    assert_eq!(all(&src), [NOT_IN_BONUS]);
}

#[test]
fn a_kind_a_scene_fields_implied_default_spawns_is_held_for_scene_current() {
    let src = coin(
        "pool coins: Coin[4]\nproc make() -> u8 {\n  spawn Coin() in coins else { return 0 }\n  return 1\n}\nrecord Q { b: u8 = make() }\nscene Bonus {\n  q: Q\n  wait 99\n}\n",
    );
    assert_eq!(all(&src), [NOT_IN_BONUS]);
}

// Objects: a 16x16 sprite is 2, 8x8 is 1 (09 ▸ Metasprites).
const SPRITES: &str = "sprite ship 16x16 (a)
sprite dot 8x8 (a)
actor Coin 16x16 sprite ship {}
actor Shot 8x8 sprite dot {}
pool shots: Shot[16]
";

/// The legend of `two` fills coins: 18 × 2 + 16 × 1 = 52 objects.
#[test]
fn a_map_chosen_from_an_array_counts_toward_the_object_table() {
    let src = format!(
        "{}{SPRITES}scene Stage {{\n  map LEVELS[level]\n  spawn Shot() in shots else {{ return }}\n  wait 99\n}}\nstart Stage\n",
        MAPS.replace("Coin[4]", "Coin[18]")
    );
    let got = all(&src);
    assert_eq!(got.len(), 1, "{got:#?}");
    assert!(
        got[0].starts_with(
            "W-OAM-OVERSUBSCRIBED [Stage] scene Stage can show 52 objects at once (pool coins 18 × 2, pool shots 16 × 1)"
        ),
        "{got:#?}"
    );
}

/// A scene starts with its pools empty (04 §3, phase 5): a pool passed to
/// a proc that only reads it holds nothing there.
#[test]
fn a_pool_passed_to_a_callee_that_only_reads_it_does_not_count() {
    let src = format!(
        "{SPRITES}pool coins: Coin[18]\nproc look(at: pool Coin) {{\n  for c in at {{\n    c.visible = true\n  }}\n}}\nscene Stage {{\n  look(coins)\n  spawn Shot() in shots else {{ return }}\n  wait 99\n}}\nstart Stage\n"
    );
    assert_eq!(all(&src), Vec::<String>::new());
}

/// A kept kind's pool counts where the legend of a map chosen from an
/// array fills it.
#[test]
fn a_kept_kinds_pool_a_chosen_maps_legend_fills_counts_in_the_keep() {
    let src = format!(
        "{}{SPRITES}scene Stage {{\n  sprites cycle keep Coin\n  map LEVELS[level]\n  wait 99\n}}\nstart Stage\n",
        MAPS.replace("Coin[4]", "Coin[18]")
    );
    let got = all(&src);
    assert_eq!(got.len(), 1, "{got:#?}");
    assert!(
        got[0].starts_with("W-CYCLE-KEEP-LINE [sprites cycle keep Coin] scene Stage keeps 36 objects (pool coins 18 × 2)"),
        "{got:#?}"
    );
}
