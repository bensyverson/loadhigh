//! Review probes for 9638e2c1 (tile blocks) and d51f66f3 (scene-scoped
//! background tiles), reviewer-tiles. Each runs `ldh test --on both` on a
//! game folder with real tile art, so the ROM's tile data is held to the
//! interpreter's art at every tick that is not `loading`.

use std::path::{Path, PathBuf};
use std::process::Command;

use crate::rv102_probes::gbcli;

fn strip(kinds: usize, seed: u32) -> Vec<u8> {
    let mut shades = Vec::new();
    for y in 0..8u32 {
        for k in 0..kinds as u32 {
            for x in 0..8u32 {
                let h = (k + 1)
                    .wrapping_mul(2_654_435_761)
                    .wrapping_add(seed.wrapping_mul(40_503))
                    .wrapping_add((y * 8 + x).wrapping_mul(97_531));
                shades.push(((h >> 13) & 3) as u8);
            }
        }
    }
    ldh_assets::png::encode((8 * kinds) as u16, 8, &shades)
}

/// A tileset and a map of it whose every row starts with `first` and
/// ends with `last` kind, `a` kinds in between at column 1.
fn tileset(name: &str, kinds: usize, show: &[usize]) -> String {
    let names: Vec<String> = (0..kinds).map(|k| format!("{name}_{k}")).collect();
    let mut legend = Vec::new();
    for (i, k) in show.iter().enumerate() {
        legend.push(format!("'{}': {name}_{k}", (b'a' + i as u8) as char));
    }
    let rows: Vec<String> = (0..18)
        .map(|r| {
            let mut row = String::new();
            for c in 0..20 {
                let i = (r + c) % show.len();
                row.push((b'a' + i as u8) as char);
            }
            row
        })
        .collect();
    format!(
        "tiles {name} ({})\nmap m_{name} cell 8 legend {{ {} }} \"\"\"\n{}\n\"\"\"\n",
        names.join(", "),
        legend.join(", "),
        rows.join("\n")
    )
}

fn game(
    name: &str,
    source: &str,
    files: &[(&str, Vec<u8>)],
    ticks: &[u32],
    check: &str,
) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join("rv-tiles-probes")
        .join(name);
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("assets/tiles")).unwrap();
    std::fs::create_dir_all(dir.join(".gbcli")).unwrap();
    for (file, bytes) in files {
        std::fs::write(dir.join(file), bytes).unwrap();
    }
    let mut text = format!("game G {{ target: dmg, edition: 1 }}\n{source}");
    for n in ticks {
        text.push_str(&format!(
            "test T{n} \"after {n} ticks\" {{\n  tick {n}\n{check}}}\n"
        ));
    }
    std::fs::write(dir.join("g.ldh"), text).unwrap();
    dir
}

fn on_both(
    name: &str,
    source: &str,
    files: &[(&str, Vec<u8>)],
    ticks: &[u32],
    check: &str,
) -> String {
    let Some(bin) = gbcli() else {
        return "skipped".into();
    };
    let dir = game(name, source, files, ticks, check);
    let o = Command::new(env!("CARGO_BIN_EXE_ldh"))
        // Host time, not the game: a busy machine passes gbcli's 60 s guard.
        .args(["test", "g.ldh", "--on", "both", "--wall-guard", "3600"])
        .current_dir(&dir)
        .env("LDH_GBCLI", bin)
        .output()
        .unwrap();
    format!(
        "{}{}",
        String::from_utf8_lossy(&o.stdout),
        String::from_utf8_lossy(&o.stderr)
    )
}

#[track_caller]
fn agree(name: &str, source: &str, files: &[(&str, Vec<u8>)], ticks: &[u32]) {
    let out = on_both(name, source, files, ticks, "");
    if out == "skipped" {
        return;
    }
    assert!(
        out.contains(&format!(
            "{n} test{s} on both: {n} pass, 0 fail, 0 diverged, 0 skipped, 0 rom-only, 0 error",
            n = ticks.len(),
            s = if ticks.len() == 1 { "" } else { "s" }
        )),
        "{name}:\n{out}"
    );
}

/// An animated base on a streamed tileset: the stream wrote the base's
/// art (frame 0) after the animation's step wrote frame 1, so the ROM
/// showed a stale frame until the next step where the interpreter shows
/// the scheduled one (leaf kpsrRq). The stream now writes the frame the
/// base shows (tile_scopes.asm ▸ TileShown).
///
/// The ROM is only held to the art once `loading` ends, so a period
/// catches this only if the base shows another frame than 0 when the
/// stream writes it (about tick 33 of scene B, for tile 126 of 200) and
/// does not step again before `loading` ends (53 ticks): 27 to 34 did,
/// every 17 no longer does (leaf 0n5YB6). `expect n == 53` fails if the
/// stream's rate moves, in which case the periods and ticks of this
/// file's animated-base probes need choosing again, each seen to diverge
/// with `call TileShown` removed.
#[test]
fn an_animated_base_on_a_streamed_tileset_shows_the_scheduled_frame_once_landed() {
    one_base(&[31], 59..65, "  expect n == 53\n");
}

#[test]
#[ignore = "pre-release: builds ROMs"]
fn prerelease_an_animated_base_on_a_streamed_tileset_at_every_period() {
    one_base(&[2, 5, 9, 13, 17, 23, 27, 29, 31, 33], 20..90, "");
}

fn one_base(everys: &[u32], ticks: std::ops::Range<u32>, check: &str) {
    sweep(
        "anim-stream",
        everys,
        |every| {
            format!(
                "var n: u8 = 0\n{}{}animtiles flick (tb_126, tb_127) every {every}\n\
                 scene A {{\n  map m_ta\n  wait 3\n  goto B seamless fade 2\n}}\n\
                 scene B {{\n  map m_tb\n  loop {{\n    if loading {{ n += 1 }}\n    yield\n  }}\n}}\nstart A\n",
                tileset("ta", 200, &[0, 199]),
                tileset("tb", 200, &[126, 127, 0]),
            )
        },
        &[
            ("assets/tiles/ta.png", strip(200, 1)),
            ("assets/tiles/tb.png", strip(200, 2)),
        ],
        ticks,
        check,
    );
}

/// `strip` with kinds of `side` pixels.
fn strip_of(side: u32, kinds: usize, seed: u32) -> Vec<u8> {
    let mut shades = Vec::new();
    for y in 0..side {
        for k in 0..kinds as u32 {
            for x in 0..side {
                let h = (k + 1)
                    .wrapping_mul(2_654_435_761)
                    .wrapping_add(seed.wrapping_mul(40_503))
                    .wrapping_add((y * side + x).wrapping_mul(97_531));
                shades.push(((h >> 13) & 3) as u8);
            }
        }
    }
    ldh_assets::png::encode((side * kinds as u32) as u16, side as u16, &shades)
}

/// `tileset` on a `cell 16` map, 9 rows of 10.
fn tileset16(name: &str, kinds: usize, show: &[usize]) -> String {
    tileset(name, kinds, show)
        .replace("cell 8", "cell 16")
        .lines()
        .map(|l| if l.len() == 20 { &l[..10] } else { l })
        .take(4 + 9)
        .chain(["\"\"\""])
        .collect::<Vec<_>>()
        .join("\n")
        + "\n"
}

/// Runs `src(every)` on both machines for each period and asserts every
/// one agrees at each tick in `ticks`, naming every period that did not.
fn sweep(
    name: &str,
    everys: &[u32],
    src: impl Fn(u32) -> String,
    files: &[(&str, Vec<u8>)],
    ticks: std::ops::Range<u32>,
    check: &str,
) {
    let n = ticks.len();
    let ticks: Vec<u32> = ticks.collect();
    let mut bad = Vec::new();
    for &every in everys {
        let out = on_both(
            &format!("{name}-{every}"),
            &src(every),
            files,
            &ticks,
            check,
        );
        if out == "skipped" {
            return;
        }
        if !out.contains(&format!("{n} pass, 0 fail, 0 diverged")) {
            bad.push(format!("every {every}:\n{out}"));
        }
    }
    assert!(bad.is_empty(), "{name}:\n{}", bad.join("\n"));
}

/// Two declarations on the streamed tileset, one of two bases in
/// lockstep, and a frame (`tb_127`, `tb_151`) also drawn as its own kind:
/// once landed, each base shows its scheduled frame and each frame kind
/// its own art.
#[test]
#[ignore = "pre-release: builds ROMs"]
fn prerelease_several_animated_bases_on_a_streamed_tileset_show_their_frames() {
    let files = [
        ("assets/tiles/ta.png", strip(200, 1)),
        ("assets/tiles/tb.png", strip(200, 2)),
    ];
    sweep(
        "anim-several",
        &[29, 31, 33],
        |every| {
            format!(
                "{}{}animtiles flick (tb_126, tb_127) every {every}\n\
                 animtiles glow (tb_150, tb_151, tb_152) (tb_160, tb_161, tb_162) every 37\n\
                 scene A {{\n  map m_ta\n  wait 3\n  goto B seamless fade 2\n}}\n\
                 scene B {{\n  map m_tb\n  loop {{ yield }}\n}}\nstart A\n",
                tileset("ta", 200, &[0, 199]),
                tileset("tb", 200, &[126, 127, 150, 160, 151, 0]),
            )
        },
        &files,
        20..90,
        "",
    );
}

/// A `cell 16` base streams as four tiles, each the matching quarter of
/// the frame it shows.
#[test]
#[ignore = "pre-release: builds ROMs"]
fn prerelease_a_cell_16_animated_base_on_a_streamed_tileset_shows_its_frame() {
    let files = [
        ("assets/tiles/ta.png", strip(200, 1)),
        ("assets/tiles/tq.png", strip_of(16, 50, 3)),
    ];
    sweep(
        "anim-cell16",
        &[27, 29, 31],
        |every| {
            format!(
                "{}{}animtiles flick (tq_30, tq_31, tq_32) every {every}\n\
                 scene A {{\n  map m_ta\n  wait 3\n  goto B seamless fade 2\n}}\n\
                 scene B {{\n  map m_tq\n  loop {{ yield }}\n}}\nstart A\n",
                tileset("ta", 200, &[0, 199]),
                tileset16("tq", 50, &[30, 31, 0]),
            )
        },
        &files,
        20..90,
        "",
    );
}

/// Through two seamless changes, each into a scene animating its own
/// streamed tileset: once after the first has landed, once while it is
/// still loading (which discards what is left of its stream).
#[test]
#[ignore = "pre-release: builds ROMs"]
fn prerelease_animated_bases_through_two_seamless_changes_show_their_frames() {
    let files = [
        ("assets/tiles/ta.png", strip(200, 1)),
        ("assets/tiles/tb.png", strip(200, 2)),
        ("assets/tiles/tc.png", strip(200, 3)),
    ];
    for (how, wait) in [
        ("landed", "wait until !loading\n  wait 9"),
        ("loading", "wait 12"),
    ] {
        sweep(
            &format!("anim-two-{how}"),
            &[29, 31],
            |every| {
                format!(
                    "{}{}{}animtiles flick (tb_126, tb_127) every {every}\n\
                     animtiles spark (tc_126, tc_127, tc_128) every 31\n\
                     scene A {{\n  map m_ta\n  wait 3\n  goto B seamless fade 2\n}}\n\
                     scene B {{\n  map m_tb\n  {wait}\n  goto C seamless fade 2\n}}\n\
                     scene C {{\n  map m_tc\n  loop {{ yield }}\n}}\nstart A\n",
                    tileset("ta", 200, &[0, 199]),
                    tileset("tb", 200, &[126, 127, 0]),
                    tileset("tc", 200, &[126, 127, 0]),
                )
            },
            &files,
            20..140,
            "",
        );
    }
}

/// A banked game (long scripts it never reaches the end of): a streamed
/// base's frame is read from the animation's bank.
#[test]
#[ignore = "pre-release: builds ROMs"]
fn prerelease_a_banked_animated_base_on_a_streamed_tileset_shows_its_frame() {
    let steps: String = (0..300)
        .map(|i| format!("    x += {}\n    wait 1\n", i % 7 + 1))
        .collect();
    let files = [
        ("assets/tiles/ta.png", strip(200, 1)),
        ("assets/tiles/tb.png", strip(200, 2)),
    ];
    sweep(
        "anim-banked",
        &[31],
        |every| {
            format!(
                "var x: u8 = 0\n{}{}animtiles flick (tb_126, tb_127) every {every}\n\
                 scene A {{\n  map m_ta\n  wait 3\n  if x == 99 {{\n{steps}  }}\n  goto B seamless fade 2\n}}\n\
                 scene B {{\n  map m_tb\n  if x == 99 {{\n{steps}  }}\n  loop {{ yield }}\n}}\nstart A\n",
                tileset("ta", 200, &[0, 199]),
                tileset("tb", 200, &[126, 127, 0]),
            )
        },
        &files,
        20..90,
        "",
    );
}

/// Four tilesets, three scenes each holding two (by a map array), one
/// tileset shared between each pair of neighbors: after every change has
/// landed, every tileset the scene holds is in its slots.
#[test]
#[ignore = "pre-release: builds ROMs"]
fn prerelease_scenes_holding_two_tilesets_each_show_both_after_every_change() {
    let src = format!(
        "{}{}{}{}let M12: map[2] = [m_t1, m_t2]\nlet M23: map[2] = [m_t2, m_t3]\nlet M34: map[2] = [m_t3, m_t4]\n\
         var pick: u8 = 0\n\
         scene S1 {{\n  map M12[pick]\n  wait 3\n  goto S2 seamless fade 2\n}}\n\
         scene S2 {{\n  map M23[pick]\n  wait until !loading\n  wait 4\n  goto S3 seamless fade 2\n}}\n\
         scene S3 {{\n  map M34[pick]\n  wait until !loading\n  wait 4\n  pick = 1\n  goto S1 seamless\n}}\nstart S1\n",
        tileset("t1", 100, &[0, 99]),
        tileset("t2", 60, &[0, 59]),
        tileset("t3", 60, &[0, 59]),
        tileset("t4", 100, &[0, 99]),
    );
    let files = [
        ("assets/tiles/t1.png", strip(100, 1)),
        ("assets/tiles/t2.png", strip(60, 2)),
        ("assets/tiles/t3.png", strip(60, 3)),
        ("assets/tiles/t4.png", strip(100, 4)),
    ];
    agree("two-sets", &src, &files, &(1..160).collect::<Vec<u32>>());
}

/// A seamless goto in the start scene's first tick (power-on).
#[test]
#[ignore = "pre-release: builds ROMs"]
fn prerelease_a_seamless_goto_at_power_on_streams_and_lands() {
    let src = format!(
        "{}{}scene A {{\n  map m_ta\n  goto B seamless fade 2\n}}\n\
         scene B {{\n  map m_tb\n  loop {{ yield }}\n}}\nstart A\n",
        tileset("ta", 200, &[0, 199]),
        tileset("tb", 200, &[0, 199]),
    );
    agree(
        "power-on-seamless",
        &src,
        &[
            ("assets/tiles/ta.png", strip(200, 1)),
            ("assets/tiles/tb.png", strip(200, 2)),
        ],
        &(1..90).collect::<Vec<u32>>(),
    );
}

/// An unfaded seamless change into a scene that draws every frame while
/// its tiles stream.
#[test]
#[ignore = "pre-release: builds ROMs"]
fn prerelease_an_unfaded_stream_beside_a_scenes_own_writes_agrees() {
    let src = format!(
        "{}{}scene A {{\n  map m_ta\n  wait 3\n  goto B seamless\n}}\n\
         scene B {{\n  map m_tb\n  every frame {{\n    settile(m_tb, 3, 3, tb.tb_1)\n  }}\n}}\nstart A\n",
        tileset("ta", 200, &[0, 199]),
        tileset("tb", 200, &[0, 199, 1]).replace("cell 8 legend", "cell 8 ram legend"),
    );
    agree(
        "unfaded-own-writes",
        &src,
        &[
            ("assets/tiles/ta.png", strip(200, 1)),
            ("assets/tiles/tb.png", strip(200, 2)),
        ],
        &(1..110).collect::<Vec<u32>>(),
    );
}

/// Controls for the animated-base probe: the same schedule with a plain
/// goto into the scoped scene (a cut start loads the art with the display
/// off, then frame 0), and with tilesets that stay resident.
#[test]
#[ignore = "pre-release: builds ROMs"]
fn prerelease_control_animated_base_resident_and_cut_start_agree() {
    let files = [
        ("assets/tiles/ta.png", strip(200, 1)),
        ("assets/tiles/tb.png", strip(200, 2)),
    ];
    let ticks: Vec<u32> = (20..80).collect();
    let cut = format!(
        "{}{}animtiles flick (tb_126, tb_127) every 17\n\
         scene A {{\n  map m_ta\n  wait 3\n  goto B\n}}\n\
         scene B {{\n  map m_tb\n  loop {{ yield }}\n}}\nstart A\n",
        tileset("ta", 200, &[0, 199]),
        tileset("tb", 200, &[126, 127, 0]),
    );
    agree("anim-cut", &cut, &files, &ticks);
    let resident = format!(
        "{}{}animtiles flick (tb_126, tb_127) every 17\n\
         scene A {{\n  map m_ta\n  wait 3\n  goto B seamless fade 2\n}}\n\
         scene B {{\n  map m_tb\n  loop {{ yield }}\n}}\nstart A\n",
        tileset("ta", 100, &[0, 99]),
        tileset("tb", 128, &[126, 127, 0]),
    );
    agree(
        "anim-resident",
        &resident,
        &[
            ("assets/tiles/ta.png", strip(100, 1)),
            ("assets/tiles/tb.png", strip(128, 2)),
        ],
        &ticks,
    );
}
