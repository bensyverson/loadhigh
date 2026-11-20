//! Review rv172's probes: part shades as drawn, and sprite parts across
//! a seamless start compared tick for tick with the ROM (`ldh test --on
//! both`), without `--shot`.

use std::path::{Path, PathBuf};
use std::process::Command;

use crate::rv102_probes::gbcli;
use crate::unit_png::decode;

const HEAD: &str =
    "format gbcli-pixels 1\ncolor . clear\ncolor 1 #aaaaaa\ncolor 2 #555555\ncolor 3 #000000\n";

/// `lead`, 16x32 frames, `rest` and `sing` across and `who` a and b down;
/// `hat`, `cap` and `bare` across, the cap painting each frame's top rows.
/// Every unit of the lead is its own picture (as test_on_rom_parts.rs).
fn parts_art(dir: &Path) {
    let mut lead = String::new();
    let mut hat = String::new();
    for who in 0..2 {
        for y in 0..32 {
            for frame in 0..2 {
                let row = match (who, frame, y % 4) {
                    (0, _, 0) => "3......3333.....",
                    (0, 0, _) => "1.2.3.1.1.2.3.1.",
                    (0, _, _) => "11..22..33..11..",
                    (_, _, 0) => "2222....3333....",
                    (_, 0, _) => "12121212.3.3.3.3",
                    _ => "3.2.1.3.2.1.3.2.",
                };
                lead.push_str(row);
            }
            hat.push_str(if y < 3 {
                "2233223322332233"
            } else {
                "................"
            });
            hat.push_str("................");
            lead.push('\n');
            hat.push('\n');
        }
    }
    std::fs::write(
        dir.join("lead.pixels"),
        format!("{HEAD}size 32 64\nrows 0 0\n{lead}"),
    )
    .unwrap();
    std::fs::write(
        dir.join("hat.pixels"),
        format!("{HEAD}size 32 64\nrows 0 0\n{hat}"),
    )
    .unwrap();
}

fn dir_of(name: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join("rv172")
        .join(name);
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn ldh(bin: &Path, args: &[&str]) -> (Option<i32>, String) {
    let out = Command::new(env!("CARGO_BIN_EXE_ldh"))
        .args(args)
        .env("LDH_GBCLI", bin)
        .output()
        .unwrap();
    (
        out.status.code(),
        format!(
            "{}{}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        ),
    )
}

/// `source` with the parted art, under `ldh test --on both --json`:
/// asserts the run's exit and that nothing diverged.
fn both_agree(name: &str, source: &str) {
    let Some(bin) = gbcli() else {
        eprintln!("skipped: no gbcli (set LDH_GBCLI)");
        return;
    };
    let dir = dir_of(name);
    parts_art(&dir);
    std::fs::write(dir.join("p.ldh"), source).unwrap();
    let path = dir.join("p.ldh");
    let path = path.to_str().unwrap();
    let (code, out) = ldh(&bin, &["test", path, "--json"]);
    assert_eq!(code, Some(0), "interpreter: {out}");
    let (code, out) = ldh(&bin, &["test", path, "--on", "both", "--json"]);
    let v: serde_json::Value =
        serde_json::from_str(out.trim()).unwrap_or_else(|e| panic!("{e}: {out}"));
    let r = &v["result"];
    assert_eq!(
        (
            code,
            r["diverged"].as_u64(),
            r["error"].as_u64(),
            r["skipped"].as_u64()
        ),
        (Some(0), Some(0), Some(0), Some(0)),
        "{v}"
    );
}

/// A seamless start from S, which holds no actor of `lead`, into T,
/// which does: the newly held sprite's slots stream under the look
/// (question 853 (b)); `waited` counts the ticks `pending` is true and
/// `hist` its pattern, both compared every tick.
#[test]
fn rv172_seamless_into_a_newly_held_sprite_pending_agrees() {
    both_agree(
        "seamless-new",
        "game P { target: dmg, edition: 1 }
sprite lead 16x32 from \"lead.pixels\" (rest, sing)
  part who (a, b)
  part hat from \"hat.pixels\" (cap, bare)
actor Singer 16x32 sprite lead { }
var waited: u8 = 0
var hist: u8 = 0
scene S {
  wait 2
  lead.who = .b
  wait 2
  goto T seamless
}
scene T {
  spawn Singer(pos: (16, 24))
  loop {
    if lead.pending {
      waited += 1
      hist = hist + 1
    }
    yield
  }
}
start S
test Seam \"the newly held sprite streams on both\" {
  tick 20
  expect waited >= 1
}
",
    );
}

/// As above, with a part assigned in T's first tick, while the first
/// part's tiles wait: both parts' tiles stream.
#[test]
fn rv172_seamless_then_assignment_in_the_first_tick_agrees() {
    both_agree(
        "seamless-assign",
        "game P { target: dmg, edition: 1 }
sprite lead 16x32 from \"lead.pixels\" (rest, sing)
  part who (a, b)
  part hat from \"hat.pixels\" (cap, bare)
actor Singer 16x32 sprite lead { }
var waited: u8 = 0
scene S {
  wait 2
  goto T seamless
}
scene T {
  spawn Singer(pos: (16, 24))
  lead.hat = .bare
  loop {
    if lead.pending {
      waited += 1
    }
    yield
  }
}
start S
test Seam \"both parts stream\" {
  tick 20
  expect waited >= 1
}
",
    );
}

/// Back and forth: T holds the sprite, U does not, and a seamless change
/// each way while T's slots are still streaming; the return re-queues
/// them.
#[test]
fn rv172_seamless_back_and_forth_mid_stream_agrees() {
    both_agree(
        "seamless-back",
        "game P { target: dmg, edition: 1 }
sprite lead 16x32 from \"lead.pixels\" (rest, sing)
  part who (a, b)
  part hat from \"hat.pixels\" (cap, bare)
actor Singer 16x32 sprite lead { }
var waited: u8 = 0
var trips: u8 = 0
scene U {
  trips += 1
  if trips < 4 {
    lead.who = .b
    yield
    goto T seamless
  }
  loop { yield }
}
scene T {
  spawn Singer(pos: (16, 24))
  yield
  if lead.pending {
    waited += 1
  }
  goto U seamless
}
start U
test Seam \"back and forth\" {
  tick 40
  expect trips == 4
}
",
    );
}

/// A cut into the sprite's scene, then a seamless one away and back.
#[test]
fn rv172_cut_then_seamless_agrees() {
    both_agree(
        "cut-seamless",
        "game P { target: dmg, edition: 1 }
sprite lead 16x32 from \"lead.pixels\" (rest, sing)
  part who (a, b)
  part hat from \"hat.pixels\" (cap, bare)
actor Singer 16x32 sprite lead { }
var waited: u8 = 0
var n: u8 = 0
scene S {
  n += 1
  wait 1
  if n == 1 { goto T } else { loop { yield } }
}
scene T {
  spawn Singer(pos: (16, 24))
  lead.who = .b
  wait 1
  goto V seamless
}
scene V {
  lead.hat = .bare
  wait 1
  goto W seamless
}
scene W {
  spawn Singer(pos: (40, 24))
  loop {
    if lead.pending { waited += 1 }
    yield
  }
}
start S
test Seam \"cut then seamless\" {
  tick 30
  expect waited >= 1
}
",
    );
}

/// A sprite whose sheet uses dark gray and black only, with no parts
/// beside a parted one of the same shades: the shot should show each in
/// the shade its art paints. Returns the set of shades in the shot.
fn shades_shown(name: &str, lead_row: &str, cap_row: Option<&str>) -> Option<Vec<u8>> {
    let bin = gbcli()?;
    let dir = dir_of(name);
    let rows = |r: &str, n: usize| -> String { (0..n).map(|_| format!("{r}\n")).collect() };
    std::fs::write(
        dir.join("lead.pixels"),
        format!("{HEAD}size 8 16\nrows 0 0\n{}", rows(lead_row, 16)),
    )
    .unwrap();
    let src = match cap_row {
        Some(cap) => {
            std::fs::write(
                dir.join("hat.pixels"),
                format!(
                    "{HEAD}size 16 16\nrows 0 0\n{}",
                    rows(&format!("{cap}........"), 16)
                ),
            )
            .unwrap();
            "game P { target: dmg, edition: 1 }
sprite lead 8x16 from \"lead.pixels\" (rest)
  part who (a)
  part hat from \"hat.pixels\" (cap, bare)
actor Singer 8x16 sprite lead { }
scene S {
  spawn Singer(pos: (16, 24))
  loop { yield }
}
start S
"
        }
        None => {
            "game P { target: dmg, edition: 1 }
sprite lead 8x16 from \"lead.pixels\" (rest)
actor Singer 8x16 sprite lead { }
scene S {
  spawn Singer(pos: (16, 24))
  loop { yield }
}
start S
"
        }
    };
    std::fs::write(dir.join("p.ldh"), src).unwrap();
    let path = dir.join("p.ldh");
    let shot = dir.join("out.png");
    let (code, out) = ldh(
        &bin,
        &[
            "run",
            path.to_str().unwrap(),
            "--logic-ticks",
            "4",
            "--shot",
            shot.to_str().unwrap(),
        ],
    );
    assert_eq!(code, Some(0), "{out}");
    let (_, _, s) = decode(&std::fs::read(&shot).unwrap());
    let mut seen: Vec<u8> = s.into_iter().filter(|&x| x != 0).collect();
    seen.sort_unstable();
    seen.dedup();
    Some(seen)
}

/// A creature of dark gray and black wearing a black cap: drawn, its
/// pixels should be dark gray (2) and black (3), as its art paints them.
#[test]
#[ignore = "rv172 red probe"]
fn rv172_a_parted_sprite_of_dark_shades_draws_in_its_arts_shades() {
    let Some(seen) = shades_shown("shade-parted", "22223333", Some("333.....")) else {
        eprintln!("skipped: no gbcli");
        return;
    };
    assert_eq!(seen, [2, 3], "the shades drawn");
}

/// The same creature without parts (question 540's case).
#[test]
#[ignore = "rv172 red probe"]
fn rv172_a_plain_sprite_of_dark_shades_draws_in_its_arts_shades() {
    let Some(seen) = shades_shown("shade-plain", "22223333", None) else {
        eprintln!("skipped: no gbcli");
        return;
    };
    assert_eq!(seen, [2, 3], "the shades drawn");
}

/// A tileset beside the parted art, and a screen-sized map whose draw
/// drains over three ticks; with `full_ring`, two 128-glyph texts a tick
/// under `allow tear`, so appends block.
fn mapped(full_ring: bool) -> String {
    let row = |i: usize| -> String {
        (0..20)
            .map(|j| if (i + j).is_multiple_of(3) { '#' } else { '.' })
            .collect()
    };
    let big: Vec<String> = (0..18).map(row).collect();
    let line: String = (0..128).map(|i| (b'A' + (i % 26) as u8) as char).collect();
    let texts = if full_ring {
        format!("    text \"{line}\" at (0, 0)\n    text \"{line}\" at (0, 4)\n")
    } else {
        String::new()
    };
    let tear = if full_ring { " allow tear" } else { "" };
    format!(
        "game P {{ target: dmg, edition: 1 }}
sprite lead 16x32 from \"lead.pixels\" (rest, sing)
  part who (a, b)
  part hat from \"hat.pixels\" (cap, bare)
tiles tt from \"tt.pixels\" (empty, wall)
map big cell 8 legend {{ '.': empty, '#': wall }} \"\"\"
{}
\"\"\"
actor Singer 16x32 sprite lead {{ }}
var waited: u8 = 0
var loads: u8 = 0
scene S {{
  wait 2
  lead.who = .b
  wait 1
  goto T seamless
}}
scene T{tear} {{
  map big
  spawn Singer(pos: (16, 24))
  every frame {{
    if lead.pending {{ waited += 1 }}
    if loading {{ loads += 1 }}
  }}
  loop {{
{texts}    lead.hat = .bare
    yield
    lead.hat = .cap
    yield
  }}
}}
start S
test Seam \"mapped\" {{
  tick 24
  expect waited >= 1
}}
",
        big.join("\n")
    )
}

fn mapped_agree(name: &str, full_ring: bool) {
    let Some(bin) = gbcli() else {
        eprintln!("skipped: no gbcli (set LDH_GBCLI)");
        return;
    };
    let dir = dir_of(name);
    parts_art(&dir);
    let tt: String = (0..8).map(|_| "1111333303030303\n").collect();
    std::fs::write(
        dir.join("tt.pixels"),
        format!("format gbcli-pixels 1\ncolor 0 #ffffff\ncolor 1 #aaaaaa\ncolor 2 #555555\ncolor 3 #000000\nsize 16 8\nrows 0 0\n{tt}"),
    )
    .unwrap();
    std::fs::write(dir.join("p.ldh"), mapped(full_ring)).unwrap();
    let path = dir.join("p.ldh");
    let path = path.to_str().unwrap();
    let (code, out) = ldh(&bin, &["test", path, "--json"]);
    assert_eq!(code, Some(0), "interpreter: {out}");
    let (code, out) = ldh(&bin, &["test", path, "--on", "both", "--json"]);
    let v: serde_json::Value =
        serde_json::from_str(out.trim()).unwrap_or_else(|e| panic!("{e}: {out}"));
    let r = &v["result"];
    assert_eq!(
        (
            code,
            r["diverged"].as_u64(),
            r["error"].as_u64(),
            r["skipped"].as_u64()
        ),
        (Some(0), Some(0), Some(0), Some(0)),
        "{v}"
    );
}

/// A seamless start into a mapped scene newly holding the sprite, with
/// part changes every other tick behind the map's draw.
#[test]
fn rv172_seamless_into_a_mapped_scene_with_part_changes_agrees() {
    mapped_agree("mapped", false);
}

/// As above with the ring full.
#[test]
fn rv172_seamless_with_a_full_ring_agrees() {
    mapped_agree("full-ring", true);
}
