//! Review rv116's fixes to `ldh measure` (leaf AN34EG): a restart is
//! exempt by the ROM's scene-start counter, every gbcli refusal gets its
//! own error, an overrun warns even with no scene declaration to point at,
//! and a run of no ticks lists the game's scenes. The probes that run
//! gbcli are rv116_probes.rs.

use gbcli_protocol::{ErrorBody, ErrorCode as Gbcli};
use ldh::measure::{harness_error, overrun_warnings};
use ldh_gbcli::HarnessError;
use ldh_gbcli::measure::{MeasureError, Probe, TickCost, report};
use ldh_help::ErrorCode;
use ldh_ir::Layout;

const FRAME_M: u64 = 17_556;

fn names(list: &[&str]) -> Vec<String> {
    list.iter().map(|s| (*s).to_owned()).collect()
}

/// 04 §3: a `goto` to the current scene restarts it. The scene byte reads
/// the same before and after, so only the scene-start counter shows it.
#[test]
fn a_restart_is_listed_as_a_change_and_never_gated() {
    let t = |tick, scene_started, m| TickCost {
        tick,
        scene: Some(0),
        next: Some(0),
        scene_started,
        display_off: None,
        cut_wait: 0,
        m,
    };
    let costs = [t(0, false, 700), t(1, true, 9_000), t(2, false, 650)];
    let r = report(&costs, &names(&["A"]), FRAME_M);
    let a = &r.scenes[0];
    assert_eq!(a.ticks, 2);
    assert_eq!(a.worst.map(|w| (w.tick, w.m)), Some((0, 700)));
    assert_eq!(a.changes.len(), 1);
    assert_eq!((a.changes[0].tick, a.changes[0].to.as_str()), (1, "A"));
}

/// The layout's `$measured` names the scene-start counter the measure reads.
#[test]
fn a_layout_names_the_scene_start_counter() {
    let text = r#"{
  "ticks": { "address": "$C001", "type": "u32" },
  "scene": { "address": "$C005", "type": "enum:A" },
  "$measured": { "scene_starts": "$C006" }
}"#;
    let layout = Layout::from_json(text).unwrap();
    let probe = Probe::from_layout(&layout, |a| match a.base {
        ldh_ir::AddressBase::Absolute(n) => Ok(n),
        ldh_ir::AddressBase::Symbol(_) => Err(ldh_gbcli::HarnessError::Layout("no symbols".into())),
    })
    .unwrap();
    assert_eq!(probe.scene_starts, Some(0xC006));
}

/// Each gbcli refusal is the `ldh` error of its kind, gbcli's code and
/// message kept; none falls to "gbcli is missing" unless gbcli is.
#[test]
fn each_gbcli_refusal_gets_its_own_error() {
    let cases = [
        (Gbcli::BudgetExhausted, ErrorCode::BudgetExhausted),
        (Gbcli::TargetNotReached, ErrorCode::BudgetExhausted),
        (Gbcli::WallGuard, ErrorCode::WallGuard),
        (Gbcli::Unsupported, ErrorCode::Unsupported),
        (Gbcli::IoFailed, ErrorCode::IoFailed),
        (Gbcli::ToolchainMissing, ErrorCode::ToolchainMissing),
        (Gbcli::BootRomMissing, ErrorCode::ToolchainMissing),
        (Gbcli::BuildFailed, ErrorCode::BuildFailed),
        (Gbcli::RomUnreadable, ErrorCode::BuildFailed),
        (Gbcli::SymbolsUnreadable, ErrorCode::BuildFailed),
        (Gbcli::UnknownSymbol, ErrorCode::BuildFailed),
        (Gbcli::AmbiguousSymbol, ErrorCode::BuildFailed),
        (Gbcli::BadAddress, ErrorCode::BuildFailed),
        (Gbcli::BadExpression, ErrorCode::BuildFailed),
        (Gbcli::BadRequest, ErrorCode::BuildFailed),
    ];
    for (code, want) in cases {
        let e = harness_error(
            "game.ldh",
            MeasureError::Harness(HarnessError::Gbcli {
                request: "3".into(),
                error: Box::new(ErrorBody::new(
                    code,
                    "the words gbcli said",
                    "gbcli's remedy",
                )),
            }),
        );
        assert_eq!(e.code, want, "{code:?}: {e:?}");
        assert!(
            e.message.contains("the words gbcli said"),
            "{code:?}: {e:?}"
        );
    }
    // gbcli's own faults are its, not the game's: the environment exit,
    // with gbcli's code named and no claim that the binary is missing.
    for code in [Gbcli::Internal, Gbcli::SessionBusy, Gbcli::NoSession] {
        let e = harness_error(
            "game.ldh",
            MeasureError::Harness(HarnessError::Gbcli {
                request: "3".into(),
                error: Box::new(ErrorBody::new(
                    code,
                    "the words gbcli said",
                    "gbcli's remedy",
                )),
            }),
        );
        assert_eq!(e.exit, 5, "{code:?}: {e:?}");
        assert!(
            e.message.contains("the words gbcli said"),
            "{code:?}: {e:?}"
        );
        assert!(!e.remedy.contains("LDH_GBCLI names"), "{code:?}: {e:?}");
    }
    // A broken pipe or a missing binary is still the toolchain's.
    let e = harness_error(
        "game.ldh",
        MeasureError::Harness(HarnessError::Missing {
            binary: "gbcli".into(),
            why: "not found".into(),
        }),
    );
    assert_eq!(e.code, ErrorCode::ToolchainMissing);
}

/// An overrun in a game with no scene declaration to point at (a scene
/// byte past the names) still warns, so `--deny-warnings` still fails.
#[test]
fn an_overrun_with_no_scene_declaration_still_warns() {
    let t = |tick, m| TickCost {
        tick,
        scene: Some(3),
        next: Some(3),
        scene_started: false,
        display_off: None,
        cut_wait: 0,
        m,
    };
    let r = report(&[t(0, 20_000)], &names(&["A"]), FRAME_M);
    let parse = ldh_syntax::check("game.ldh", "game G { target: dmg }\n");
    let w = overrun_warnings(&r, &[parse]);
    assert_eq!(w.len(), 1, "{w:?}");
    assert_eq!(w[0].primary.file, "game.ldh");
}

/// `--logic-ticks 0` measures nothing, and lists the game's scenes as not
/// reached rather than one scene named `game`.
#[test]
fn a_run_of_no_ticks_lists_the_named_scenes() {
    let r = report(&[], &names(&["A", "B"]), FRAME_M);
    let scenes: Vec<&str> = r.scenes.iter().map(|s| s.scene.as_str()).collect();
    assert_eq!(scenes, ["A", "B"]);
    assert!(r.scenes.iter().all(|s| s.worst.is_none()));
}

/// A ROM that never reaches its ready test is `NotReady`: gbcli answers
/// the run's ended frame budget with an error, as it does a long tick.
#[test]
fn a_rom_never_ready_is_not_ready() {
    use ldh_gbcli::measure::{Counter, Script, measure_ticks};
    let Some(bin) = crate::rv116_probes::gbcli() else {
        eprintln!("skipped: no gbcli (set LDH_GBCLI)");
        return;
    };
    let dir = std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join("rv116-fixes-never-ready");
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join(".gbcli")).unwrap();
    let rom = dir.join("hand.gb");
    let src = crate::rv116_probes::hand_rom(0);
    ldh_gbcli::build_asm(&bin, &dir.join("build"), &src, &rom).unwrap();
    let mut serve = ldh_gbcli::Serve::start(&bin, &dir, Some(("hand", &rom))).unwrap();
    let probe = Probe {
        ready: Some("[$C004] == 2".to_owned()),
        counter: Counter::U32(0xC000),
        scene: None,
        scene_starts: None,
        tick_off: None,
        cut: None,
    };
    let script = Script {
        ticks: 1,
        keys: Vec::new(),
        pokes: Vec::new(),
    };
    let e = measure_ticks(&mut serve, &probe, &script).unwrap_err();
    assert!(matches!(e, MeasureError::NotReady { .. }), "{e:?}");
}
