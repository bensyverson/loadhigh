//! Review rv68b's probes of ae35b205 (the early-exit index) and 4bca1f0b
//! (field chains through an unwrapped name, a `return` in a `finally`,
//! top-level var reads, kills of an `Actor`). Each fails today.

use super::rv66b_fixes::both_say;

const HERO: &str = "actor Hero 8x8 {\n  hp: u8 = 1\n}\n";

/// F1: in a callee taking `pool Actor`, a kill of an `Actor` that is not a
/// member of the pool (here another parameter) is attributed only to the
/// pools passed (effects/refwait.rs ▸ killable, pool_kills.rs ▸
/// kills_in_a_param), so the kind of the reference actually killed is
/// never killable: `h` is a dead `Hero` after `zap`, and is used after a
/// wait with no report. Without the pool parameter, the same program is
/// D-REF-ACROSS-WAIT.
#[test]
#[ignore = "rv68b F1: a kill of a non-pool Actor in a callee taking pool Actor makes no kind killable"]
fn f1_a_kill_of_another_actor_in_a_pool_actor_callee_is_a_kill() {
    let one = format!(
        "{HERO}proc zap(xs: pool Actor, a: Actor) {{\n  kill a\n}}\ntask t(h: Hero) {{\n  zap(bs, h)\n  wait 1\n  n = h.hp\n}}\n"
    );
    let two = format!(
        "{HERO}proc inner(xs: pool Actor, a: Actor) {{\n  kill a\n}}\nproc outer(ys: pool Actor, a: Actor) {{\n  inner(ys, a)\n}}\ntask t(h: Hero) {{\n  outer(bs, h)\n  wait 1\n  n = h.hp\n}}\n"
    );
    for src in [one, two] {
        let (today, _) = both_say(&src);
        assert!(
            today
                .iter()
                .any(|d| d.starts_with("D-REF-ACROSS-WAIT h: Hero")),
            "{today:#?}\n{src}"
        );
    }
}

/// F2: today's checker judges a chain through an unwrapped name only where
/// every link is a field (optional_judge.rs ▸ unwrapped_chain returns None
/// at a subscript), so inside `if let f` it types `f.us[0].mate` Unknown
/// and accepts reading, passing and killing it; the elaborator reports
/// each. `ldh check` (today's checker, shadow mode off) accepts.
#[test]
#[ignore = "rv68b F2: a chain through an unwrapped name and a subscript (f.us[0].mate) is accepted by today's checker"]
fn f2_a_chain_through_a_subscript_after_an_unwrapped_name_is_judged() {
    let f = "actor F 8x8 {\n  us: Ball[2]\n}\nproc hurt(b: Ball) {\n  b.hp -= 1\n}\n";
    for stmt in [
        "n = f.us[0].mate.hp",
        "hurt(f.us[0].mate)",
        "kill f.us[0].mate",
    ] {
        let src = format!("{f}proc a(f: F?) {{\n  if let f {{\n    {stmt}\n  }}\n}}\n");
        let (today, elab) = both_say(&src);
        let want = "D-OPTIONAL-UNCHECKED f.us[0].mate may be none here (its type is Ball?) | bind it to a local first, since anything may write a field between statements: if let t = f.us[0].mate { … }";
        assert_eq!(elab, [want], "the elaborator\n{src}");
        assert_eq!(today, [want], "today's checker\n{src}");
    }
}
