//! The spawn index (ldh-ir spawns.rs, reach.rs) reads every expression
//! position (reviews rv179 and rv179s of fe87684f, leaf 8aDbVp). A proc call
//! can only be a whole right side (D-PROC-IN-EXPRESSION), so every other
//! position meets a spawning proc through a default: `Q()` leaves out
//! `b`, whose default `make()` spawns a Coin. Each test puts that
//! construction in one position of scene Bonus and expects the spawn seen:
//! D-SCENE-NOT-CURRENT (Coin writes Level.won) for the scene rule,
//! W-KIND-NEVER-SPAWNED's silence for the kind rule.

fn all(src: &str) -> Vec<String> {
    let sources = [ldh_check::SourceFile {
        name: "t.ldh".into(),
        text: src.into(),
    }];
    ldh_check::check_sources(&sources, &ldh_check::CheckOptions::default())
        .expect("no --target")
        .diagnostics
        .iter()
        .filter(|d| d.code.name() != "W-TEXT-NO-FONT")
        .map(|d| format!("{} {}", d.code.name(), d.message))
        .collect()
}

const NOT_IN_BONUS: &str =
    "D-SCENE-NOT-CURRENT Coin can be spawned in Bonus, where Level.won does not exist";

/// Coin writes Level.won; Level spawns it; `make` spawns a Coin; `Q()`
/// leaves out a default that calls `make`. Bonus holds `bonus_body` and
/// `extra` (its own declarations), and spawns nothing itself.
fn coin(extra: &str, bonus_body: &str) -> String {
    format!(
        "game G {{ target: dmg, edition: 1 }}
actor Coin 8x8 {{
  every frame {{
    Level.won = true
  }}
}}
pool coins: Coin[4]
proc make() -> u8 {{
  spawn Coin() in coins else {{ return 0 }}
  return 1
}}
record Q {{ b: u8 = make() }}
proc bump(inout n: u8) {{
  n += 1
}}
scene Level {{
  won: bool = false
  spawn Coin() in coins else {{ return }}
  wait 99
}}
start Level
scene Bonus {{
{extra}{bonus_body}  wait 99
}}
"
    )
}

fn in_bonus(body: &str) -> Vec<String> {
    all(&coin("", body))
}

/// Control: a proc call in a `let`.
#[test]
fn a_spawning_proc_in_a_let_is_followed() {
    assert_eq!(in_bonus("  let n = make()\n"), [NOT_IN_BONUS]);
}

/// Control: a default in a `let`.
#[test]
fn a_default_in_a_let_is_followed() {
    assert_eq!(in_bonus("  let n = Q().b\n"), [NOT_IN_BONUS]);
}

#[test]
fn a_default_in_a_for_ranges_bound_is_followed() {
    assert_eq!(
        in_bonus("  for i in 0..Q().b {\n    wait 1\n  }\n"),
        [NOT_IN_BONUS]
    );
}

#[test]
fn a_default_in_a_for_ranges_start_is_followed() {
    assert_eq!(
        in_bonus("  for i in Q().b..9 {\n    wait 1\n  }\n"),
        [NOT_IN_BONUS]
    );
}

#[test]
fn a_default_in_a_for_elements_source_is_followed() {
    assert_eq!(
        in_bonus("  for q in [Q(), Q()] {\n    wait 1\n  }\n"),
        [NOT_IN_BONUS]
    );
}

#[test]
fn a_default_in_an_assigned_places_index_is_followed() {
    let src = coin("  arr: u8[4]\n", "  arr[Q().b] = 1\n");
    assert_eq!(all(&src), [NOT_IN_BONUS]);
}

#[test]
fn a_default_in_an_inout_arguments_index_is_followed() {
    let src = coin("  arr: u8[4]\n", "  bump(&arr[Q().b])\n");
    assert_eq!(all(&src), [NOT_IN_BONUS]);
}

#[test]
fn a_default_in_a_kill_target_is_followed() {
    assert_eq!(
        in_bonus("  for c in coins {\n    kill if Q().b > 0 { c } else { c }\n  }\n"),
        [NOT_IN_BONUS]
    );
}

#[test]
fn a_default_in_a_say_speed_is_followed() {
    let src = coin(
        "  messages rows 4 at row 14\n",
        "  await say \"hi\" speed Q().b\n",
    );
    assert_eq!(all(&src), [NOT_IN_BONUS]);
}

#[test]
fn a_default_in_a_fade_length_is_followed() {
    assert_eq!(in_bonus("  await fade out Q().b\n"), [NOT_IN_BONUS]);
}

#[test]
fn a_default_in_a_dialog_text_is_followed() {
    let src = coin(
        "  messages rows 4 at row 14\n",
        "  await dialog \"{Q().b}\"\n",
    );
    assert_eq!(all(&src), [NOT_IN_BONUS]);
}

#[test]
fn a_default_in_a_menu_item_or_option_is_followed() {
    let items = coin(
        "  hud top 3\n",
        "  let c = await menu [\"{Q().b}\", \"B\"]\n",
    );
    assert_eq!(all(&items), [NOT_IN_BONUS]);
    let at = coin(
        "  hud top 3\n",
        "  let c = await menu [\"A\", \"B\"] at (Q().b, 1)\n",
    );
    assert_eq!(all(&at), [NOT_IN_BONUS]);
}

#[test]
fn a_default_in_a_texts_speed_is_followed() {
    // A `speed` is a variable font's (D-SPEED-FIXED-FONT in the game font,
    // 08 Revision 1140).
    let src = coin("", "  text \"hi\" at (0, 0) font talk speed Q().b\n");
    assert_eq!(all(&format!("{src}font talk variable\n")), [NOT_IN_BONUS]);
}

#[test]
fn a_default_in_a_handlers_when_is_followed() {
    let src = coin("  on press a when Q().b > 0 {\n    wait 1\n  }\n", "");
    assert_eq!(all(&src), [NOT_IN_BONUS]);
}

#[test]
fn a_default_in_a_when_trigger_is_followed() {
    let src = coin("  when Q().b > 0 {\n    wait 1\n  }\n", "");
    assert_eq!(all(&src), [NOT_IN_BONUS]);
}

/// A scene's `map` index is code run at its start. It runs outside every
/// trail, so the proc the default calls is D-PROC-IN-EXPRESSION there as
/// well (leaf `ouYbuq`); the index still follows the default's spawn.
#[test]
fn a_default_in_a_maps_index_is_followed() {
    let src = coin(
        "  map LEVELS[Q().b]\n",
        "",
    )
    .replacen(
        "actor Coin",
        "tiles ts (empty)\nmap one cell 8 legend { '.': empty } \"\"\"\n....\n\"\"\"\nlet LEVELS = [one, one]\nactor Coin",
        1,
    );
    assert_eq!(
        all(&src),
        [
            NOT_IN_BONUS,
            "D-PROC-IN-EXPRESSION make() in the default of Q.b would run in scene Bonus's map index, outside every trail"
        ]
    );
}

/// W-KIND-NEVER-SPAWNED reads the same index: Spark is spawned only
/// through a default in a position `stmt_roots` once left out.
fn spark_in(scene_body: &str) -> Vec<String> {
    let src = format!(
        "game G {{ target: dmg, edition: 1 }}
actor Spark 8x8 {{ }}
pool sparks: Spark[2]
proc make() -> u8 {{
  spawn Spark() in sparks else {{ return 0 }}
  return 1
}}
record Q {{ b: u8 = make() }}
var a: u8[4]
proc bump(inout n: u8) {{
  n += 1
}}
scene S {{
{scene_body}  wait 9
}}
start S
"
    );
    all(&src)
}

#[test]
fn a_kind_spawned_through_a_lets_default_is_not_never_spawned() {
    assert_eq!(spark_in("  let n = Q().b\n"), Vec::<String>::new());
}

#[test]
fn a_kind_spawned_through_a_for_bounds_default_is_not_never_spawned() {
    assert_eq!(
        spark_in("  for i in 0..Q().b {\n    wait 1\n  }\n"),
        Vec::<String>::new()
    );
}

#[test]
fn a_kind_spawned_through_a_place_index_default_is_not_never_spawned() {
    assert_eq!(spark_in("  a[Q().b] = 1\n"), Vec::<String>::new());
    assert_eq!(spark_in("  bump(&a[Q().b])\n"), Vec::<String>::new());
}

/// Control: a spawn nothing reaches is still never spawned.
#[test]
fn a_kind_nothing_reaches_is_never_spawned() {
    let got = all("game G { target: dmg, edition: 1 }
actor Spark 8x8 { }
pool sparks: Spark[2]
scene S {
  wait 9
}
start S
");
    assert_eq!(got.len(), 1, "{got:#?}");
    assert!(got[0].starts_with("W-KIND-NEVER-SPAWNED"), "{got:#?}");
}

/// Only a protocol's spawn fills the pools, passed on through an `if`.
fn protocol_only(arg: &str) -> Vec<String> {
    let src = format!(
        "game G {{ target: dmg, edition: 1 }}
protocol Shot {{ let hp: u8 }}
actor Bolt: Shot 8x8 {{
  hp: u8 = 1
}}
pool a: Bolt[2]
pool b: Bolt[2]
proc fill(into: pool Shot) {{
  spawn Shot() in into else {{ return }}
}}
proc outer(x: pool Shot, y: pool Shot, c: bool) {{
  fill({arg})
}}
scene S {{
  outer(a, b, true)
  wait 1
}}
start S
"
    );
    all(&src)
}

#[test]
fn a_protocol_spawn_through_a_bare_param_counts() {
    assert_eq!(protocol_only("x"), Vec::<String>::new());
}

#[test]
fn a_protocol_spawn_through_an_if_of_params_counts() {
    assert_eq!(protocol_only("if c { x } else { y }"), Vec::<String>::new());
}

#[test]
fn a_protocol_spawn_through_nested_ifs_of_params_counts() {
    assert_eq!(
        protocol_only("if c { x } else { if c { y } else { x } }"),
        Vec::<String>::new()
    );
}

/// A Coin (16 sprites' worth) in each of two 18-slot pools overflows the
/// OAM only if both pools count as filled.
fn oam(arg: &str) -> Vec<String> {
    let src = format!(
        "game G {{ target: dmg, edition: 1 }}
sprite ship 16x16 (a)
sprite dot 8x8 (a)
actor Coin 16x16 sprite ship {{}}
actor Shot 8x8 sprite dot {{}}
pool shots: Shot[16]
pool a: Coin[18]
pool b: Coin[18]
proc fill(into: pool Coin) {{
  spawn Coin() in into else {{ return }}
}}
proc outer(x: pool Coin, y: pool Coin, c: bool) {{
  fill({arg})
}}
scene S {{
  outer(a, b, true)
  spawn Shot() in shots else {{ return }}
  wait 1
}}
start S
"
    );
    all(&src)
}

#[test]
fn a_bare_param_passed_on_counts_its_pool_toward_the_oam() {
    let got = oam("x");
    assert!(got.iter().any(|d| d.starts_with("W-OAM")), "{got:#?}");
}

#[test]
fn an_if_of_params_passed_on_counts_its_pools_toward_the_oam() {
    let got = oam("if c { x } else { y }");
    assert!(got.iter().any(|d| d.starts_with("W-OAM")), "{got:#?}");
}

// ---- a map named through a `let` ------------------------------------------

const MAPS: &str = "tiles ts (empty, wall)
map one cell 8 legend { '.': empty } \"\"\"
....
\"\"\"
map two cell 8 legend { '.': empty, '@': empty spawn Coin in coins } \"\"\"
..@.
\"\"\"
var level: u8 = 0
";

/// Level spawns a Coin that writes Level.won; Bonus's `map` setting holds
/// the legend that spawns one too.
fn bonus_map(decl: &str, setting: &str) -> String {
    format!(
        "game G {{ target: dmg, edition: 1 }}\n{MAPS}{decl}actor Coin 8x8 {{\n  every frame {{\n    Level.won = true\n  }}\n}}\npool coins: Coin[4]\nscene Level {{\n  won: bool = false\n  spawn Coin() in coins else {{ return }}\n  wait 99\n}}\nstart Level\nscene Bonus {{\n  map {setting}\n  wait 99\n}}\n"
    )
}

#[test]
fn a_map_chosen_from_a_let_array_is_followed() {
    let src = bonus_map("let LEVELS = [one, two]\n", "LEVELS[level]");
    assert_eq!(all(&src), [NOT_IN_BONUS]);
}

#[test]
fn a_map_chosen_from_a_typed_let_array_is_followed() {
    let src = bonus_map("let LEVELS: ts.Map[2] = [one, two]\n", "LEVELS[level]");
    assert_eq!(all(&src), [NOT_IN_BONUS]);
}

#[test]
fn a_map_named_through_a_let_handle_is_followed() {
    let src = bonus_map("let L = two\n", "L");
    assert_eq!(all(&src), [NOT_IN_BONUS]);
}

#[test]
fn a_map_named_through_a_chain_of_let_handles_is_followed() {
    let src = bonus_map("let L = two\nlet M = L\n", "M");
    assert_eq!(all(&src), [NOT_IN_BONUS]);
}

#[test]
fn a_let_handle_of_the_other_map_holds_no_coin() {
    let src = bonus_map("let L = one\n", "L");
    assert_eq!(all(&src), Vec::<String>::new());
}

/// A let array of let handles.
#[test]
fn a_let_array_of_let_handles_is_followed() {
    let src = bonus_map("let L = two\nlet LEVELS = [one, L]\n", "LEVELS[level]");
    assert_eq!(all(&src), [NOT_IN_BONUS]);
}

// ---- `rng seeded` ---------------------------------------------------------

fn rng(decl: &str, stream: &str) -> Vec<String> {
    all(&format!(
        "game G {{ target: dmg, edition: 1 }}\n{decl}\nvar a: u8 = 0\nscene S {{\n  a = {stream}.rand(0, 9)\n  wait 1\n}}\nstart S\n"
    ))
}

/// `seeded` is no reserved word (02), so a stream may be named `seeded`.
#[test]
fn a_stream_named_seeded_with_no_seed_is_unseeded() {
    let got = rng("rng seeded", "seeded");
    assert!(
        got.iter().any(|d| d.starts_with("D-RNG-UNSEEDED")),
        "{got:#?}"
    );
    assert!(
        !got.iter().any(|d| d.starts_with("D-CHECKER-GAP")),
        "{got:#?}"
    );
}

#[test]
fn a_stream_named_bag_with_no_seed_is_unseeded() {
    let got = rng("rng bag", "bag");
    assert!(
        got.iter().any(|d| d.starts_with("D-RNG-UNSEEDED")),
        "{got:#?}"
    );
}

/// `rng seeded seeded 5`: the stream named `seeded`, then the seed word.
#[test]
fn a_stream_named_seeded_with_a_seed_is_seeded() {
    assert_eq!(rng("rng seeded seeded 5", "seeded"), Vec::<String>::new());
}

#[test]
fn a_stream_with_a_seed_is_seeded() {
    assert_eq!(rng("rng bag seeded 5", "bag"), Vec::<String>::new());
}
