//! Review rv188's probes of 9a8ea37d (dead regions) and d529865e (constant
//! tables of records, the save words in WRAM), each built and compared with
//! the interpreter tick by tick.

use crate::rv114_probes::must_agree;

const PRESS: &str = r#"{"ticks": 6, "keys": [[1, ["a"]], [2, []]], "pokes": []}"#;

/// `E`, the one actor of pool `es`, runs `BODY` when A is pressed. `K`'s
/// default kills it; `M`'s kills it only when `g` is 99 (never), so a spawn
/// of `M` is a pending stop that stops nothing. `boom` kills `E`.
const BASE: &str = r#"game Rv188 { target: dmg, edition: 1 }
var after: u8 = 0
var fin: u8 = 0
var g: u8 = 5
var v: u8 = 0
var w: u8 = 0
var other: u8 = 0
pool es: E[1]
pool ws: W[2]
actor W 8x8 {
  loop { yield }
}
record R { b: u8 = note() }
record R2 { b: u8 = note2() }
proc note() -> u8 {
  NOTE
  return 1
}
proc note2() -> u8 {
  NOTE2
  return 2
}
proc doom() -> u8 {
  for e in es {
    kill e
  }
  return 1
}
proc maybe() -> u8 {
  if g == 99 {
    for e in es {
      kill e
    }
  }
  return 1
}
actor KQ 8x8 {
  q: R = R(b: 2)
  q2: R2 = R2(b: 2)
  x: u8 = doom()
  loop { yield }
}
actor MQ 8x8 {
  q: R = R(b: 2)
  q2: R2 = R2(b: 2)
  x: u8 = maybe()
  loop { yield }
}
actor E 8x8 {
  on press a {
    BODY
  }
  loop { yield }
}
scene S {
  on boom {
    for e in es {
      kill e
    }
  }
  spawn W in ws
  spawn W in ws
  spawn E in es
  loop { yield }
}
start S
"#;

fn base(body: &str, note: &str, note2: &str) -> String {
    BASE.replace("BODY", body)
        .replace("NOTE2", note2)
        .replace("NOTE", note)
}

fn go(name: &str, body: &str, note: &str, note2: &str) {
    must_agree(name, &base(body, note, note2), PRESS);
}

const K: &str = "spawn KQ(q: R(), q2: R2())\n    after = 1";
#[allow(dead_code)]
const M: &str = "spawn MQ(q: R(), q2: R2())\n    after = 1";

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv188_k_for_pool() {
    go(
        "rv188-forpool",
        K,
        "for e in es {\n    emit boom\n    v += 1\n  }\n  w = 3",
        "g += 1",
    );
}

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv188_k_two_procs_emit_and_temps() {
    go(
        "rv188-two",
        K,
        "w = (g + 3) * 2\n  emit boom\n  v = (w + g) + 3",
        "emit boom\n  g = (v + 1) + 4",
    );
}

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv188_k_spawn_in_proc() {
    go(
        "rv188-spawn-in",
        K,
        "let m = spawn MQ\n  emit boom\n  v = 7",
        "g += 1",
    );
}

/// Begun alive: the interpreter refuses a call in an expression that stops
/// its trail (question 352), so this may be refused.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv188_control_idle() {
    go("rv188-idle", "v = 1", "g += 1", "g += 1");
}

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv188_k_spawn_args_in_for_over_pool() {
    go(
        "rv188-for-spawn",
        "for w in ws {\n      spawn KQ(q: R(), q2: R2())\n      after += 1\n    }\n    fin = 9",
        "emit boom\n  g = 7",
        "g += 1",
    );
}

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv188_k_spawn_args_in_race_with_finally() {
    go(
        "rv188-race-spawn",
        "race {\n      spawn KQ(q: R(), q2: R2())\n      after = 1\n      wait 5\n    } with {\n      wait 9\n    } finally {\n      fin = after + 7\n    }",
        "g = 7",
        "g += 1",
    );
}

const LEAVES: &str = r#"game Rv188Leaves { target: dmg, edition: 1 }
enum Mood { calm, angry, sad }
record Cell { lit: bool = false, d: i8 = 0, m: Mood = Mood.calm, w: i16 = 0, f: fx = 0.5 }
record Row { cells: Cell[2], tag: u8 = 1 }
let ZERO: u8 = 0
let ROWS: Row[3] = [
  Row(cells: [Cell(lit: true, d: -3, m: Mood.sad, w: -300, f: 1.25), Cell(d: 100, w: 32767)], tag: 9),
  Row(cells: [Cell(m: Mood.angry, w: -32768, f: -2.5), Cell(lit: true, d: -128)]),
  Row(cells: [Cell(), Cell(d: -1, w: -1, f: 0.0)], tag: 200),
]
let GRID: Cell[2][2] = [
  [Cell(d: 1), Cell(d: -2, lit: true)],
  [Cell(w: 500), Cell(m: Mood.sad)],
]
let SHIFTED: u8[3] = [ZERO + 4, 5, ZERO + 6]
var t: u8 = 0
var a: i8 = 0
var b: i16 = 0
var c: u8 = 0
var d: Mood = Mood.calm
var e: fx = 0.0
var f: bool = false
var g: i8 = 0
var h: u8 = 0
scene S {
  every frame {
    a = ROWS[t % 3].cells[(t / 3) % 2].d
    b = ROWS[(t + 1) % 3].cells[t % 2].w
    c = ROWS[(t + 2) % 3].tag +% SHIFTED[t % 3]
    d = ROWS[t % 3].cells[t % 2].m
    e = ROWS[t % 3].cells[(t + 1) % 2].f
    f = GRID[t % 2][(t / 2) % 2].lit
    g = GRID[(t + 1) % 2][t % 2].d
    h = SHIFTED[SHIFTED[t % 3] - 4]
    t += 1
  }
  loop { yield }
}
start S
"#;

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv188_constant_leaf_types_and_two_dimensions() {
    must_agree("rv188-leaves", LEAVES, &crate::rv114_probes::ticks(24));
}

/// A constant past 256 bytes (120 records of 3 bytes), indexed by a byte
/// and by a 16-bit counter: the cursor's offset passes a byte.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv188_constant_past_256_bytes_at_a_computed_index() {
    let rows: Vec<String> = (0..120)
        .map(|i| format!("Pair(a: {}, b: {})", i * 7 % 256, i * 601 % 65536))
        .collect();
    let src = format!(
        "game Rv188Big {{ target: dmg, edition: 1 }}\nrecord Pair {{ a: u8 = 0, b: u16 = 0 }}\nlet BIG: Pair[120] = [{}]\nvar t: u8 = 0\nvar a: u8 = 0\nvar b: u16 = 0\nvar c: u16 = 0\nscene S {{\n  every frame {{\n    a = BIG[t % 120].a\n    b = BIG[119 - t % 120].b\n    c = BIG[(t +% t) % 120].b +% BIG[(t + 100) % 120].a as u16\n    t += 1\n  }}\n  loop {{ yield }}\n}}\nstart S\n",
        rows.join(", ")
    );
    must_agree("rv188-big", &src, &crate::rv114_probes::ticks(130));
}

/// The same 120 records as a `table` (Errata 240's cursor, before d529865e):
/// the ROM table is not page-aligned and its cursor is no `crossing`
/// pointer, so a 16-bit leaf lying across a page boundary reads its high
/// byte from the wrong page.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv188_table_rows_past_a_page_boundary() {
    let rows: Vec<String> = (0..120)
        .map(|i| format!("  R{i}: {} {}", i * 7 % 256, i * 601 % 65536))
        .collect();
    let src = format!(
        "game Rv188Tab {{ target: dmg, edition: 1 }}\nrecord Pair {{ a: u8 = 0, b: u16 = 0 }}\ntable tb: Pair (a, b) {{\n{}\n}}\nvar t: u8 = 0\nvar r: tb.Row = tb.R0\nvar b: u16 = 0\nscene S {{\n  every frame {{\n    r = (119 - t % 120) as tb.Row\n    b = tb[r].b\n    t += 1\n  }}\n  loop {{ yield }}\n}}\nstart S\n",
        rows.join("\n")
    );
    must_agree("rv188-table", &src, &crate::rv114_probes::ticks(130));
}

/// A 5-record constant (15 bytes) behind a padding constant of `pad` bytes
/// read first: where the pad leaves the table's start 2 bytes short of a
/// page, a record's 16-bit leaf straddles it. Which `pad` does depends on
/// the linker's placement, so every pad is tried.
fn small_table(pad: usize) -> String {
    let filler: Vec<String> = (0..pad.max(1)).map(|i| (i % 251).to_string()).collect();
    format!(
        "game Rv188Small {{ target: dmg, edition: 1 }}\nrecord Pair {{ a: u8 = 0, b: u16 = 0 }}\nlet PAD: u8[{}] = [{}]\nlet SMALL: Pair[5] = [Pair(a: 1, b: 40001), Pair(a: 2, b: 40002), Pair(a: 3, b: 40003), Pair(a: 4, b: 40004), Pair(a: 5, b: 40005)]\nvar t: u8 = 0\nvar p: u8 = 0\nvar b: u16 = 0\nscene S {{\n  every frame {{\n    p = PAD[t % {}]\n    b = SMALL[t % 5].b\n    t += 1\n  }}\n  loop {{ yield }}\n}}\nstart S\n",
        pad.max(1),
        filler.join(", "),
        pad.max(1)
    )
}

/// Pad 30 put a record's 16-bit leaf across a page when this was written; the
/// full sweep is the pre-release test below.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv188_f1_small_constant_across_a_page_boundary() {
    for pad in 28..33 {
        must_agree(
            &format!("rv188-small-{pad}"),
            &small_table(pad),
            &crate::rv114_probes::ticks(8),
        );
    }
}

#[test]
#[ignore = "pre-release: 256 builds, about 35 s"]
fn prerelease_rv188_f1_small_constant_at_every_pad() {
    for pad in 0..256 {
        must_agree(
            &format!("rv188-small-{pad}"),
            &small_table(pad),
            &crate::rv114_probes::ticks(8),
        );
    }
}

fn saved_game(extra: &str) -> String {
    format!(
        "game Rv188Sv {{ target: dmg, edition: 1, sram: 8192 }}\nvar best: u8 = 1 saved\nvar seen: u8 = 0\nvar got: u8 = 0\n{extra}\nscene S {{\n  loop {{ yield }}\n}}\nstart S\n"
    )
}

/// A `saved` var and no save built-in anywhere: no words are placed, none
/// are wanted.
#[test]
fn rv188_saved_var_without_any_save_builtin_builds() {
    must_agree(
        "rv188-sv-none",
        &saved_game(""),
        &crate::rv114_probes::ticks(3),
    );
}

/// Only `has_save`, only in a proc.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv188_has_save_only_in_a_proc() {
    let src = saved_game("proc probe() {\n  seen += 1\n  if has_save(0) { got = 1 }\n}").replace(
        "  loop { yield }",
        "  every frame { probe() }\n  loop { yield }",
    );
    must_agree("rv188-sv-has", &src, &crate::rv114_probes::ticks(4));
}

/// Only `restore`, only in a proc.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv188_restore_only_in_a_proc() {
    let src = saved_game("proc rewind() {\n  got = 7\n  restore(0)\n}")
        .replace("  loop { yield }", "  rewind()\n  loop { yield }");
    must_agree("rv188-sv-restore", &src, &crate::rv114_probes::ticks(4));
}
