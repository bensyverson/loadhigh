//! Issue Sioh0s: the music app's part stream finishes while a wobbling
//! creature sings back-to-back notes (04 §7 ▸ Sprite parts). The creature's
//! waver is a `sound.tune` every tick of a note, so a stream that waited
//! for a tick with no sound write at all never ran, and the app, which
//! draws nothing while `lead.pending` holds, stopped drawing for good.

use std::path::Path;
use std::process::Command;

use crate::rv102_probes::gbcli;

const APP: &str = "../../fixtures/band";

/// The lead wobbling, a note of one step on every step of pattern 1, then
/// its row dressed as another creature.
fn probe() -> String {
    let notes: String = (0..16)
        .map(|k| {
            format!(
                "  set piece.patterns[0].parts[0].steps[{k}].note = 5\n  \
                 set piece.patterns[0].parts[0].steps[{k}].len = 1\n"
            )
        })
        .collect();
    format!(
        "test ZS1 \"back-to-back wobbling notes leave a re-dressed row's parts landing\" {{\n  \
         tick 2\n  set piece.insts[0].wobble = 3\n{notes}  \
         set piece.lineup[0] = 2\n  set worn = 16\n  tick 600\n  \
         expect clock.playing\n  expect !landing\n}}\n"
    )
}

fn copy_tree(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).unwrap();
    for entry in std::fs::read_dir(from).unwrap() {
        let entry = entry.unwrap();
        let name = entry.file_name();
        if entry.file_type().unwrap().is_dir() {
            copy_tree(&entry.path(), &to.join(&name));
        } else {
            std::fs::copy(entry.path(), to.join(&name)).unwrap();
        }
    }
}

#[test]
#[ignore = "pre-release: builds the music app and runs 602 ticks on both executors"]
fn prerelease_the_music_app_dresses_a_row_while_a_wobbling_creature_sings() {
    let Some(bin) = gbcli() else {
        eprintln!("skipped: no gbcli (set LDH_GBCLI)");
        return;
    };
    let app = Path::new(env!("CARGO_TARGET_TMPDIR")).join("app-stream/app");
    let _ = std::fs::remove_dir_all(&app);
    copy_tree(&Path::new(env!("CARGO_MANIFEST_DIR")).join(APP), &app);
    std::fs::write(app.join("tests_zstream.ldh"), probe()).unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_ldh"))
        .arg("test")
        .arg(&app)
        // Host time, not the game: a busy machine passes gbcli's 60 s guard.
        .args([
            "--on",
            "both",
            "--only",
            "ZS1",
            "--json",
            "--wall-guard",
            "3600",
        ])
        .env("LDH_GBCLI", &bin)
        .output()
        .unwrap();
    let text = String::from_utf8_lossy(&out.stdout);
    let v: serde_json::Value = serde_json::from_str(text.trim())
        .unwrap_or_else(|e| panic!("{e}: {}", String::from_utf8_lossy(&out.stderr)));
    let t = &v["result"]["tests"][0];
    assert_eq!(t["name"], "ZS1", "{v}");
    assert_eq!(t["status"], "pass", "{v}");
    assert_eq!(t["rom"]["status"], "pass", "{v}");
}
