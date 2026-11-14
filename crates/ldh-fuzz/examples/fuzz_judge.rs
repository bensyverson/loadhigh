//! Judges programs by ldh-fuzz's properties and prints each failure, for
//! triaging a find or checking a reproducer by hand.
//!
//! Run: `cargo run -q -p ldh-fuzz --example fuzz_judge -- FILE...`
//! With `--minimize KEY FILE`, prints FILE minimized while it still fails
//! with KEY.

use std::fmt::Write as _;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut out = String::new();
    if args.first().map(String::as_str) == Some("--minimize") {
        let (Some(key), Some(path)) = (args.get(1), args.get(2)) else {
            eprintln!("usage: fuzz_judge --minimize KEY FILE");
            std::process::exit(2);
        };
        let source = std::fs::read_to_string(path).expect("a readable file");
        let fails = |s: &str| ldh_fuzz::judge(s).failures.iter().any(|f| &f.key == key);
        out.push_str(&ldh_fuzz::minimize(&source, 5000, fails));
    } else {
        for path in &args {
            let source = std::fs::read_to_string(path).expect("a readable file");
            let j = ldh_fuzz::judge(&source);
            let _ = writeln!(
                out,
                "{path}: parsed {} accepted {} typed {} ran {}",
                j.parsed, j.accepted, j.typed, j.ran
            );
            for f in &j.failures {
                let _ = writeln!(out, "  {:?} {}\n    {}", f.property, f.key, f.detail);
            }
        }
    }
    print!("{out}");
}
