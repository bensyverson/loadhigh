//! Review rv196's probes of ade8f6b8 (a band scene's head staged at
//! Publish, the take settled in main code) and 928e4749 (a walk's snapshot
//! buffer kept off $D000, placements saturating to PAST_END, twin
//! nested-union tags).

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

/// A walk over a 384-byte record array `big` (wider than a page, so its
/// snapshot buffer is placed by snapshots.rs's $D000 rule), written by its
/// body, after `bulk` (P[`bulk`]) and `pad` (u8[`pad`]) of state.
fn snap_source(bulk: u16, pad: u16) -> String {
    format!(
        r"game Rv196Snap {{ target: dmg, edition: 1 }}
record P {{ a: u16, b: u16, c: u16, d: u16 }}
var bulk: P[{bulk}]
var big: P[48]
var pad: u8[{pad}]
var s: u16 = 0
scene S {{
  every frame {{
    for (i, p) in big {{
      if i == 0 {{ big[47].a +%= 1 }}
      s +%= p.a
    }}
    s +%= pad[0] as u16
    s +%= bulk[0].a
  }}
  loop {{ yield }}
}}
start S
"
    )
}

/// F1 (928e4749): snapshots.rs ▸ place tests the page a buffer would
/// start at as `ceil(at / page) * page`, but statics.rs ▸ place, which
/// places it, moves a buffer wider than a page to the page AFTER `at`'s
/// even when `at` is already page-aligned (`at / page != (at + bytes - 1)
/// / page` holds for every such buffer). So with `at` aligned two pages
/// below $D000 and a buffer of 257 to 512 bytes, the test sees it end at
/// or before $D000, and the placement puts it across: the emitter stops
/// with "malformed LIR: wSnap0 crosses $D000", a compiler defect, on a
/// program that fits WRAM. The sweep finds such an `at` by padding: red
/// at bulk 304 and 312 pad 250 and bulk 320 pad 122 (wSnap0 at $CF00+384).
/// The same off-by-a-page wastes a page above it: bulk 320 pad 129 puts
/// the buffer at $D100 where $D000 was free.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv196_a_snapshot_buffer_at_an_aligned_at_never_crosses_d000() {
    let mut bad = Vec::new();
    for bulk in [304u16, 312, 320] {
        for pad in 1..=256u16 {
            let name = format!("rv196-snap-{bulk}-{pad}");
            let lir = match lowered(&name, &snap_source(bulk, pad)) {
                Ok(lir) => lir,
                Err(e) => {
                    bad.push(format!("bulk {bulk} pad {pad}: refused {e}"));
                    continue;
                }
            };
            let snap = lir.memory.symbol("wSnap0").expect("a snapshot buffer");
            let (a, b) = (u32::from(snap.address), u32::from(snap.bytes));
            if a < 0xD000 && a + b > 0xD000 {
                let emitted = ldh_gb::emit(&lir).map(|_| ()).map_err(|e| e.to_string());
                bad.push(format!(
                    "bulk {bulk} pad {pad}: wSnap0 at ${a:04X}+{b}, emit {emitted:?}"
                ));
            }
        }
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// The same class outside snapshots (not 928e4749's change, the rule it
/// applied to one placer): two `var`s wider than a page, the second placed
/// across $D000 by statics.rs ▸ place, which keeps a placement off a page
/// boundary but not off WRAM's halves. The program fits WRAM (about 4.5
/// KiB of state); the emitter stops as "malformed LIR: wVar_b crosses
/// $D000" rather than building or refusing by name.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv196_a_wide_var_across_d000_builds_or_is_refused_by_name() {
    let src = r"game Rv196Vars { target: dmg, edition: 1 }
record P { a: u16, b: u16, c: u16, d: u16 }
var a: P[256]
var b: P[256]
var s: u16 = 0
scene S {
  every frame {
    a[1].a +%= 1
    b[255].a +%= 1
    s = a[1].a + b[255].a
  }
  loop { yield }
}
start S
";
    match lowered("rv196-vars", src) {
        Err(e) => assert!(e.contains("WRAM"), "refused, not by name: {e}"),
        Ok(lir) => {
            let r = ldh_gb::emit(&lir).map(|_| ()).map_err(|e| e.to_string());
            assert!(r.is_ok(), "emit: {r:?}");
        }
    }
}

/// A `pad` of u8[`j`], then `m` walks over `big` (P[255], 2,040 bytes)
/// and one over `small` (T[`k`], 3 bytes each), each written by its body,
/// so each needs a snapshot buffer, `small`'s placed last.
fn walks_source(j: u16, k: u16, m: usize) -> String {
    let small = "    for (i, p) in small {\n      if i == 0 { small[0].a +%= 1 }\n      s +%= p.a as u16\n    }\n";
    let big =
        "    for (i, p) in big {\n      if i == 0 { big[254].a +%= 1 }\n      s +%= p.a\n    }\n";
    format!(
        r"game Rv196Walks {{ target: dmg, edition: 1 }}
record P {{ a: u16, b: u16, c: u16, d: u16 }}
record T {{ a: u8, b: u8, c: u8 }}
var pad: u8[{j}]
var big: P[255]
var small: T[{k}]
var s: u16 = 0
scene S {{
  every frame {{
    s +%= pad[0] as u16
{}{small}  }}
  loop {{ yield }}
}}
start S
",
        big.repeat(m)
    )
}

/// F3 (928e4749): statics.rs saturates `at` to PAST_END only when a
/// placement passes $FFFF; one that ends in $FFF1 to $FFFE is not
/// PAST_END, and the next line, `at.div_ceil(16) * 16` (statics.rs:388),
/// overflows a u16 (a panic in a debug build, union_start 0 in a release
/// one). The sweep varies the buffers' phase (`pad`), count (`m`) and the
/// last buffer's size (`small`, 3 bytes an item) so that some last buffer
/// ends there. Every case must be refused by name.
/// Green on its first run (3,400 programs, 14 s, all refused by name): no
/// case of this family reached the window, so F3 stays SUSPECTED.
#[test]
#[ignore = "pre-release: rv196 F3's sweep takes 14 s"]
fn prerelease_rv196_state_ending_just_below_ffff_is_refused_by_name() {
    let mut bad = Vec::new();
    let mut refused = 0;
    for j in [1u16, 64, 128, 192, 256] {
        for m in 4..=7 {
            for k in 86..=255u16 {
                let src = walks_source(j, k, m);
                let r = std::panic::catch_unwind(|| lowered("rv196-walks", &src));
                match r {
                    Ok(Err(e)) if e.contains("WRAM") => refused += 1,
                    Ok(Err(e)) => bad.push(format!("j {j} k {k} m {m}: refused {e}")),
                    Ok(Ok(_)) => bad.push(format!("j {j} k {k} m {m}: lowered past WRAM")),
                    Err(_) => bad.push(format!("j {j} k {k} m {m}: the lowering panicked")),
                }
            }
        }
    }
    assert!(
        bad.is_empty(),
        "{refused} refused by name; {}",
        bad.join("\n")
    );
}

const WAVE: &str = "let WAVE: u8[32] = [0, 1, 2, 3, 4, 5, 6, 7, 8, 7, 6, 5, 4, 3, 2, 1, 0, 255, 254, 253, 252, 251, 250, 249, 248, 249, 250, 251, 252, 253, 254, 255]";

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

/// full_drain.rs's program (bands by line from line 0 on both axes, ten
/// objects), with `head` before the scenes, the scene's `settings`, its
/// loop's `body` after `t +%= 1`, and `rest` after it.
fn drain_source(head: &str, settings: &str, body: &str, rest: &str) -> String {
    format!(
        r#"game D {{ target: dmg, edition: 1 }}
sprite ball 8x8 (dot)
{head}{WAVE}
var t: u8 = 0
raster a scroll.x {{
  lines 0..144: WAVE[(line +% t) & 31]
}}
raster b scroll.y {{
  lines 0..144: WAVE[line & 31]
}}
actor Ball 8x8 sprite ball {{}}
pool balls: Ball[10]
scene Main {{
{settings}  raster a
  raster b
  for k in 0..10 {{ spawn Ball(pos: ((k as px) * 12 + 8, 48)) in balls }}
  loop {{
    t +%= 1
{body}    yield
  }}
}}
{rest}start Main
"#
    )
}

/// Six rows of 20 and a text of 7: with the group's header, 170 units.
const WHOLE_BUDGET: &str = r#"      text "ABCDEFGHIJKLMNOPQRST" at (0, 2) on bg
      text "ABCDEFGHIJKLMNOPQRST" at (0, 3) on bg
      text "ABCDEFGHIJKLMNOPQRST" at (0, 4) on bg
      text "ABCDEFGHIJKLMNOPQRST" at (0, 5) on bg
      text "ABCDEFGHIJKLMNOPQRST" at (0, 6) on bg
      text "ABCDEFGHIJKLMNOPQRST" at (0, 7) on bg
      text "ABCDEFG" at (0, 8) on bg
"#;

const HUD: &str = "  hud top 1\n  text \"HUD\" at (0, 0) on fixed\n";
const FADE: &str = "scene Other {\n  cut fade 3 { goto Main }\n}\n";
const SFX: &str = "sfx beep: tone E6 to A6 for 12\n";

/// 176 units a tick in an `allow tear` block: the whole budget and a
/// one-glyph text past it.
fn past_budget() -> String {
    format!("    allow tear {{\n{WHOLE_BUDGET}      text \"Z\" at (0, 9) on bg\n    }}\n")
}

fn frames_agree(name: &str, source: &str, frames: u32) {
    if let Some(bad) = crate::drawn_frames::every_frame_with(name, source, frames, &ball_art()) {
        assert!(bad.is_empty(), "{name}:\n{}", bad.join("\n"));
    }
}

/// Errata 328's 63 M worst case (bands, `hud top 1`, a fade, 170-unit
/// drains that each land a whole group) leaves out a drain that stops at
/// an entry it cannot afford (StopEntry's un-pop and two SP stores, about
/// 25 M no unit pays for) or passes a wrap record (about 10 M, uncharged).
/// Each tick queues 176 units, so the drains run past a group's end and
/// stop at an entry. Green on its first run; whether every drain stopped,
/// and whether the ring wrapped within 100 frames, was not read.
#[test]
fn rv196_a_drain_past_the_budget_beside_bands_a_hud_and_a_fade_agrees() {
    frames_agree(
        "rv196-stop",
        &drain_source("", HUD, &past_budget(), FADE),
        100,
    );
}

/// F4 (not from these commits; the brief's "SoundPublish's di window"):
/// a program with bands by line and any `sfx` diverges on about half its
/// frames: a band's line handler writes SCX (the STAT vector, $004B) or
/// SCY (RasterLineY) while the next line is drawn, at lines 7 to 112, so
/// that line shows the line before's scroll. The only main-code window
/// with interrupts off that SOUND adds is SoundPublish's latch copy (ldh-gb
/// sound.rs ▸ publish, `di` to `ei`, about 55 M with nothing pending, 85
/// with four voices marked), which runs at each tick's end, mid-frame, and
/// holds a line's HBlank request past the HBlank (22 to 51 M). The same
/// program with the sfx never played fails as often (42 of 91 frames);
/// without the sfx, or with a HUD and no bands, it agrees. Not a full
/// drain's case: one short text a tick. Confirmed and fixed by leaf
/// EtzuIG: with SoundPublish's `di` removed in a scratch build both F4
/// probes agree; the copy now runs with interrupts on (ldh-gb sound.rs).
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv196_bands_by_line_beside_a_sound_agree() {
    let body = "    if t & 15 == 0 { play beep }\n";
    frames_agree("rv196-snd", &drain_source(SFX, "", body, ""), 100);
}

/// F4 beside Errata 328's worst case and a drain past the budget: the
/// same divergence (34 to 37 of 91 frames), mid-screen, not at line 1.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv196_a_drain_past_the_budget_beside_bands_a_hud_a_fade_and_sound_agrees() {
    let body = format!("    if t & 15 == 0 {{ play beep }}\n{}", past_budget());
    frames_agree("rv196-stop-snd", &drain_source(SFX, HUD, &body, FADE), 100);
}

/// F4 with every voice marked each tick (leaf EtzuIG): strikes on all
/// four, then tunes on the three pitched ones and a stop on the noise, so
/// SoundPublish moves four marks every tick, its longest copy (about 85 M
/// with interrupts off before the fix).
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv196_bands_by_line_beside_four_voices_sounding_agree() {
    let body = r"    if t & 1 == 0 {
      sound.pulse(.one, sound.Tone(), sound.pitch(36 + (t & 7)))
      sound.pulse(.two, sound.Tone(), sound.pitch(40))
      sound.wave(.full, sound.pitch(36))
      sound.noise(.short, sound.Env(), 40)
    } else {
      sound.tune(.pulse1, sound.pitch(38))
      sound.tune(.pulse2, sound.pitch(42))
      sound.tune(.wave, sound.pitch(31))
      sound.stop(.noise)
    }
";
    let src = drain_source("use std.sound\n", "  voices all\n", body, "");
    frames_agree("rv196-snd4", &src, 100);
}

/// The four voices beside bands by line, with the ten objects on one line
/// that moves down a pixel a tick from line 96 (leaf EtzuIG), so the
/// tick's end, where main code's remaining interrupts-off windows run
/// (Publish's two stores, MainLoop's test before its `halt`), lands on
/// lines whose HBlank ten objects shorten to about 22 to 30 M. Green on
/// its first run and red on the old SoundPublish. A tick ends at nearly
/// the same phase of its line every time, so this catches a long window
/// (Publish padded to 56 M fails, to 28 M passes), not one a few M past
/// the shortest HBlank's slack: those are bounded by count in 06 ▸ VBlank
/// handler (Revision 1026).
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv196_bands_by_line_beside_four_voices_and_ten_objects_on_a_moving_line_agree() {
    let body = r"    sound.pulse(.one, sound.Tone(), sound.pitch(36 + (t & 7)))
    sound.pulse(.two, sound.Tone(), sound.pitch(40))
    sound.wave(.full, sound.pitch(36))
    sound.noise(.short, sound.Env(), 40)
";
    let src = drain_source("use std.sound\n", "  voices all\n", body, "")
        .replace(
            "actor Ball 8x8 sprite ball {}",
            "actor Ball 8x8 sprite ball {\n  every frame {\n    pos.y += 1\n    if pos.y > 140 { pos.y = 96 }\n  }\n}",
        )
        .replace("* 12 + 8, 48)", "* 12 + 8, 96)");
    assert!(
        src.contains("pos.y += 1") && src.contains(", 96))"),
        "{src}"
    );
    frames_agree("rv196-snd4-sweep", &src, 240);
}

/// The emitted program of the probe above carries what it claims: TIMER
/// and SOUND beside RASTER_X, RASTER_Y, HUD, FADE and SPRITES.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv196_the_sound_probe_has_timer_and_sound() {
    let body = format!("    if t & 15 == 0 {{ play beep }}\n{}", past_budget());
    let src = drain_source(SFX, HUD, &body, FADE);
    let parses = vec![ldh_syntax::check("rv196-stop-snd.ldh", &src)];
    let checked = ldh_check::check(&parses);
    let lir = crate::built_roms::optimized(
        ldh_lower::lower_with_art(&checked, &ball_art()).expect("lowers"),
    );
    let asm = ldh_gb::emit(&lir).expect("emits");
    for flag in [
        "RASTER_X", "RASTER_Y", "HUD", "FADE", "SPRITES", "SOUND", "TIMER",
    ] {
        assert!(asm.contains(&format!("DEF {flag} EQU 1")), "{flag}");
    }
}
