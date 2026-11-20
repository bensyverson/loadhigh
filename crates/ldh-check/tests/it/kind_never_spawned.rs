//! W-KIND-NEVER-SPAWNED (question 810 (b); 08 Revision 795): an actor kind
//! no scene can spawn, directly, through any kind it spawns, through any
//! call, or by a map's legend, never runs. The rule is ldh-ir spawns.rs ▸
//! `spawnable_kinds`, the walk ldh-lower's slot groups read.

/// The diagnostics the game check gives `src` (what `ldh check` runs).
fn game(src: &str) -> Vec<ldh_diag::Diagnostic> {
    let sources = [ldh_check::SourceFile {
        name: "t.ldh".into(),
        text: src.into(),
    }];
    ldh_check::check_sources(&sources, &ldh_check::CheckOptions::default())
        .expect("no --target")
        .diagnostics
}

/// The program's W-KIND-NEVER-SPAWNED warnings as `[text at the primary
/// span] message | remedy`, after asserting it has no error.
fn dead(src: &str) -> Vec<String> {
    let diagnostics = game(src);
    let errors: Vec<_> = diagnostics
        .iter()
        .filter(|d| d.severity == ldh_diag::Severity::Error)
        .map(|d| format!("{}: {}", d.code.name(), d.message))
        .collect();
    assert!(errors.is_empty(), "{errors:?}\n{src}");
    diagnostics
        .iter()
        .filter(|d| d.code == ldh_diag::Code::KindNeverSpawned)
        .map(|d| {
            let at = src.get(d.primary.start..d.primary.end).unwrap_or("?");
            format!(
                "[{at}] {} | {}",
                d.message,
                d.remedy.as_deref().unwrap_or("")
            )
        })
        .collect()
}

fn unspawned(kind: &str) -> String {
    format!(
        "[{kind}] no scene can spawn actor {kind} (in its code, through an actor it spawns, or by its map's legend), so its code never runs | spawn {kind} from a scene, or delete it"
    )
}

fn no_scene(kind: &str) -> String {
    format!(
        "[{kind}] actor {kind} never runs: the program has no scene to spawn it | spawn {kind} from a scene, or delete it"
    )
}

/// The repro: D-DEFAULT-SPAWNS-OWN-KIND's fixed example without its scene.
const NO_SCENE: &str = "actor Shot 8x8 {
  ammo: u8 = 1
  if ammo > 0 { spawn Shot(ammo: ammo - 1) in shots }
}
pool shots: Shot[4]
";

#[test]
fn a_program_with_no_scene_warns_of_each_kind() {
    assert_eq!(dead(NO_SCENE), vec![no_scene("Shot")]);
    let two = format!("{NO_SCENE}actor Rock 8x8 {{ }}\n");
    assert_eq!(dead(&two), vec![no_scene("Shot"), no_scene("Rock")]);
}

/// A library of functions and tests has nothing dead: `ldh test` runs it.
#[test]
fn a_program_with_no_scene_and_no_kind_is_not_warned() {
    assert_eq!(
        dead("fn twice(x: u8) -> u8 {\n  return x * 2\n}\n"),
        Vec::<String>::new()
    );
}

#[test]
fn a_kind_one_scene_never_spawns_is_warned() {
    let src = "game T { target: dmg, edition: 1 }
var n: u8 = 0
actor Shot 8x8 {
  ammo: u8 = 1
  if ammo > 0 { spawn Shot(ammo: ammo - 1) in shots }
}
pool shots: Shot[4]
scene S {
  loop {
    n += 1
    yield
  }
}
start S
";
    assert_eq!(dead(src), vec![unspawned("Shot")]);
}

#[test]
fn a_kind_a_scene_spawns_is_not_warned() {
    let src = "actor Shot 8x8 { }
pool shots: Shot[4]
actor Hero 8x8 { }
scene S {
  spawn Shot() in shots
  spawn Hero
}
start S
";
    assert_eq!(dead(src), Vec::<String>::new());
}

#[test]
fn a_kind_spawned_in_a_scene_handler_is_not_warned() {
    let src = "actor Shot 8x8 { }
scene S {
  on press a { spawn Shot }
  loop { yield }
}
start S
";
    assert_eq!(dead(src), Vec::<String>::new());
}

#[test]
fn a_kind_spawned_by_a_kind_a_scene_spawns_is_not_warned() {
    let src = "actor Spark 8x8 { }
actor Hero 8x8 {
  spawn Spark
}
scene S { spawn Hero }
start S
";
    assert_eq!(dead(src), Vec::<String>::new());
}

#[test]
fn a_kind_spawned_only_by_a_dead_kind_is_dead_too() {
    let src = "actor Spark 8x8 { }
actor Ghost 8x8 {
  spawn Spark
}
actor Hero 8x8 { }
scene S { spawn Hero }
start S
";
    assert_eq!(dead(src), vec![unspawned("Spark"), unspawned("Ghost")]);
}

#[test]
fn a_kind_spawned_through_a_proc_a_scene_calls_is_not_warned() {
    let src = "actor Spark 8x8 { }
proc burst() { spawn Spark }
scene S { burst() }
start S
";
    assert_eq!(dead(src), Vec::<String>::new());
}

#[test]
fn a_kind_spawned_through_a_proc_only_a_dead_kind_calls_is_dead() {
    let src = "actor Spark 8x8 { }
proc burst() { spawn Spark }
actor Ghost 8x8 {
  burst()
}
actor Hero 8x8 { }
scene S { spawn Hero }
start S
";
    assert_eq!(dead(src), vec![unspawned("Spark"), unspawned("Ghost")]);
}

#[test]
fn a_kind_spawned_through_a_task_a_scene_awaits_is_not_warned() {
    let src = "actor Spark 8x8 { }
task burst() {
  spawn Spark
  wait 1
}
scene S { await burst() }
start S
";
    assert_eq!(dead(src), Vec::<String>::new());
}

#[test]
fn a_kind_a_legend_spawns_is_not_warned() {
    let src = "game G { target: dmg, edition: 1 }
tiles ts (empty, wall)
map field cell 8 ram legend { '.': empty, '@': empty spawn Coin in coins } \"\"\"
..@.
\"\"\"
actor Coin 8x8 {
  wait 99
}
pool coins: Coin[4]
scene S {
  map field
  wait 99
}
start S
";
    assert_eq!(dead(src), Vec::<String>::new());
}

#[test]
fn a_kind_a_legend_of_a_map_chosen_from_an_array_spawns_is_not_warned() {
    let src = "game G { target: dmg, edition: 1 }
tiles ts (empty, wall)
map one cell 8 legend { '.': empty } \"\"\"
....
\"\"\"
map two cell 8 legend { '.': empty, '@': empty spawn Coin in coins } \"\"\"
..@.
\"\"\"
let LEVELS = [one, two]
var level: u8 = 0
actor Coin 8x8 {
  wait 99
}
pool coins: Coin[4]
scene S {
  map LEVELS[level]
  wait 99
}
start S
";
    assert_eq!(dead(src), Vec::<String>::new());
}

/// A kind named only in a pool parameter's type is spawned by nothing.
#[test]
fn a_kind_named_only_in_a_pool_parameters_type_is_warned() {
    let src = "actor Shot 8x8 { }
proc count(of: pool Shot) -> u8 {
  var n: u8 = 0
  for s in of { n += 1 }
  return n
}
var c: u8 = 0
pool shots: Shot[4]
scene S { c = count(shots) }
start S
";
    assert_eq!(dead(src), vec![unspawned("Shot")]);
}

/// A pool passed to a callee that spawns into that parameter makes its
/// kind live, the spawn naming the kind or a protocol (std.shmup's).
#[test]
fn a_pool_passed_to_a_callee_that_spawns_into_it_is_live() {
    let src = "actor Shot 8x8 { }
proc fire(into: pool Shot) { spawn Shot() in into }
pool shots: Shot[4]
scene S { fire(shots) }
start S
";
    assert_eq!(dead(src), Vec::<String>::new());
    let onward = "protocol Ammo { hp: u8 }
actor Shot: Ammo 8x8 { hp: u8 = 1 }
proc fire(into: pool Ammo) { spawn Ammo() in into else { return } }
proc volley(into: pool Ammo) { fire(into) }
pool shots: Shot[4]
scene S { volley(shots) }
start S
";
    assert_eq!(dead(onward), Vec::<String>::new());
}

#[test]
fn a_pool_passed_to_std_shmup_is_live() {
    let src = "use std.shmup { Projectile }
actor Bullet: Projectile 8x8 {
  vel: vel2 = (0, 0)
}
pool shots: Bullet[8]
scene S {
  shmup.aimed(shots, (10, 10), (50, 50), 1.0)
}
start S
";
    assert_eq!(dead(src), Vec::<String>::new());
}

/// A spawn through an actor's or a scene's field default, which runs as
/// the actor is spawned or the scene starts.
#[test]
fn a_spawn_through_a_field_default_is_followed() {
    let actor = "actor Spark 8x8 { }
proc make() -> u8 {
  spawn Spark
  return 1
}
actor Hero 8x8 { n: u8 = make() }
scene S { spawn Hero }
start S
";
    assert_eq!(dead(actor), Vec::<String>::new());
    let scene = "actor Spark 8x8 { }
proc make() -> u8 {
  spawn Spark
  return 1
}
scene S {
  n: u8 = make()
  wait 1
}
start S
";
    assert_eq!(dead(scene), Vec::<String>::new());
}

/// A fact of the whole game: the checker's own `check`, which every
/// fragment test calls, does not give it; the game check does.
#[test]
fn the_warning_is_the_game_checks_not_the_fragment_checkers() {
    let parses = [ldh_syntax::check("t.ldh", NO_SCENE)];
    let checked = ldh_check::check(&parses);
    assert!(
        checked
            .diagnostics
            .iter()
            .all(|d| d.code != ldh_diag::Code::KindNeverSpawned),
        "{:?}",
        checked.diagnostics
    );
    assert_eq!(ldh_check::game_warnings(&checked).len(), 1);
}

/// A refused program's tree may lack the code that spawns a kind.
#[test]
fn a_refused_program_is_not_judged() {
    let src = format!("{NO_SCENE}var x: u8 = true\n");
    let codes: Vec<&str> = game(&src).iter().map(|d| d.code.name()).collect();
    assert!(!codes.contains(&"W-KIND-NEVER-SPAWNED"), "{codes:?}");
    assert!(!codes.is_empty(), "the refusal");
}

/// The warning joins the others in source order, and `--deny-warnings`
/// makes it an error as any warning.
#[test]
fn the_warning_sorts_among_the_others_and_can_be_denied() {
    let src = "actor Ghost 8x8 { }
scene S {
  goto S
  wait 1
}
start S
";
    let codes: Vec<&str> = game(src).iter().map(|d| d.code.name()).collect();
    assert_eq!(codes, ["W-KIND-NEVER-SPAWNED", "W-UNREACHABLE"]);
    let sources = [ldh_check::SourceFile {
        name: "t.ldh".into(),
        text: src.into(),
    }];
    let options = ldh_check::CheckOptions {
        target: None,
        deny_warnings: true,
    };
    let denied = ldh_check::check_sources(&sources, &options).expect("no --target");
    assert!(denied.has_errors());
}

/// A pool passed through an `if` (or in parentheses) to a callee that
/// spawns into it is filled by either branch (pool_param.rs ▸ arg_names).
#[test]
fn a_pool_passed_through_an_if_to_a_callee_that_fills_it_is_live() {
    let src = "actor Boss 8x8 {}
actor Tall 8x8 {}
pool bosses: Boss[5]
pool talls: Tall[1]
var c: bool = false
proc fire(into: pool Actor) {
  spawn Actor() in into else { return }
}
scene Stage {
  fire(if c { bosses } else { (talls) })
  wait 1
}
start Stage
";
    assert_eq!(dead(src), Vec::<String>::new());
}
