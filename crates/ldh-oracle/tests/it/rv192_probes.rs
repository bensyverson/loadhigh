//! Review rv192: probes of commit 2a7543b0's walk rewrite
//! (crates/ldh-lower/src/for_arrays.rs) and commit 3cdb861e's merged
//! raster and HUD schedule. A walk the rewrite reads in place must agree
//! with the interpreter, which walks a snapshot taken at loop entry
//! (rulings ▸ Hundred-twentieth round 1); a refusal by name is fine.

use crate::rv114_probes::{agrees_or_is_refused, must_agree, ticks};

/// Any of for_arrays.rs's refusals.
const REFUSED: &str = "a `for` over";

/// An `emit` in the body runs the scene's handler at once (ldh-interp
/// scheduler.rs ▸ emit), and the handler writes the walked `var` array:
/// the interpreter's snapshot keeps `a[2]` as it was, a read in place
/// sees the handler's write. for_arrays.rs ▸ Walked::writes follows calls
/// but not an `emit`'s handlers.
#[test]
fn rv192_emit_handler_writes_the_walked_array() {
    agrees_or_is_refused(
        "rv192-emit",
        r"game Rv192Emit { target: dmg, edition: 1 }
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
        REFUSED,
    );
}

/// `restore` in an expression (`if restore(0)`), not a call statement:
/// Walked::writes matches only `StmtKind::Call(restore)`.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv192_restore_in_a_condition_writes_the_walked_array() {
    agrees_or_is_refused(
        "rv192-restore",
        r"game Rv192Restore { target: dmg, edition: 1, sram: 8192 }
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
        REFUSED,
    );
}

/// A spawn in the body whose kind's field default calls a proc writing
/// the walked array.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv192_spawn_default_writes_the_walked_array() {
    agrees_or_is_refused(
        "rv192-spawndef",
        r"game Rv192SpawnDef { target: dmg, edition: 1 }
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
        REFUSED,
    );
}

/// A record construction in the body whose left-out field's default
/// calls a proc writing the walked array.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv192_record_default_writes_the_walked_array() {
    agrees_or_is_refused(
        "rv192-recdef",
        r"game Rv192RecDef { target: dmg, edition: 1 }
var a: u8[3] = [1, 2, 3]
var s: u16 = 0
var r: u8 = 0
proc bump() -> u8 {
  a[2] +%= 10
  return 1
}
record R { k: u8 = bump(), j: u8 = 2 }
scene S {
  every frame {
    s = 0
    for (i, v) in a {
      if i == 0 {
        let q = R(j: 3)
        r = q.k
      }
      s += v as u16
    }
  }
  loop { yield }
}
start S
",
        &ticks(4),
        REFUSED,
    );
}

/// A walk over a table of exactly 256 rows (an `u8[256]` has a `u16`
/// index, refused by name elsewhere): the `u8` counter's last value is
/// 255, the range's inclusive end, so a wrap would loop forever or stop
/// at 0.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv192_a_walk_over_256_rows_agrees() {
    let mut rows = String::new();
    for i in 0..256 {
        rows += &format!("  {}\n", (i * 7) % 251);
    }
    must_agree(
        "rv192-256",
        &format!(
            r"game Rv192Big {{ target: dmg, edition: 1 }}
record Cell {{ v: u8 }}
table wide: Cell (v) {{
{rows}}}
var s: u16 = 0
var n: u16 = 0
var last: u8 = 0
var t: u8 = 0
scene S {{
  every frame {{
    s = 0
    n = 0
    for (k, c) in wide {{
      s += c.v as u16
      n += 1
      last = k as u8
      if n > 300 {{ break }}
    }}
    t +%= 1
  }}
  loop {{ yield }}
}}
start S
"
        ),
        &ticks(3),
    );
}

/// Nested walks over one `var` array that nothing writes, with `break`
/// and `continue` in the inner walk and an early `return` from a proc.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv192_nested_walks_over_one_var_array_agree() {
    must_agree(
        "rv192-nested",
        r"game Rv192Nested { target: dmg, edition: 1 }
var a: u8[4] = [4, 1, 3, 2]
var pairs: u16 = 0
var firsts: u16 = 0
var t: u8 = 0
var hit: u8 = 0
proc find(w: u8) {
  hit = 99
  for (i, x) in a {
    if x == w {
      hit = i as u8
      return
    }
  }
}
scene S {
  every frame {
    pairs = 0
    firsts = 0
    for (i, x) in a {
      for (j, y) in a {
        if j == i { continue }
        if y > x + t { break }
        pairs += 1
      }
      firsts += x as u16
    }
    find(t % 5)
    a[t % 4] +%= 1
    t +%= 1
  }
  loop { yield }
}
start S
",
        &ticks(8),
    );
}

/// A `let` local in a proc bound to a `var` array, walked while the body
/// writes the `var`: the rewrite takes the `let` as stable, which holds
/// only if the ROM copies the array into the local.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv192_let_local_bound_to_a_var_array_agrees() {
    agrees_or_is_refused(
        "rv192-letalias",
        r"game Rv192LetAlias { target: dmg, edition: 1 }
var g: u8[3] = [1, 2, 3]
var s: u16 = 0
proc walk() {
  let l = g
  s = 0
  for (i, x) in l {
    if i == 0 { g[2] +%= 10 }
    s += x as u16
  }
}
scene S {
  every frame { walk() }
  loop { yield }
}
start S
",
        &ticks(4),
        REFUSED,
    );
}

/// A by-value array parameter arrives by address (array_args.rs), and
/// the rewrite takes it as stable; an `emit` in the walk's body runs a
/// handler that writes the caller's `var` the address names.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv192_emit_writes_the_var_behind_a_by_value_parameter() {
    agrees_or_is_refused(
        "rv192-paramemit",
        r"game Rv192ParamEmit { target: dmg, edition: 1 }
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
        REFUSED,
    );
}

const WAVE: &str = "let WAVE: u8[32] = [0, 1, 2, 3, 4, 5, 6, 7, 8, 7, 6, 5, 4, 3, 2, 1, 0, 255, 254, 253, 252, 251, 250, 249, 248, 249, 250, 251, 252, 253, 254, 255]";

/// A scene with `settings` (a window) over `bands`, which move every
/// tick, every third tick overrunning its frame, and ten objects at
/// y 28 when `objects` holds.
fn hud_band(settings: &str, bands: &str, objects: bool) -> String {
    let (sheet, spawn) = if objects {
        (
            "sprite ball 8x8 (dot)\nactor Ball 8x8 sprite ball {}\npool balls: Ball[10]\n",
            "  for k in 0..10 { spawn Ball(pos: ((k as px) * 12 + 8, 28)) in balls }\n",
        )
    } else {
        ("", "")
    };
    let targets: String = ["sx", "sy"]
        .iter()
        .filter(|n| bands.contains(&format!("raster {n} ")))
        .map(|n| format!("  raster {n}\n"))
        .collect();
    let fixed = if settings.contains("top") {
        "  text \"HUD\" at (0, 0) on fixed\n"
    } else if settings.contains("bottom") {
        "  text \"HUD\" at (0, 17) on fixed\n"
    } else {
        ""
    };
    format!(
        r#"game HB {{ target: dmg, edition: 1 }}
{WAVE}
{sheet}var t: u8 = 0
var i: u16 = 0
{bands}
scene Main {{
{settings}
{targets}{fixed}  text "BANDS" at (2, 4) on bg
{spawn}  loop {{
    t +%= 1
    if t % 3 == 0 {{
      i = 0
      while i < 900 max 1000 {{ i += 1 }}
    }}
    yield
  }}
}}
start Main
"#
    )
}

fn ball_art() -> Vec<ldh_ir::lir::SheetArt> {
    vec![ldh_ir::lir::SheetArt {
        name: "ball".into(),
        tiles: vec![0xFF; 2 * 16],
        width: 8,
        height: 16,
        frames: vec![vec![ldh_ir::lir::ArtObject {
            dx: 0,
            dy: 0,
            tile: 0,
            flip_x: false,
            flip_y: false,
        }]],
    }]
}

/// Runs each case's drawn frames, gathering every disagreement.
fn hud_band_cases(prefix: &str, settings: &str, cases: &[(&str, String, bool)]) {
    let mut all = Vec::new();
    for (tag, bands, objects) in cases {
        let src = hud_band(settings, bands, *objects);
        let art = if *objects { ball_art() } else { Vec::new() };
        let name = format!("{prefix}-{tag}");
        match crate::drawn_frames::every_frame_with(&name, &src, 90, &art) {
            None => return,
            Some(bad) if !bad.is_empty() => {
                all.push(format!("{name}:\n  {}", bad.join("\n  ")));
            }
            Some(_) => {}
        }
    }
    assert!(all.is_empty(), "{}", all.join("\n"));
}

/// A top HUD's split entry (line 15, for 16) followed by an entry on the
/// very next line (16, for 17): a stretch starting at line 17 or a
/// one-line stretch at 16. The split entry writes LCDC (objects on)
/// after the scroll, so on frames whose line 15 draws long its arming
/// writes LYC = 16 just after line 16 began (gbcli: `rLYC 16` at line 16,
/// tick 8, from RasterEntry0_1); no LYC interrupt followed, the entry at 16
/// never ran, and every line from 17 kept line 16's scroll. The entry now
/// raises the request itself when LY already matches (patterns.md Errata
/// 327).
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv192_top_hud_split_then_an_entry_on_the_next_line() {
    let by = |e: &str| format!("WAVE[(line +% t{e}) & 31]");
    let cases = vec![
        (
            "b17",
            format!(
                "raster sx scroll.x {{\n  lines 0..17: {}\n  lines 17..144: {}\n}}",
                by(""),
                by(" +% 3")
            ),
            false,
        ),
        (
            "one16",
            format!(
                "raster sx scroll.x {{\n  lines 0..16: {}\n  lines 16..17: t\n  lines 17..144: {}\n}}",
                by(""),
                by(" +% 3")
            ),
            false,
        ),
    ];
    hud_band_cases("rv192-topnext", "  hud top 2", &cases);
}

/// A top HUD of 2 rows splits at line 15 (for line 16). Band stretch
/// boundaries one line before and on the split, one-line stretches
/// beside it, and both axes by line under objects (b17 and one16 are F4).
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv192_top_hud_split_beside_every_stretch_boundary() {
    let by = |e: &str| format!("WAVE[(line +% t{e}) & 31]");
    let cases = vec![
        (
            "b15",
            format!(
                "raster sx scroll.x {{\n  lines 0..15: {}\n  lines 15..144: {}\n}}",
                by(""),
                by(" +% 3")
            ),
            false,
        ),
        (
            "b16",
            format!(
                "raster sx scroll.x {{\n  lines 0..16: {}\n  lines 16..144: {}\n}}",
                by(""),
                by(" +% 3")
            ),
            false,
        ),
        (
            "one15",
            format!(
                "raster sx scroll.x {{\n  lines 0..15: {}\n  lines 15..16: t\n  lines 16..144: {}\n}}",
                by(""),
                by(" +% 3")
            ),
            false,
        ),
        (
            "two15",
            format!(
                "raster sx scroll.x {{\n  lines 14..16: {}\n  lines 16..18: {}\n}}",
                by(""),
                by(" +% 3")
            ),
            false,
        ),
        (
            "xy17obj",
            format!(
                "raster sx scroll.x {{\n  lines 0..17: {}\n  lines 17..144: {}\n}}\nraster sy scroll.y {{\n  lines 0..144: {}\n}}",
                by(""),
                by(" +% 3"),
                by(" +% 9")
            ),
            true,
        ),
        (
            "xy16obj",
            format!(
                "raster sx scroll.x {{\n  lines 10..16: {}\n  lines 16..17: t\n  lines 17..30: {}\n}}\nraster sy scroll.y {{\n  lines 0..144: {}\n}}",
                by(""),
                by(" +% 3"),
                by(" +% 9")
            ),
            true,
        ),
    ];
    hud_band_cases("rv192-top", "  hud top 2", &cases);
}

/// The same schedules with no window: whether a one-line stretch's
/// entry, arming the next line's, loses it with bands alone.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv192_one_line_stretches_without_a_window() {
    let by = |e: &str| format!("WAVE[(line +% t{e}) & 31]");
    let cases = vec![
        (
            "one16",
            format!(
                "raster sx scroll.x {{\n  lines 0..16: {}\n  lines 16..17: t\n  lines 17..144: {}\n}}",
                by(""),
                by(" +% 3")
            ),
            false,
        ),
        (
            "one16obj",
            format!(
                "raster sx scroll.x {{\n  lines 0..16: {}\n  lines 16..17: t\n  lines 17..144: {}\n}}",
                by(""),
                by(" +% 3")
            ),
            true,
        ),
        (
            "ones",
            format!(
                "raster sx scroll.x {{\n  lines 20..21: t\n  lines 21..22: t +% 9\n  lines 22..23: t +% 17\n  lines 23..60: {}\n}}",
                by("")
            ),
            true,
        ),
    ];
    hud_band_cases("rv192-none", "", &cases);
}

/// A `messages` box at rows 12-13 (splits at lines 95 and 111) and a
/// bottom HUD (split at 135), with stretch boundaries beside each.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv192_bottom_splits_beside_stretch_boundaries() {
    let by = |e: &str| format!("WAVE[(line +% t{e}) & 31]");
    let cases = vec![
        (
            "m96",
            format!(
                "raster sx scroll.x {{\n  lines 90..97: {}\n  lines 97..112: {}\n  lines 112..113: t\n  lines 113..137: {}\n  lines 137..144: 7\n}}",
                by(""),
                by(" +% 3"),
                by(" +% 5")
            ),
            false,
        ),
        (
            "m95y",
            format!(
                "raster sy scroll.y {{\n  lines 94..96: {}\n  lines 96..111: {}\n  lines 111..112: t\n  lines 112..136: {}\n}}",
                by(""),
                by(" +% 3"),
                by(" +% 5")
            ),
            false,
        ),
    ];
    hud_band_cases(
        "rv192-bot",
        "  hud bottom 1\n  messages rows 2 at row 12",
        &cases,
    );
}
