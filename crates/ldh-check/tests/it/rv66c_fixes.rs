//! The neighbors of review rv66c's findings (leaf ahquNs), next to its
//! probes in rv66c.rs: a pool argument in parentheses or an `if`, at any
//! depth, for the kill facts and the kinds a scene shows; a pool inside a
//! pair as an event's value, and a pair no type reaches; the sprite
//! cycle's counts per scene; an `emit` of the wrong count that passes a
//! pool.
//!
//! Its probes of the event payload inference went with the inference
//! (rulings ▸ Eighty-first round 1: a payload is declared).

use ldh_check::core_lang::debug::elaborated;

fn parse(src: &str) -> ldh_syntax::Parse {
    let p = ldh_syntax::check("t.ldh", src);
    assert!(p.errors().is_empty(), "{:?}\n{src}", p.errors());
    p
}

/// Today's checker's diagnostics (all severities), each `CODE [text] message | remedy`.
fn today_all(src: &str) -> Vec<String> {
    ldh_check::check(&[parse(src)])
        .diagnostics
        .iter()
        .map(|d| {
            let at = src
                .get(d.primary.start..d.primary.end)
                .unwrap_or("?")
                .trim();
            format!(
                "{} [{at}] {} | {}",
                d.code.name(),
                d.message,
                d.remedy.as_deref().unwrap_or("")
            )
        })
        .collect()
}

/// Today's checker's errors.
fn today(src: &str) -> Vec<String> {
    today_all(src)
        .into_iter()
        .filter(|d| d.starts_with("D-"))
        .collect()
}

/// The elaborator's diagnostics (the probe's format), the resolver's and
/// desugarer's, and its defects marked `DEFECT`.
fn core(src: &str) -> Vec<String> {
    let p = elaborated(&[parse(src)]);
    p.diags
        .iter()
        .cloned()
        .chain(p.earlier.iter().cloned())
        .chain(p.defects.iter().map(|d| format!("DEFECT {d}")))
        .collect()
}

// ---- F1: a pool argument through parentheses and `if` ----------------------

const SHOTS: &str = "actor Rock 8x8 {
  hp: u8 = 1
}
actor Dart 8x8 {
  hp: u8 = 1
}
pool rocks: Rock[2]
pool darts: Dart[2]
var c: bool = false
proc cull(into: pool Actor) {
  for b in into {
    kill b
  }
}
";

/// A scene that calls `call` each frame and holds a Rock across a wait.
fn ref_across(extra: &str, call: &str) -> String {
    format!(
        "{SHOTS}{extra}scene Main {{\n  every frame {{\n    {call}\n  }}\n  let r = spawn Rock() in rocks else {{ return }}\n  wait 1\n  r.hp = 2\n}}\n"
    )
}

fn refused_across(src: &str) -> bool {
    today_all(src)
        .iter()
        .any(|d| d.starts_with("D-REF-ACROSS-WAIT"))
}

#[test]
fn a_kill_through_a_pool_in_either_arm_or_nested_parens_counts() {
    for call in [
        "cull(if c { darts } else { rocks })",
        "cull(((rocks)))",
        "cull(if c { darts } else { (rocks) })",
        "cull(if c { darts } else if c { darts } else { rocks })",
    ] {
        let s = ref_across("", call);
        assert!(refused_across(&s), "{s}\n  today: {:?}", today_all(&s));
    }
}

#[test]
fn a_pool_parameter_passed_on_in_parens_or_an_if_kills_in_it_too() {
    let outer = "proc outer(p: pool Actor) {\n  cull((p))\n}\nproc other(p: pool Actor, q: pool Actor) {\n  cull(if c { q } else { p })\n}\n";
    for call in ["outer(rocks)", "other(rocks, darts)", "other(darts, rocks)"] {
        let s = ref_across(outer, call);
        assert!(refused_across(&s), "{s}\n  today: {:?}", today_all(&s));
    }
}

#[test]
fn a_pool_of_another_kind_in_an_if_kills_no_rock() {
    // Only darts can be culled: Rock is never killed, so `r` may be held.
    let s = ref_across("", "cull(if c { darts } else { (darts) })");
    assert!(!refused_across(&s), "{s}\n  today: {:?}", today_all(&s));
}

const SPRITES: &str = "sprite dot 8x8 (a)
sprite boss 32x32 (a)
sprite tall 88x48 (a)
actor Dot 8x8 sprite dot {}
actor Boss 32x32 sprite boss {}
actor Tall 88x48 sprite tall {}
pool dots: Dot[4]
pool dots2: Dot[4]
pool bosses: Boss[5]
pool talls: Tall[1]
var c: bool = false
proc fire(into: pool Actor) {
  for b in into {
    b.visible = true
  }
}
";

fn stage(body: &str, rest: &str) -> String {
    format!("{SPRITES}{rest}scene Stage {{\n{body}\n}}\nstart Stage\n")
}

#[test]
fn a_pool_passed_through_an_if_is_shown() {
    // Keeping Boss takes 40 (pool bosses 5 × 8), leaving no room: Tall,
    // shown only through the `if`, can never be drawn.
    let s = stage(
        "  sprites cycle keep Boss\n  spawn Boss() in bosses else { return }\n  fire(if c { bosses } else { talls })",
        "",
    );
    let d = today(&s);
    assert!(
        d.iter()
            .any(|d| d.starts_with("D-CYCLE-ACTOR-TOO-BIG [sprites cycle keep Boss] actor Tall")),
        "{d:?}"
    );
}

#[test]
fn a_pool_passed_in_parens_is_shown_without_a_cycle() {
    // Tall's 33 objects and the Dots' 8 exceed the table.
    let s = stage(
        "  spawn Dot() in dots else { return }\n  spawn Dot() in dots2 else { return }\n  fire((talls))",
        "",
    );
    let d = today_all(&s);
    assert!(
        d.iter().any(|d| d.starts_with("W-OAM-OVERSUBSCRIBED [Stage] scene Stage can show 41 objects at once (pool dots 4 × 1, pool dots2 4 × 1, pool talls 1 × 33)")),
        "{d:?}"
    );
}

#[test]
fn a_pool_passed_only_to_a_fn_or_a_built_in_is_not_shown() {
    // Neither can spawn into it (03 ▸ Pool parameters), so no Tall can be
    // in Stage, whose keep of Boss leaves no room.
    let s = stage(
        "  sprites cycle keep Boss\n  spawn Boss() in bosses else { return }\n  let a = any(talls, it.visible)\n  let b = seen(talls)",
        "fn seen(p: pool Tall) -> bool {\n  return any(p, it.visible)\n}\n",
    );
    assert_eq!(today(&s), Vec::<String>::new(), "{s}");
}

// ---- F4: the cycle's counts, per scene --------------------------------------

#[test]
fn a_pool_the_scene_spawns_into_through_a_proc_counts() {
    // Stage reaches dots2 through fill: the keep takes 8, leaving 32 for
    // Tall's 33.
    let s = stage(
        "  sprites cycle keep Dot\n  spawn Dot() in dots else { return }\n  fill()\n  spawn Tall() in talls else { return }",
        "proc fill() {\n  spawn Dot() in dots2 else { return }\n}\n",
    );
    let d = today(&s);
    assert_eq!(
        d,
        [
            "D-CYCLE-ACTOR-TOO-BIG [sprites cycle keep Dot] actor Tall (33 objects) can never be drawn in scene Stage: kept kinds take 8 of 40 | keep fewer kinds, or shrink the sprite"
        ],
        "{s}"
    );
}

#[test]
fn a_pool_the_scene_passes_to_a_spawning_callee_counts() {
    let s = stage(
        "  sprites cycle keep Dot\n  spawn Dot() in dots else { return }\n  fill(dots2)\n  spawn Tall() in talls else { return }",
        "proc fill(into: pool Dot) {\n  spawn Dot() in into else { return }\n}\n",
    );
    let d = today(&s);
    assert!(
        d.iter().any(|d| d.contains("kept kinds take 8 of 40")),
        "{s}\n{d:?}"
    );
}

#[test]
fn a_pool_the_scene_spawns_into_in_a_handler_counts() {
    let s = stage(
        "  sprites cycle keep Dot\n  on press a {\n    spawn Dot() in dots2 else { return }\n  }\n  spawn Dot() in dots else { return }\n  spawn Tall() in talls else { return }",
        "",
    );
    let d = today(&s);
    assert!(
        d.iter().any(|d| d.contains("kept kinds take 8 of 40")),
        "{s}\n{d:?}"
    );
}

#[test]
fn a_kept_kind_the_scene_never_spawns_keeps_nothing() {
    // Neither Dot pool can hold a member in Stage, so the keep takes 0
    // and Tall fits; another scene's spawns into both do not count here.
    let s = stage(
        "  sprites cycle keep Dot\n  spawn Tall() in talls else { return }",
        "",
    )
    .replace(
        "start Stage\n",
        "scene Hall {\n  spawn Dot() in dots else { return }\n  spawn Dot() in dots2 else { return }\n}\nstart Stage\n",
    );
    assert_eq!(today(&s), Vec::<String>::new(), "{s}");
}

#[test]
fn a_pool_parameter_named_like_a_pool_spawns_into_the_pool_passed() {
    // fill's `dots2` is its parameter: Stage passes dots, so only dots
    // counts (4), and Tall's 33 fit in the 36 left.
    let s = stage(
        "  sprites cycle keep Dot\n  fill(dots)\n  spawn Tall() in talls else { return }",
        "proc fill(dots2: pool Dot) {\n  spawn Dot() in dots2 else { return }\n}\n",
    );
    assert_eq!(today(&s), Vec::<String>::new(), "{s}");
}

#[test]
fn a_spawn_naming_no_pool_counts_the_kinds_single_slot() {
    // `spawn Dot()` names no pool, so it fills Dot's single slot (rulings
    // ▸ Ninety-fourth round 4, question 632 (a)): the keep takes 1, and
    // Tall's 33 fit. This test read "counts every pool of its kind" and
    // expected `kept kinds take 8 of 40`, Revision 141's reading before
    // the ruling.
    let s = stage(
        "  sprites cycle keep Dot\n  spawn Dot()\n  spawn Tall() in talls else { return }",
        "",
    );
    assert_eq!(today(&s), Vec::<String>::new(), "{s}");
}

#[test]
fn a_scene_without_a_cycle_counts_only_its_own_pools() {
    // Stage spawns into dots and bosses (4 + 40 = 44 if both counted);
    // without bosses, which only Hall spawns into, it shows 4 + 33.
    let s = stage(
        "  spawn Dot() in dots else { return }\n  spawn Tall() in talls else { return }",
        "",
    )
    .replace(
        "start Stage\n",
        "scene Hall {\n  spawn Boss() in bosses else { return }\n  spawn Dot() in dots2 else { return }\n}\nstart Stage\n",
    );
    let d = today_all(&s);
    assert!(
        !d.iter().any(|d| d.contains("scene Stage can show")),
        "{s}\n{d:?}"
    );
    assert!(
        d.iter().any(|d| d.starts_with("W-OAM-OVERSUBSCRIBED [Hall] scene Hall can show 44 objects at once (pool dots2 4 × 1, pool bosses 5 × 8)")),
        "{s}\n{d:?}"
    );
}

// ---- F3: a pool inside a pair as an event's value ---------------------------

const ROCK: &str = "actor Rock 8x8 {\n  hp: u8 = 1\n}\npool rocks: Rock[2]\n";
const ON_E: &str = "scene S {\n  on E(r) {\n    yield\n  }\n  loop { yield }\n}\n";

#[test]
fn a_pair_where_a_v2_is_declared_is_clean() {
    // The declaration types the pair (rulings ▸ Eighty-first round 4).
    let s = format!(
        "{ROCK}var p: v2 = (0, 0)\nevent E(v: v2)\n{ON_E}proc q() {{\n  emit E(p)\n  emit E((1, 2))\n}}\n"
    );
    assert_eq!(today(&s), Vec::<String>::new(), "{s}");
    assert_eq!(core(&s), Vec::<String>::new(), "{s}");
}

// ---- S1: an `emit` of the wrong count that passes a pool --------------------
