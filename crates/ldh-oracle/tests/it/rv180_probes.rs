//! Review rv180's probes (002817b5, 29b30ca0, 3b8fcb4c). Names carry the
//! `rv180-` prefix: must_agree's work folder is shared by name.

use crate::rv114_probes::{must_agree, ticks};

/// A spawn as a value whose argument is the reference the spawn before it
/// made: forward may read the argument from the first spawn's temporary,
/// which the second spawn's `at` reuses and the backend writes before it
/// reads the arguments (ldh-gb calls.rs ▸ spawn).
const SPAWN_LINK: &str = r#"game Rv180Link { target: dmg, edition: 1 }
actor K 8x8 {
  v: u8 = 0
  link: K? = none
  loop { yield }
}
pool ks: K[3]
var r: K? = none
var q: K? = none
var got: u8 = 0
var same: u8 = 0
scene S {
  r = spawn K(v: 5) in ks
  q = spawn K(v: 9, link: r) in ks
  wait 1
  if let x = q {
    if let y = x.link { got = y.v }
  }
  loop { yield }
}
start S
"#;

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv180_a_spawns_argument_is_the_reference_before_it() {
    must_agree("rv180-link", SPAWN_LINK, &ticks(4));
}

/// [`SPAWN_LINK`] with a one-slot pool: the second spawn finds none, so
/// no argument is stored and the statement's `else` runs.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv180_a_spawns_argument_with_a_full_pool_and_an_else_agrees() {
    let src = SPAWN_LINK.replace("K[3]", "K[1]").replace(
        "  q = spawn K(v: 9, link: r) in ks\n",
        "  spawn K(v: 9, link: r) in ks else {\n    same = 7\n  }\n",
    );
    must_agree("rv180-linkfull", &src, &ticks(4));
}

/// [`SPAWN_LINK`] with a `wait` between the spawns, which ends forward's
/// block: the control, expected to agree.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv180_a_spawns_argument_across_a_wait_agrees() {
    let src = SPAWN_LINK.replace(
        "  q = spawn K(v: 9, link: r) in ks\n",
        "  wait 1\n  q = spawn K(v: 9, link: r) in ks\n",
    );
    must_agree("rv180-linkwait", &src, &ticks(5));
}

/// A `finally` that walks its own pool, reached by a stop at a `kill`
/// of the caller's own slot: `KILL` is filled in with the statement.
fn walk_in_finally(kill: &str) -> String {
    r#"game Rv180Fin { target: dmg, edition: 1 }
var n: u8 = 99
var m: u8 = 99
var fin: u8 = 0
proc zap(e: K) -> u8 {
  kill e
  return 1
}
actor K 8x8 {
  id: u8 = 0
  yield
  if id == 1 {
    race {
      wait 50
    } with {
      wait 2
      KILL
      fin = 77
    } finally {
      fin += 1
      n = 0
      for k in ks { n += 1 }
    }
  }
  loop { yield }
}
pool ks: K[3]
scene S {
  spawn K(id: 1) in ks
  spawn K(id: 2) in ks
  wait 6
  m = 0
  for k in ks { m += 1 }
  loop { yield }
}
start S
"#
    .replace("KILL", kill)
}

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv180_own_kill_then_a_walk_in_finally() {
    must_agree("rv180-finkill", &walk_in_finally("kill"), &ticks(9));
}

/// An own `kill` two races deep: both `finally` bodies still run, inner
/// first, each walking the pool with the dying actor already skipped.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv180_own_kill_two_races_deep_runs_both_finals_marked() {
    let src = r#"game Rv180Deep { target: dmg, edition: 1 }
var fin: u8 = 0
var a: u8 = 99
var b: u8 = 99
var after: u8 = 0
actor K 8x8 {
  id: u8 = 0
  yield
  if id == 1 {
    race {
      race {
        wait 50
      } with {
        wait 2
        kill
        after = 1
      } finally {
        fin = fin * 10 + 1
        a = 0
        for k in ks { a += 1 }
      }
    } with {
      wait 50
    } finally {
      fin = fin * 10 + 2
      b = 0
      for k in ks { b += 1 }
    }
  }
  loop { yield }
}
pool ks: K[3]
scene S {
  spawn K(id: 1) in ks
  spawn K(id: 2) in ks
  wait 8
  loop { yield }
}
start S
"#;
    must_agree("rv180-deepkill", src, &ticks(10));
}

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv180_kill_by_reference_then_a_walk_in_finally() {
    must_agree(
        "rv180-finzap",
        &walk_in_finally("let v = zap(self)"),
        &ticks(9),
    );
}

/// A kill of the caller's own slot by reference two races deep:
/// the inner `finally` first, then the outer.
const NESTED_ZAP: &str = r#"game Rv180Nest { target: dmg, edition: 1 }
var fin: u8 = 0
var tf: u8 = 0
var after: u8 = 0
proc zap(e: K) -> u8 {
  kill e
  return 1
}
actor K 8x8 {
  id: u8 = 0
  yield
  race {
    race {
      wait 50
    } with {
      wait 2
      if id == 1 { let v = zap(self) }
      after = after + 1
    } finally {
      fin = fin * 10 + 1
    }
  } with {
    wait 50
  } finally {
    fin = fin * 10 + 2
  }
  loop { yield }
}
pool ks: K[3]
scene S {
  spawn K(id: 1) in ks
  loop { yield }
}
start S
"#;

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv180_a_kill_by_reference_in_nested_races_agrees() {
    must_agree("rv180-nestzap", NESTED_ZAP, &ticks(8));
}

/// A text at a column that is the owner's field read through the saved
/// base inside a pool walk (`Operand::Saved`, `pop hl` / `push hl`), its
/// row the item's: ldh-gb text.rs ▸ place pushes the row before it loads
/// the column.
const WALK_TEXT: &str = r#"game Rv180Walk { target: dmg, edition: 1 }
actor K 8x8 {
  y: u8 = 0
  loop { yield }
}
pool ks: K[2]
scene S {
  c: u8 = 4
  spawn K(y: 3) in ks
  spawn K(y: 6) in ks
  wait 1
  for k in ks {
    text "ABCDEFGHIJKLMNOP" at (c, k.y)
  }
  loop { yield }
}
start S
"#;

/// [`WALK_TEXT`]'s shape for a `blit` (ldh-gb pictures.rs ▸ blit pushes
/// the row the same way), the picture's art absent.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv180_a_blit_at_an_owner_field_in_a_walk_agrees() {
    let src = WALK_TEXT
        .replace(
            "game Rv180Walk { target: dmg, edition: 1 }\n",
            "game Rv180Blit { target: dmg, edition: 1 }\npicture pic 32x16 from \"pic.pixels\"\n",
        )
        .replace(
            "    text \"ABCDEFGHIJKLMNOP\" at (c, k.y)\n",
            "    blit(pic, c, k.y)\n",
        );
    must_agree("rv180-walkblit", &src, &ticks(4));
}

/// The blit probe with the column a `var`: the control.
#[test]
fn rv180_a_blit_at_a_var_in_a_walk_agrees() {
    let src = WALK_TEXT
        .replace(
            "game Rv180Walk { target: dmg, edition: 1 }\n",
            "game Rv180BlitVar { target: dmg, edition: 1 }\npicture pic 32x16 from \"pic.pixels\"\n",
        )
        .replace("scene S {\n  c: u8 = 4\n", "var c: u8 = 4\nscene S {\n")
        .replace(
            "    text \"ABCDEFGHIJKLMNOP\" at (c, k.y)\n",
            "    blit(pic, c, k.y)\n",
        );
    must_agree("rv180-walkblitvar", &src, &ticks(4));
}

/// [`WALK_TEXT`] with the column a `var` (an absolute place): the
/// control, expected to agree.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv180_a_text_at_a_var_in_a_walk_agrees() {
    let src = WALK_TEXT.replace("scene S {\n  c: u8 = 4\n", "var c: u8 = 4\nscene S {\n");
    must_agree("rv180-walkvar", &src, &ticks(4));
    if let Some(d) = crate::text_cells::cell_differences("rv180-walkvarcells", &src, 4) {
        assert!(d.is_empty(), "{}", d.join("\n"));
    }
}

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv180_a_text_at_an_owner_field_in_a_walk_agrees() {
    must_agree("rv180-walk", WALK_TEXT, &ticks(4));
    if let Some(d) = crate::text_cells::cell_differences("rv180-walkcells", WALK_TEXT, 4) {
        assert!(d.is_empty(), "{}", d.join("\n"));
    }
}
