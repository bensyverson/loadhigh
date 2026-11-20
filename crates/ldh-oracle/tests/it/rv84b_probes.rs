//! Review rv84b's probes of the oracle after rv83a's fixes: key events
//! over every fixture's input, and `Serve`'s answer deadline against a
//! gbcli op its wall guard does not bound. A probe that confirms a bug is
//! ignored with its finding number and asserts the behavior the oracle
//! should have.

use std::collections::BTreeSet;
use std::fs;
use std::path::PathBuf;
use std::sync::mpsc;
use std::time::Duration;

use gbcli_protocol::{
    BuildArgs, BuildMade, KeyAction, PROTOCOL_VERSION, Response, ResultBody, VersionMade,
    WallGuardSeconds,
};
use ldh_ir::Input;
use ldh_oracle::gbcli::{Serve, key_events};

/// Sound: for every fixture's input, the held set the ROM is driven to
/// (key_events replayed, press adds, release removes) is the
/// interpreter's at every tick (ldh-interp session.rs `drive`).
#[test]
fn rv84b_every_fixture_input_drives_the_rom_as_the_interpreter() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/traces");
    let mut seen = 0;
    for entry in fs::read_dir(&root).unwrap() {
        let path = entry.unwrap().path().join("input.json");
        let Ok(text) = fs::read_to_string(&path) else {
            continue;
        };
        let input = Input::from_json(&text).unwrap();
        seen += 1;
        let events = key_events(&input);
        assert_eq!(events.len(), input.ticks as usize, "{}", path.display());
        let mut held = BTreeSet::new();
        for (t, evs) in events.iter().enumerate() {
            for e in evs {
                assert_eq!(e.at, 0);
                let b = format!("{:?}", e.button);
                match e.action {
                    KeyAction::Press => assert!(held.insert(b), "{}: double press", path.display()),
                    KeyAction::Release => {
                        assert!(held.remove(&b), "{}: stray release", path.display())
                    }
                }
            }
            let want: BTreeSet<String> = input
                .keys
                .iter()
                .rev()
                .find(|k| k.tick as usize <= t)
                .map(|k| k.held.iter().map(|b| format!("{b:?}")).collect())
                .unwrap_or_default();
            assert_eq!(held, want, "{} at tick {t}", path.display());
        }
    }
    assert!(seen > 20, "only {seen} fixture inputs found");
}

fn fake_gbcli(name: &str, body: &str) -> PathBuf {
    use std::os::unix::fs::PermissionsExt;
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("rv84b");
    fs::create_dir_all(&dir).unwrap();
    let path = dir.join(name);
    fs::write(&path, format!("#!/bin/sh\n{body}\n")).unwrap();
    fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).unwrap();
    path
}

fn answer(id: &str, body: ResultBody) -> String {
    serde_json::to_string(&Response::ok(id, None, body)).unwrap()
}

/// F1. gbcli's `build` op does not run under the request's wall guard:
/// gbcli crates/server/src/handle/build.rs builds with
/// `BuildOptions::new`, whose tool timeout is gbcli_build `TOOL_TIMEOUT`,
/// 120 s per rgbasm, rgblink or rgbfix run (crates/build/src/project.rs
/// line 59), and the interrupter the watchdog arms is polled only by
/// emulation. So a healthy build may answer well past the wall guard, and
/// `Serve::call` kills it at guard + 2 s (62 s with no guard set) calling
/// it wedged. Here the guard is 1 s and the fake build answers after 4 s,
/// as a slow but healthy build past 62 s would; the build should succeed.
#[test]
#[ignore = "pre-release: takes about 4 s"]
fn prerelease_timing_rv84b_a_slow_build_is_not_killed_by_the_wall_guard_deadline() {
    let version = answer(
        "1",
        ResultBody {
            version: Some(VersionMade {
                gbcli: "0.1.0".into(),
                protocol: PROTOCOL_VERSION,
                sameboy: "x".into(),
                patch_set: "y".into(),
            }),
            ..ResultBody::default()
        },
    );
    let built = answer(
        "2",
        ResultBody {
            build: Some(
                serde_json::from_str::<BuildMade>(
                    r#"{"rgbds": "x", "sources": [], "outputs": [], "diagnostics": []}"#,
                )
                .unwrap(),
            ),
            ..ResultBody::default()
        },
    );
    let bin = fake_gbcli(
        "slowbuild",
        &format!(
            "read line\nprintf '%s\\n' '{version}'\nread line\nsleep 4\nprintf '%s\\n' '{built}'\ncat >/dev/null"
        ),
    );
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR"));
        let mut s = Serve::start(&bin, &dir, None).expect("version answered");
        s.set_wall_guard(Some(WallGuardSeconds::new(1).unwrap()));
        let r = s.build(BuildArgs::default()).map(|_| ());
        let _ = tx.send(r);
    });
    let got = rx
        .recv_timeout(Duration::from_secs(10))
        .expect("an answer within 10 s");
    assert!(got.is_ok(), "a healthy slow build was refused: {got:?}");
}
