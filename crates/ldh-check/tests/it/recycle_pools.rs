//! Recycling pools (04 §3 ▸ Recycling pools; rulings ▸ Thirty-first round
//! 1): a spawn into a `recycle` pool cannot fail, so it is the kind, not
//! the kind's optional, in both checkers; an `else` on it never runs
//! (W-UNREACHABLE); and a kind held in one is killable for
//! D-REF-ACROSS-WAIT (03 ▸ Actor references), since a spawn can replace a
//! member with no `kill` statement.

use super::core_elab_stmts::{probe, typed};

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

const HEAD: &str =
    "actor Shot 8x8 {\n  hp: u8 = 1\n}\npool shots: Shot[4]\npool sparks: Shot[4] recycle\n";

#[test]
fn a_spawn_into_a_recycling_pool_is_not_optional_today() {
    // 04 §3: "`let b = spawn Shot(…) in shots` is a `Shot`, not a `Shot?`",
    // so a field of it is written with no narrowing.
    let src = format!("{HEAD}proc fire() {{\n  let p = spawn Shot() in sparks\n  p.hp = 2\n}}\n");
    assert_eq!(today(&src), Vec::<String>::new());
}

#[test]
fn a_spawn_into_a_recycling_pool_passes_for_its_kind_today() {
    let src = format!(
        "{HEAD}proc hurt(s: Shot) {{\n  s.hp = 0\n}}\nproc fire() {{\n  let p = spawn Shot() in sparks\n  hurt(p)\n}}\n"
    );
    assert_eq!(today(&src), Vec::<String>::new());
}

#[test]
fn a_spawn_into_a_plain_pool_stays_optional_today() {
    // The control: the pool that can refuse still gives `Shot?`.
    let src = format!("{HEAD}proc fire() {{\n  let p = spawn Shot() in shots\n  p.hp = 2\n}}\n");
    let d = today(&src);
    assert_eq!(d.len(), 1, "{d:?}");
    assert!(d[0].starts_with("D-OPTIONAL-UNCHECKED [p]"), "{d:?}");
}

#[test]
fn the_elaborator_types_a_recycling_spawn_as_its_kind() {
    let t = typed(&format!(
        "{HEAD}proc hurt(s: Shot) {{\n  s.hp = 0\n}}\nproc fire() {{\n  let p = spawn Shot() in sparks\n  hurt(p)\n}}"
    ));
    assert!(t.contains("let p: Shot = spawn Shot in sparks"), "{t}");
}

#[test]
fn the_elaborator_still_types_a_plain_spawn_as_optional() {
    let t = typed(&format!(
        "{HEAD}proc fire() {{\n  let p = spawn Shot() in shots\n  p?.hp = 2\n}}"
    ));
    assert!(t.contains("let p: Shot? = spawn Shot in shots"), "{t}");
}

#[test]
fn the_elaborator_refuses_a_recycling_spawn_where_an_optional_is_wanted_never() {
    // A `Shot` converts to a `Shot?` (03 ▸ Optional references), so a
    // recycling spawn still stores into an optional place.
    let p = probe(&format!(
        "{HEAD}var held: Shot? = none\nproc fire() {{\n  held = spawn Shot() in sparks\n}}"
    ));
    assert!(
        p.diags.is_empty() && p.defects.is_empty(),
        "{:?} {:?}",
        p.diags,
        p.defects
    );
}

const UNREACHABLE_REMEDY: &str =
    "delete the else: a spawn into a recycle pool replaces its oldest member when it is full";

#[test]
fn an_else_on_a_recycling_spawn_statement_is_unreachable() {
    let src = format!(
        "{HEAD}proc fire() {{\n  spawn Shot() in sparks else {{\n    x = 1\n  }}\n}}\nvar x: u8 = 0\n"
    );
    assert_eq!(
        today(&src),
        [format!(
            "W-UNREACHABLE [{{\n    x = 1\n  }}] the else at :7 never runs: spawn Shot() in sparks cannot fail, since sparks is a recycle pool | {UNREACHABLE_REMEDY}"
        )]
    );
}

#[test]
fn an_else_on_a_let_of_a_recycling_spawn_is_unreachable() {
    let src = format!(
        "{HEAD}proc fire() {{\n  let p = spawn Shot(hp: 3) in sparks else {{ return }}\n  p.hp = 2\n}}\n"
    );
    assert_eq!(
        today(&src),
        [format!(
            "W-UNREACHABLE [{{ return }}] the else at :7 never runs: spawn Shot(hp: 3) in sparks cannot fail, since sparks is a recycle pool | {UNREACHABLE_REMEDY}"
        )]
    );
}

#[test]
fn an_else_on_a_plain_spawn_is_reachable() {
    let src = format!(
        "{HEAD}proc fire() {{\n  let p = spawn Shot() in shots else {{ return }}\n  p.hp = 2\n  spawn Shot() in shots else {{ return }}\n}}\n"
    );
    assert_eq!(today(&src), Vec::<String>::new());
}

#[test]
fn the_elaborator_takes_an_else_on_a_recycling_spawn() {
    // W-UNREACHABLE is the elaborator's since leaf n3OK3g (a warning no
    // judge owns; part 12 Revision 901), and it still gives the statement
    // a typed AST.
    let p = probe(&format!(
        "{HEAD}proc fire() {{\n  spawn Shot() in sparks else {{\n    x = 1\n  }}\n  let p = spawn Shot() in sparks else {{ return }}\n  p.hp = 2\n}}"
    ));
    assert!(p.defects.is_empty(), "{:?}", p.defects);
    let codes: Vec<&str> = p
        .diags
        .iter()
        .map(|d| d.split(' ').next().unwrap_or(""))
        .collect();
    assert_eq!(codes, ["W-UNREACHABLE", "W-UNREACHABLE"], "{:?}", p.diags);
    let t = p.program.unwrap_or_default();
    assert!(t.contains("spawn Shot in sparks else"), "{t}");
}

#[test]
fn a_kind_held_in_a_recycling_pool_is_killable_across_a_wait() {
    // 03 line 42: "A kind held in a `recycle` pool is killable too", with
    // no `kill` anywhere; the site is the pool's declaration.
    let src = format!(
        "{HEAD}scene Main {{\n  let p = spawn Shot() in sparks\n  wait 1\n  p.hp = 2\n}}\n"
    );
    let d = today(&src);
    assert_eq!(d.len(), 1, "{d:?}");
    assert!(
        d[0].starts_with(
            "D-REF-ACROSS-WAIT [p.hp] p: Shot is held across wait 1 (:8), and Shot can be killed (:5)"
        ),
        "{d:?}"
    );
}

#[test]
fn a_kind_held_in_a_recycling_pool_is_killable_through_its_other_pool() {
    // The kind is killable, whichever pool the reference came from.
    let src = format!(
        "{HEAD}scene Main {{\n  let p = spawn Shot() in shots else {{ return }}\n  wait 1\n  p.hp = 2\n}}\n"
    );
    let d = today(&src);
    assert_eq!(d.len(), 1, "{d:?}");
    assert!(d[0].starts_with("D-REF-ACROSS-WAIT [p.hp]"), "{d:?}");
}

#[test]
fn a_kind_in_no_recycling_pool_and_never_killed_may_cross_a_wait() {
    let src = "actor Shot 8x8 {\n  hp: u8 = 1\n}\npool shots: Shot[4]\nscene Main {\n  let p = spawn Shot() in shots else { return }\n  wait 1\n  p.hp = 2\n}\n";
    assert_eq!(today(src), Vec::<String>::new());
}

#[test]
fn a_spawn_into_a_pool_parameter_stays_optional() {
    // 04 §3: "A spawn through a pool parameter is still a `P?`, since the
    // callee cannot know which pool it was passed."
    let src = format!(
        "{HEAD}proc fire(into: pool Shot) {{\n  let p = spawn Shot() in into\n  p.hp = 2\n}}\nproc go() {{\n  fire(sparks)\n}}\n"
    );
    let d = today(&src);
    assert_eq!(d.len(), 1, "{d:?}");
    assert!(d[0].starts_with("D-OPTIONAL-UNCHECKED [p]"), "{d:?}");
}
