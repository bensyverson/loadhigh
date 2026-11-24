//! Review rv152's probes of commit f2d63fa7 (leaf wahleh): spawn points on
//! the ROM against the interpreter (crates/ldh-interp/src/stream.rs), at
//! the edges spawns.rs does not reach, and the lowering's refusals at
//! their limits. Each probe asserts what the language requires, so a red
//! probe is a finding.

use crate::rv114_probes::{must_agree, ticks};

/// A map exactly a screen and one cell on both axes (21 × 19, camera max
/// (8, 8)), built as `rom: 32k` so points.asm's bank 1 is the fixed one.
/// Every cell is always in the band, so nothing respawns; four actors
/// walk out of the four corners a pixel a tick while the camera rocks
/// between 0 and 8 on both axes, so each despawn line moves under its
/// actor near 0 and near the map's far edges: x behind at camera − 40,
/// ahead at camera + 192; y behind at camera − 40, ahead at camera + 176.
/// Kills a mutant that compares positions unsigned, or reads `PE_LINE*`
/// off by a byte, or tests only x.
const EDGES: &str = "game Edges { target: dmg, edition: 1, rom: 32k }
tiles ts (empty)
var t: u16 = 0
actor L 8x8 {
  loop {
    pos.x -= 1
    yield
  }
}
actor R 8x8 {
  loop {
    pos.x += 1
    yield
  }
}
actor U 8x8 {
  loop {
    pos.y -= 1
    yield
  }
}
actor D 8x8 {
  loop {
    pos.y += 1
    yield
  }
}
map edge cell 8 legend { '.': empty, 'l': empty spawn L, 'r': empty spawn R, 'u': empty spawn U, 'd': empty spawn D } \"\"\"
@ROWS@
\"\"\"
scene Level {
  map edge
  every frame {
    t += 1
    if t % 16 < 8 {
      camera.x += 1
      camera.y += 1
    } else {
      camera.x -= 1
      camera.y -= 1
    }
  }
  wait 9999
}
start Level
";

fn grid(cells: &[(usize, usize, char)], cols: usize, rows: usize) -> String {
    let mut g = vec![vec!['.'; cols]; rows];
    for &(c, r, ch) in cells {
        g[r][c] = ch;
    }
    g.into_iter()
        .map(|r| r.into_iter().collect::<String>())
        .collect::<Vec<_>>()
        .join("\n")
}

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv152_screen_plus_one_despawns_on_every_edge_agree() {
    let src = EDGES.replace(
        "@ROWS@",
        &grid(
            &[(0, 0, 'l'), (20, 0, 'r'), (0, 18, 'u'), (20, 18, 'd')],
            21,
            19,
        ),
    );
    must_agree("rv152-edges", &src, &ticks(230));
}

/// Two orderings within phase 5 on a 32 × 18 map (within the hardware
/// map, so unringed and free of the camera-speed check; camera max 96).
///
/// `K` (column 2, a pool of 1) walks left 2 px a tick and kills itself on
/// the tick it reaches −40, the very tick its despawn line (camera 0 − 40)
/// would take it: the `kill` wins and spends the point, so when the camera
/// leaves (tick 40) and comes back (tick 170) nothing is made. Kills a
/// mutant without PointsDespawn's bit 6 test (it would arm the point and
/// make `K` again at tick 170).
///
/// `W` (column 3, x 24, a pool of 1; its band is camera 0 to 47) waits
/// for `go`. At tick 40 the camera jumps to 48 (its cell leaves the band)
/// and `W` walks right 5 px a tick; once it is at 239 the camera steps
/// back to 47, so on one tick its actor is past the line ahead (47 + 192;
/// at 48 it was not) and its cell enters the band again: the despawn
/// frees the slot and the point, armed, is made again into that slot the
/// same tick, under the bumped generation. That `W` is despawned in turn
/// with its cell in the band (not made again), then the camera goes to
/// 96 and back to 0, making `W` a third time.
const KILLS: &str = "game Kills { target: dmg, edition: 1 }
tiles ts (empty)
var t: u16 = 0
var ax: px = 0
var go: bool = false
var stepped: bool = false
var kn: u8 = 0
var wn: u8 = 0
actor K 8x8 {
  kn += 1
  loop {
    pos.x -= 2
    if pos.x <= -40 {
      kill
    }
    yield
  }
}
pool ks: K[1]
actor W 8x8 {
  wn += 1
  wait until go
  loop {
    pos.x += 5
    ax = pos.x
    yield
  }
}
pool ws: W[1]
map wide cell 8 legend { '.': empty, 'k': empty spawn K in ks, 'w': empty spawn W in ws } \"\"\"
@ROWS@
\"\"\"
scene Level {
  map wide
  every frame {
    t += 1
    if t == 40 {
      camera.x = 48
      go = true
    } else if t == 150 {
      camera.x = 96
    } else if t == 170 {
      camera.x = 0
    }
    if !stepped && t > 40 && ax >= 239 {
      camera.x = 47
      stepped = true
    }
  }
  wait 9999
}
start Level
";

#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv152_kill_on_the_despawn_tick_and_despawn_with_reentry_agree() {
    let src = KILLS.replace("@ROWS@", &grid(&[(2, 0, 'k'), (3, 1, 'w')], 32, 18));
    must_agree("rv152-kills", &src, &ticks(200));
}

/// The spent write ($FF), on a 32 × 18 map: the start makes `W` at column
/// 2 (generation 0), which kills itself, spending its point. The camera
/// leaves at tick 3 (96: its band ends before 40) and a spawn statement
/// refills the pool's one slot every tick it is free, each `W` killing
/// itself in its first tick, so the slot's generation wraps past 0 again
/// near tick 517. Without the $FF write the spent point's stale slot and
/// generation match a pending `W` there, which it despawns (camera 96
/// puts (0, 0) behind the line) before that `W` runs, so `n` falls
/// behind; and once the camera returns (tick 580) it is made again. Kills
/// the mutant spawns.rs leaves alive.
const WRAP: &str = "game Wrap { target: dmg, edition: 1 }
tiles ts (empty)
var t: u16 = 0
var n: u16 = 0
actor W 8x8 {
  n += 1
  kill
}
pool ws: W[1]
map wide cell 8 legend { '.': empty, 'w': empty spawn W in ws } \"\"\"
@ROWS@
\"\"\"
scene Level {
  map wide
  every frame {
    t += 1
    if t == 3 {
      camera.x = 96
    } else if t == 580 {
      camera.x = 0
    }
    if t >= 5 {
      spawn W in ws
    }
  }
  wait 9999
}
start Level
";

#[test]
#[ignore = "pre-release: a 600-tick ROM run past a generation wrap"]
fn prerelease_rv152_spent_point_stays_spent_past_a_generation_wrap() {
    let src = WRAP.replace("@ROWS@", &grid(&[(2, 0, 'w')], 32, 18));
    must_agree("rv152-wrap", &src, &ticks(600));
}

/// What the lowering makes of `src`: Ok, or its refusal's text.
fn lowered(src: &str) -> Result<(), String> {
    let parses = vec![ldh_syntax::check("p.ldh", src)];
    assert!(parses[0].errors().is_empty(), "{:?}", parses[0].errors());
    let checked = ldh_check::check(&parses);
    let errs: Vec<_> = checked
        .diagnostics
        .iter()
        .filter(|d| d.severity == ldh_diag::Severity::Error)
        .map(|d| format!("{:?} {}", d.code, d.message))
        .collect();
    assert!(errs.is_empty(), "checker errors {errs:?}");
    ldh_lower::lower(&checked)
        .map(|_| ())
        .map_err(|e| e.to_string())
}

/// A 128 × 18 map with `n` `w` points of a pool of `cap` (`recycle` or
/// not), in row 0 then row 1.
fn many(n: usize, cap: usize, recycle: &str) -> String {
    let mut cells = Vec::new();
    for i in 0..n {
        cells.push((i % 128, i / 128, 'w'));
    }
    format!(
        "game P {{ target: dmg, edition: 1 }}
tiles ts (empty)
actor W 8x8 {{}}
pool ws: W[{cap}]{recycle}
map wide cell 8 legend {{ '.': empty, 'w': empty spawn W in ws }} \"\"\"
{}
\"\"\"
scene Level {{
  map wide
  wait 9999
}}
start Level
",
        grid(&cells, 128, 18)
    )
}

/// 80 points fill `wPoints`' page exactly (16 + 3 × 80 = 256): built; 81
/// are refused by name.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv152_eighty_points_lower_and_eighty_one_are_refused() {
    assert_eq!(lowered(&many(80, 4, "")), Ok(()));
    let e = lowered(&many(81, 4, "")).unwrap_err();
    assert!(e.contains("more than 80 spawn points"), "{e}");
}

/// A `recycle` pool its points exactly fill is built (none is replaced);
/// one more point is refused.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv152_recycle_pool_at_its_capacity_lowers_and_past_it_is_refused() {
    assert_eq!(lowered(&many(3, 3, " recycle")), Ok(()));
    let e = lowered(&many(4, 3, " recycle")).unwrap_err();
    assert!(e.contains("recycle"), "{e}");
}

/// A stored reference to a point's actor, in a program with no `kill`,
/// so only the despawn makes references Checked: `last` holds column 2's
/// `W`, which walks left and is despawned at -40 (tick 56 or so), so
/// `last` reads `none` from then on; at tick 70 it holds column 10's.
/// The camera's trip to 96 and back makes column 2's again. Kills a
/// mutant that drops `points::any` from ends.rs's `actors_end`.
const REFS: &str = "game Refs { target: dmg, edition: 1 }
tiles ts (empty)
var t: u16 = 0
var live: u8 = 0
var gone: u8 = 0
var last: W? = none
actor W 8x8 {
  loop {
    pos.x -= 1
    yield
  }
}
pool ws: W[2]
fn first_w() -> W? {
  for w in ws { return w }
  return none
}
map wide cell 8 legend { '.': empty, 'w': empty spawn W in ws } \"\"\"
@ROWS@
\"\"\"
scene Level {
  map wide
  every frame {
    t += 1
    if t == 2 || t == 70 {
      last = first_w()
    }
    if last != none {
      live += 1
    } else {
      gone += 1
    }
    if t == 100 {
      camera.x = 96
    } else if t == 120 {
      camera.x = 0
    }
  }
  wait 9999
}
start Level
";

#[test]
fn rv152_stored_reference_to_a_despawned_point_actor_reads_none() {
    let src = REFS.replace("@ROWS@", &grid(&[(2, 0, 'w'), (10, 0, 'w')], 32, 18));
    must_agree("rv152-refs", &src, &ticks(160));
}
