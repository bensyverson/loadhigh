//! Review rv66c's probes of 1bedcb1, b944e5a and c917dca: pools as event
//! values and other escapes, literals beside fixed point in min, max and
//! clamp, kills through pool parameters, and sprite cycling's arithmetic.
//! F2's probe (an `if let` of a recycling pool's spawn) is with its fix,
//! leaf hNndjM; the exploration tests are not kept.

use ldh_check::core_lang::debug::elaborated;

fn parses(files: &[(&str, &str)]) -> Vec<ldh_syntax::Parse> {
    let out: Vec<_> = files.iter().map(|(n, s)| ldh_syntax::check(n, s)).collect();
    for p in &out {
        assert!(p.errors().is_empty(), "{:?}\n{files:?}", p.errors());
    }
    out
}

/// Today's checker's diagnostics (all severities), each `CODE [text] message | remedy`.
fn today_all(src: &str) -> Vec<String> {
    let ps = parses(&[("t.ldh", src)]);
    ldh_check::check(&ps)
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

/// The elaborator's errors, the resolver's and desugarer's, and its
/// defects marked `DEFECT`.
fn core(src: &str) -> Vec<String> {
    let p = elaborated(&parses(&[("t.ldh", src)]));
    p.diags
        .iter()
        .cloned()
        .chain(p.earlier.iter().cloned())
        .chain(p.defects.iter().map(|d| format!("DEFECT {d}")))
        .collect()
}

fn both(src: &str) -> String {
    format!("{src}\n  today: {:?}\n  core:  {:?}", today(src), core(src))
}

const SPRITES: &str = "sprite huge 88x64 (a)
sprite full 80x64 (a)
sprite dot 8x8 (a)
sprite boss 32x32 (a)
actor Huge 88x64 sprite huge {}
actor Full 80x64 sprite full {}
actor Dot 8x8 sprite dot {}
actor Boss 32x32 sprite boss {}
pool dots: Dot[4]
pool dots2: Dot[4]
pool bosses: Boss[5]
";

const SHOTS: &str = "protocol Projectile { vel: vel2 }
actor Shot: Projectile 8x8 {
  vel: vel2 = (0, 0)
}
actor Rock 8x8 {
  hp: u8 = 1
}
actor Dart 8x8 {
  hp: u8 = 1
}
pool shots: Shot[4]
pool rocks: Rock[2]
pool darts: Dart[2]
var c: bool = false
";

const CULL: &str = "proc cull(into: pool Actor) {\n  for b in into {\n    kill b\n  }\n}\ntask cullt(into: pool Actor) {\n  for b in into {\n    kill b\n  }\n  wait 1\n}\n";

fn ref_across(call: &str) -> String {
    format!(
        "{SHOTS}{CULL}scene Main {{\n  every frame {{\n    {call}\n  }}\n  let r = spawn Rock() in rocks else {{ return }}\n  wait 1\n  r.hp = 2\n}}\n"
    )
}

// ---- Findings --------------------------------------------------------------

/// F1: effects/pool_kills.rs ▸ arg_name reads an argument only when it is
/// a bare `NameRef`, so a pool passed parenthesized or through an `if`
/// (both accepted as a pool argument by both checkers) is never attributed
/// a kill: Rock stays "never killed" and `r` is held across the wait
/// unrefused. `cull(rocks)` is refused (control).
#[test]
fn rv66c_f1_a_kill_through_a_pool_passed_in_parens_or_an_if_is_missed() {
    let control = today_all(&ref_across("cull(rocks)"));
    assert!(
        control.iter().any(|d| d.starts_with("D-REF-ACROSS-WAIT")),
        "{control:?}"
    );
    let bad: Vec<String> = ["cull((rocks))", "cull(if c { rocks } else { darts })"]
        .iter()
        .map(|c| ref_across(c))
        .filter(|s| {
            !today_all(s)
                .iter()
                .any(|d| d.starts_with("D-REF-ACROSS-WAIT"))
        })
        .map(|s| format!("{s}\n  today: {:?}", today_all(&s)))
        .collect();
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// F1's neighbor in parts_shared.rs ▸ passed_pools (same `NameRef`-only
/// reading): a pool passed in parens is not in the scene's shown kinds, so
/// D-CYCLE-ACTOR-TOO-BIG (and W-OAM-OVERSUBSCRIBED) miss it. (The scene
/// spawns into both Dot pools, so its keep takes 8 under F4's per-scene
/// count too, leaving 32 for Tall's 33 objects; as first written it
/// spawned none and relied on every pool of a kind counting.)
#[test]
fn rv66c_f1b_a_pool_passed_in_parens_is_not_shown() {
    let fire = "proc fire(into: pool Actor) {\n  for b in into {\n    b.visible = true\n  }\n}\n";
    let s = |arg: &str| {
        format!(
            "{SPRITES}sprite tall 88x48 (a)\nactor Tall 88x48 sprite tall {{}}\npool talls: Tall[1]\n{fire}scene Stage {{\n  sprites cycle keep Dot\n  spawn Dot() in dots else {{ return }}\n  spawn Dot() in dots2 else {{ return }}\n  fire({arg})\n}}\nstart Stage\n"
        )
    };
    let control = today_all(&s("talls"));
    assert!(
        control
            .iter()
            .any(|d| d.starts_with("D-CYCLE-ACTOR-TOO-BIG")),
        "{control:?}"
    );
    let d = today_all(&s("(talls)"));
    assert!(
        d.iter().any(|d| d.starts_with("D-CYCLE-ACTOR-TOO-BIG")),
        "{d:?}"
    );
}

/// F3 (pre-existing root cause): today's checker types a parenthesized
/// pair as an `emit` value Unknown and accepts it with no diagnostic, so a
/// pool inside one escapes to the handler, which walks and kills through
/// it; the elaborator refuses it (D-ANNOTATION-NEEDED).
#[test]
fn rv66c_f3_a_pool_inside_a_pair_as_an_events_value_is_accepted_today() {
    let rock = "actor Rock 8x8 {\n  hp: u8 = 1\n}\npool rocks: Rock[2]\n";
    let s = format!(
        "{rock}scene S {{\n  on E(r) {{\n    yield\n    for b in r {{\n      kill b\n    }}\n  }}\n  loop {{ yield }}\n}}\nproc q() {{\n  emit E((rocks, 1))\n}}\n"
    );
    assert!(!today(&s).is_empty(), "{}", both(&s));
}

/// F4 (needs a reading): sprites_cycle.rs ▸ Decls::count sums every pool
/// of a kind in the program, but a scene's pools start empty (04 §3,
/// phase 5: "the new scene starts ... with its pools empty") and Stage
/// spawns only into `dots` (4 Dots): the keep takes 4, leaving 36 for a
/// 33-object kind. dots2 is Hall's. Refused today as "kept kinds take 8 of
/// 40".
#[test]
fn rv66c_f4_a_kinds_other_scenes_pool_counts_against_this_keep() {
    let s = format!(
        "{SPRITES}sprite tall 88x48 (a)\nactor Tall 88x48 sprite tall {{}}\nscene Stage {{\n  sprites cycle keep Dot\n  spawn Dot() in dots else {{ return }}\n  spawn Tall()\n}}\nscene Hall {{\n  spawn Dot() in dots2 else {{ return }}\n}}\nstart Stage\n"
    );
    let d = today(&s);
    assert!(d.is_empty(), "{d:?}");
}
