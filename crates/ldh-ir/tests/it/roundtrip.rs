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
