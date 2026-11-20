//! Every frozen trace case (fixtures/README.md ▸ traces) parses into
//! ldh-ir's types and serializes back byte for byte: each `trace.jsonl`
//! line, each `input.json` and each `layout.json`.

use std::fs;
use std::path::{Path, PathBuf};

use ldh_ir::{Input, Layout, TraceRecord};

/// Each case directory that holds a trace (`numeric/` holds vectors).
fn cases() -> Vec<PathBuf> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/traces");
    let mut out: Vec<PathBuf> = fs::read_dir(&root)
        .unwrap_or_else(|e| panic!("{}: {e}", root.display()))
        .map(|e| e.expect("a readable entry").path())
        .filter(|p| p.join("trace.jsonl").is_file())
        .collect();
    out.sort();
    assert_eq!(out.len(), 27, "every trace case under {}", root.display());
    out
}

fn read(path: &Path) -> String {
    fs::read_to_string(path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

#[test]
fn every_trace_record_round_trips() {
    for case in cases() {
        let path = case.join("trace.jsonl");
        let text = read(&path);
        assert!(text.ends_with('\n'), "{}", path.display());
        for (i, line) in text.lines().enumerate() {
            let record = TraceRecord::from_json_line(line)
                .unwrap_or_else(|e| panic!("{}:{}: {e}", path.display(), i + 1));
            assert_eq!(
                record.tick as usize,
                i + 1,
                "{}: record k is tick k",
                path.display()
            );
            let back = record.to_json_line();
            assert!(
                back == line,
                "{}:{}:\n{back}\n{line}",
                path.display(),
                i + 1
            );
        }
    }
}

#[test]
fn every_input_round_trips() {
    for case in cases() {
        let path = case.join("input.json");
        let text = read(&path);
        let input = Input::from_json(&text).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
        assert_eq!(input.to_json(), text, "{}", path.display());
    }
}

#[test]
fn every_layout_round_trips() {
    for case in cases() {
        let path = case.join("layout.json");
        let text = read(&path);
        let layout = Layout::from_json(&text).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
        assert_eq!(layout.to_json(), text, "{}", path.display());
    }
}

/// The sound step's writes (06 ▸ Trace format ▸ Sound in the trace; leaf
/// wTXM7d): `sound: [[addr, value], …]`, in its sorted place between
/// `scene_fields` and `tick`, absent for a tick that wrote none.
#[test]
fn a_records_sound_writes_round_trip_in_their_sorted_place() {
    const BASE: &str = r#"{"actors": [], "at": {}, "budget": null, "camera": {"x": 0, "y": 0}, "measured": null, "pools": {}, "rng": {}, "scene": "A", "scene_fields": {}, "tick": 1, "vars": {}}"#;
    let mut r = TraceRecord::from_json_line(BASE).unwrap();
    assert_eq!(r.sound, None);
    assert_eq!(r.to_json_line(), BASE);
    r.sound = Some(vec![(0xFF12, 8), (0xFF14, 0x80)]);
    let line = r.to_json_line();
    assert!(
        line.contains(r#""scene_fields": {}, "sound": [[65298, 8], [65300, 128]], "tick": 1"#),
        "{line}"
    );
    assert_eq!(TraceRecord::from_json_line(&line).unwrap(), r);
}

/// Question 813 (b): `display.blocked`, the drains blocked appends asked
/// for, in its sorted place after `backlog`, absent while 0 so the frozen
/// traces keep their bytes.
#[test]
fn a_displays_blocked_count_round_trips_in_its_sorted_place() {
    const BASE: &str = r#"{"actors": [], "at": {}, "budget": null, "camera": {"x": 0, "y": 0}, "display": {"backlog": {"double": 0, "visible": 9}, "pending": 0, "shown": 0, "tear": 1}, "measured": null, "pools": {}, "rng": {}, "scene": "A", "scene_fields": {}, "tick": 1, "vars": {}}"#;
    let mut r = TraceRecord::from_json_line(BASE).unwrap();
    assert_eq!(r.display.unwrap().blocked, 0);
    assert_eq!(r.to_json_line(), BASE);
    r.display.as_mut().unwrap().blocked = 3;
    let line = r.to_json_line();
    assert!(
        line.contains(r#""backlog": {"double": 0, "visible": 9}, "blocked": 3, "pending": 0"#),
        "{line}"
    );
    assert_eq!(TraceRecord::from_json_line(&line).unwrap(), r);
}
