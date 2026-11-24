//! Leaf q5NRsa (review rv192 F1-F3): a walk over an array the body might
//! write reads a copy taken at the walk's entry, which is the snapshot the
//! interpreter walks (rulings ▸ Hundred-twentieth round; 04 ▸ 3, `for`
//! over an array), in a frame local in a `proc`, `fn` or task and in a
//! static buffer in a script or handler (crates/ldh-lower/src/
//! for_arrays.rs). A walk the rewrite can prove nothing writes reads the
//! array in place, with no copy.

use crate::rv114_probes::{must_agree, ticks};

/// The lowered program of `source`, which must check.
fn lowered(name: &str, source: &str) -> Result<ldh_ir::lir::Program, String> {
    let parses = vec![ldh_syntax::check(&format!("{name}.ldh"), source)];
    assert!(parses[0].errors().is_empty(), "{:?}", parses[0].errors());
    let checked = ldh_check::check(&parses);
    let errs: Vec<_> = checked
        .diagnostics
        .iter()
        .filter(|d| d.severity == ldh_diag::Severity::Error)
        .map(|d| format!("{:?} {}", d.code, d.message))
        .collect();
    assert!(errs.is_empty(), "{name}: checker errors {errs:?}");
    ldh_lower::lower(&checked).map_err(|e| e.to_string())
}

/// How many snapshot buffers a script's walks were given.
fn buffers(p: &ldh_ir::lir::Program) -> usize {
    p.memory
        .symbols
        .iter()
        .filter(|s| s.name.starts_with("wSnap"))
        .count()
}

/// An `emit` in the body runs the scene's handler at once, which writes
/// the walked array (rv192 F1).
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_an_emit_whose_handler_writes_the_array_walks_the_copy() {
    must_agree(
        "snap-emit",
        r"game SnapEmit { target: dmg, edition: 1 }
var a: u8[3] = [1, 2, 3]
var s: u16 = 0
scene S {
  on poke { a[2] +%= 10 }
  every frame {
    s = 0
    for (i, x) in a {
      if i == 0 { emit poke }
      s += x as u16
    }
  }
  loop { yield }
}
start S
",
        &ticks(4),
    );
}

/// `restore` in a condition puts the saved array back mid-walk (rv192 F2).
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_restore_in_a_condition_walks_the_copy() {
    must_agree(
        "snap-restore",
        r"game SnapRestore { target: dmg, edition: 1, sram: 8192 }
var xs: u8[3] = [1, 2, 3] saved
var s: u16 = 0
var t: u8 = 0
scene S {
  every frame {
    xs[2] = 40
    save(0)
    xs[2] = 1
    s = 0
    for (i, x) in xs {
      if i == 0 {
        if restore(0) { t +%= 1 }
      }
      s += x as u16
    }
  }
  loop { yield }
}
start S
",
        &ticks(4),
    );
}

/// A spawn runs every field default of its kind, one of which calls a
/// proc that writes the array (rv192 F3).
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_spawn_whose_default_writes_the_array_walks_the_copy() {
    must_agree(
        "snap-spawn",
        r"game SnapSpawn { target: dmg, edition: 1 }
var a: u8[3] = [1, 2, 3]
var s: u16 = 0
proc bump() -> u8 {
  a[2] +%= 10
  return 1
}
actor K 8x8 {
  x: u8 = bump()
  loop { yield }
}
pool ks: K[8]
scene S {
  every frame {
    s = 0
    for (i, v) in a {
      if i == 0 { spawn K in ks }
      s += v as u16
    }
  }
  loop { yield }
}
start S
",
        &ticks(4),
    );
}

/// Nested walks over one array the inner body writes: each walk has its
/// own copy, the inner one taken afresh at each outer element.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_nested_walks_over_one_written_array_agree() {
    must_agree(
        "snap-nested",
        r"game SnapNested { target: dmg, edition: 1 }
var a: u8[4] = [4, 1, 3, 2]
var s: u16 = 0
var t: u8 = 0
scene S {
  every frame {
    s = 0
    for (i, x) in a {
      for (j, y) in a {
        if j == 0 { a[3] +%= x }
        if y > x + t { break }
        s +%= (x as u16) * (y as u16)
      }
      a[0] +%= 1
    }
    t +%= 1
  }
  loop { yield }
}
start S
",
        &ticks(6),
    );
}

/// A proc called from the body walks the same array and writes it: the
/// proc's walk copies into its frame, the scene's into its buffer.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_walk_in_a_proc_the_body_calls_agrees() {
    must_agree(
        "snap-proc",
        r"game SnapProc { target: dmg, edition: 1 }
var a: u8[3] = [1, 2, 3]
var s: u16 = 0
var u: u16 = 0
proc tally() {
  u = 0
  for x in a {
    a[2] +%= 5
    u += x as u16
  }
}
scene S {
  every frame {
    s = 0
    for (i, x) in a {
      if i == 0 { tally() }
      s += x as u16
    }
  }
  loop { yield }
}
start S
",
        &ticks(4),
    );
}

/// 130 `u16`s, 260 bytes, more than a page.
fn big(walker: &str, body: &str) -> String {
    let items: Vec<String> = (0..130).map(|i| ((i * 37) % 1000).to_string()).collect();
    format!(
        r"game SnapBig {{ target: dmg, edition: 1 }}
var big: u16[130] = [{}]
var s: u16 = 0
{walker}
scene S {{
  every frame {{
{body}
  }}
  loop {{ yield }}
}}
start S
",
        items.join(", ")
    )
}

/// A script's buffer may pass a page: a walk over 260 bytes it writes.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_script_walk_over_an_array_wider_than_a_page_agrees() {
    let body = "    s = 0\n    for (i, x) in big {\n      if i == 0 { big[129] +%= 1 }\n      s +%= x\n    }";
    must_agree("snap-big", &big("", body), &ticks(4));
}

/// A frame may pass a page (Ben's ruling, 2026-11-21; leaf `Zu3wlV`; 06
/// Revision 1305, patterns.md Errata 418), so a `proc`'s copy of 260 bytes
/// lowers and agrees, in a frame of 264; before, it was refused as "a
/// callable whose frame passes one page". The walk with nothing written
/// reads in place and builds too.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_proc_copy_wider_than_a_page_agrees() {
    let walker = "proc walk() {\n  s = 0\n  for (i, x) in big {\n    if i == 0 { big[129] +%= 1 }\n    s +%= x\n  }\n}";
    must_agree("snap-big-proc", &big(walker, "    walk()"), &ticks(4));
    let reads = "proc walk() {\n  s = 0\n  for x in big { s +%= x }\n}";
    must_agree("snap-big-read", &big(reads, "    walk()"), &ticks(3));
}

/// A body that waits over a `var` array another trail writes meanwhile:
/// a scene has one instance, so its buffer holds across the wait.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_waiting_walk_over_a_written_var_array_agrees() {
    must_agree(
        "snap-wait",
        r"game SnapWait { target: dmg, edition: 1 }
var a: u8[3] = [1, 2, 3]
var s: u16 = 0
var seen: u8 = 0
scene S {
  every frame { a[2] +%= 1 }
  loop {
    s = 0
    for x in a {
      seen = x
      s += x as u16
      wait 1
    }
  }
}
start S
",
        &ticks(10),
    );
}

/// The same walk in a task, whose frame holds the copy across its waits.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_waiting_walk_in_a_task_agrees() {
    must_agree(
        "snap-task",
        r"game SnapTask { target: dmg, edition: 1 }
var a: u8[3] = [1, 2, 3]
var s: u16 = 0
task tally() {
  s = 0
  for x in a {
    s += x as u16
    wait 1
  }
}
scene S {
  every frame { a[2] +%= 1 }
  loop { await tally() }
}
start S
",
        &ticks(10),
    );
}

/// A pooled kind's slots share its code, and a static buffer is one, so
/// a copy held across a wait there is refused by name; the same walk
/// with no wait builds.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_waiting_walk_in_a_pooled_kind_is_refused_by_name() {
    let src = |body: &str| {
        format!(
            r"game SnapPool {{ target: dmg, edition: 1 }}
var a: u8[3] = [1, 2, 3]
var s: u16 = 0
actor K 8x8 {{
  loop {{
    for x in a {{
      s +%= x as u16
{body}
    }}
    yield
  }}
}}
pool ks: K[2]
scene S {{
  spawn K in ks
  spawn K in ks
  every frame {{ a[2] +%= 1 }}
  loop {{ yield }}
}}
start S
"
        )
    };
    let why = lowered("snap-pool", &src("      wait 1")).expect_err("refused");
    assert!(
        why.contains(
            "a `for` over an array that needs a copy, whose body waits, in a pooled kind's code"
        ),
        "{why}"
    );
    must_agree("snap-pool-now", &src("      a[0] +%= 1"), &ticks(4));
}

/// A script's local array has no computed index on the ROM, so a walk
/// over one walks its copy.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_walk_over_a_script_local_array_agrees() {
    must_agree(
        "snap-local",
        r"game SnapLocal { target: dmg, edition: 1 }
var s: u16 = 0
var t: u8 = 0
scene S {
  every frame {
    var local: u8[4] = [1, 2, 3, t]
    s = 0
    for (i, x) in local {
      if i == 0 { local[3] = 200 }
      s += x as u16
    }
    t +%= 1
  }
  loop { yield }
}
start S
",
        &ticks(4),
    );
}

/// The walked array at a computed index, whose index the body moves, and
/// an array computed by an expression (a literal, a `fn`'s value): each
/// is evaluated once, at the walk's entry.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_walk_over_an_indexed_or_computed_array_agrees() {
    must_agree(
        "snap-exprs",
        r"game SnapExprs { target: dmg, edition: 1 }
var grid: u8[3][4] = [[1, 2, 3, 4], [5, 6, 7, 8], [9, 10, 11, 12]]
var k: u8 = 0
var s: u16 = 0
var l: u16 = 0
var f: u16 = 0
var t: u8 = 0
fn row(n: u8) -> u8[3] { return [n, n + 1, n + 2] }
scene S {
  every frame {
    s = 0
    for x in grid[k] {
      k = (k + 1) % 3
      s += x as u16
    }
    l = 0
    for x in [t, t + 1, 2] { l += x as u16 }
    f = 0
    for x in row(t) { f += x as u16 }
    t +%= 1
  }
  loop { yield }
}
start S
",
        &ticks(5),
    );
}

/// A by-value array parameter of a proc whose `emit` runs a handler
/// writing the caller's `var`: the proc takes its own copy of the
/// argument (placed.rs ▸ runs_code), and the walk, which judges a
/// parameter by what its body runs, copies that too. Agreement only: an
/// in-place read agrees here as well.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_walk_over_a_by_value_parameter_a_handler_writes_agrees() {
    must_agree(
        "snap-param",
        r"game SnapParam { target: dmg, edition: 1 }
var g: u8[3] = [1, 2, 3]
var s: u16 = 0
proc walk(xs: u8[3]) {
  s = 0
  for (i, x) in xs {
    if i == 0 { emit poke }
    s += x as u16
  }
}
scene S {
  on poke { g[2] +%= 10 }
  every frame { walk(g) }
  loop { yield }
}
start S
",
        &ticks(4),
    );
}

/// An array of records in a script's buffer, read through the cursor.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_walk_over_written_records_agrees() {
    must_agree(
        "snap-records",
        r"game SnapRecords { target: dmg, edition: 1 }
record P { x: u8, y: u8 }
var ps: P[3] = [P(x: 1, y: 2), P(x: 3, y: 4), P(x: 5, y: 6)]
var s: u16 = 0
scene S {
  every frame {
    s = 0
    for (i, p) in ps {
      if i == 0 { ps[2].x +%= 10 }
      s += (p.x as u16) + (p.y as u16)
    }
  }
  loop { yield }
}
start S
",
        &ticks(4),
    );
}

/// A body the rewrite proves writes nothing reads the array in place:
/// no buffer; one that writes it gets one.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_only_a_walk_that_may_write_its_array_gets_a_buffer() {
    let src = |body: &str| {
        format!(
            r"game SnapFast {{ target: dmg, edition: 1 }}
var a: u8[3] = [1, 2, 3]
var s: u16 = 0
scene S {{
  every frame {{
    for x in a {{
      s += x as u16
{body}
    }}
  }}
  loop {{ yield }}
}}
start S
"
        )
    };
    let fast = lowered("snap-fast", &src("")).expect("lowers");
    assert_eq!(buffers(&fast), 0);
    let copied = lowered("snap-copied", &src("      a[0] +%= 1")).expect("lowers");
    assert_eq!(buffers(&copied), 1);
}

/// A kind with no pool has one slot, so its buffer holds across a wait.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_waiting_walk_in_an_unpooled_kind_agrees() {
    must_agree(
        "snap-single",
        r"game SnapSingle { target: dmg, edition: 1 }
var a: u8[3] = [1, 2, 3]
var s: u16 = 0
actor W 8x8 {
  loop {
    for x in a {
      s +%= x as u16
      wait 1
    }
  }
}
scene S {
  spawn W
  every frame { a[2] +%= 1 }
  loop { yield }
}
start S
",
        &ticks(10),
    );
}

/// Another actor's `kill` only marks it, its `finally` running in phase
/// 5 (ldh-interp lifecycle.rs ▸ kill), so a body whose `kill` ends a
/// race whose `finally` writes the array reads it in place, no buffer.
#[test]
fn a_kill_of_another_actor_reads_in_place() {
    let src = r"game SnapKill { target: dmg, edition: 1 }
var a: u8[3] = [1, 2, 3]
var s: u16 = 0
var t: u8 = 0
actor K 8x8 {
  race { wait 999 } with { wait 999 } finally { a[2] +%= 10 }
}
pool ks: K[4]
scene S {
  spawn K in ks
  spawn K in ks
  spawn K in ks
  every frame {
    s = 0
    for (i, x) in a {
      if i == 0 {
        for k in ks {
          kill k
          break
        }
        t = a[2]
      }
      s += x as u16
    }
  }
  loop { yield }
}
start S
";
    assert_eq!(buffers(&lowered("snap-kill", src).expect("lowers")), 0);
    must_agree("snap-kill", src, &ticks(5));
}
