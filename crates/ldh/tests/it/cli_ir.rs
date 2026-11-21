//! `ldh ir` (07 ▸ Verbs, the Read row): criterion ZzE's CLI half, every
//! order program's LIR printed with `--json`; and a program the backend
//! cannot lower yet refused by name with exit 5, never printed half-made.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

const ORDER: [&str; 17] = [
    "das",
    "event",
    "r13-for",
    "r13-wait",
    "r13-walk",
    "r19-freeze",
    "r19-hit",
    "r19-kill",
    "r19-m",
    "r19-nest",
    "r19-owner",
    "r19-press",
    "r19-scenes",
    "r19-self",
    "r19-start",
    "r19-susp",
    "r19-vec",
];

fn repo() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn ldh(dir: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_ldh"))
        .args(args)
        .current_dir(dir)
        .output()
        .expect("the ldh binary runs")
}

#[test]
fn ldh_ir_json_prints_every_order_programs_lir() {
    for name in ORDER {
        let file = format!("fixtures/programs/{name}.ldh");
        let o = ldh(&repo(), &["ir", "--json", &file]);
        let out = String::from_utf8(o.stdout).unwrap();
        assert_eq!(
            o.status.code(),
            Some(0),
            "{name}: {out}{}",
            String::from_utf8_lossy(&o.stderr)
        );
        let v: serde_json::Value = serde_json::from_str(&out).unwrap();
        assert_eq!(v["ok"], true, "{name}");
        let lir = &v["result"]["lir"];
        assert_eq!(lir["target"], "dmg", "{name}");
        assert!(!lir["scenes"].as_array().unwrap().is_empty(), "{name}");
        assert!(!lir["scripts"].as_array().unwrap().is_empty(), "{name}");
        assert_eq!(v["result"]["target"], "dmg");
    }
}

#[test]
fn ldh_ir_text_lists_each_owners_trails() {
    let o = ldh(&repo(), &["ir", "fixtures/programs/r13-wait.ldh"]);
    assert_eq!(o.status.code(), Some(0));
    let out = String::from_utf8(o.stdout).unwrap();
    assert!(out.contains("scene W"), "{out}");
    assert!(out.contains("kind Late"), "{out}");
    assert!(out.contains("on ping: T at +14"), "{out}");
}

#[test]
fn a_construct_the_backend_does_not_lower_is_exit_5_by_name() {
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("cli_ir_par");
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(
        dir.join("game.ldh"),
        // A cut in a task stood here until leaf jfh0SY lowered it.
        "game G { target: dmg, edition: 1 }\nvar n: u8 = 0\nscene S {\n  race {\n    wait 1\n    cut { n += 1 }\n  } with { wait 9 }\n  loop { yield }\n}\nstart S\n",
    )
    .unwrap();
    let o = ldh(&dir, &["ir", "--json", "game.ldh"]);
    assert_eq!(o.status.code(), Some(5));
    let v: serde_json::Value = serde_json::from_slice(&o.stdout).unwrap();
    assert_eq!(v["error"]["code"], "unsupported");
    assert!(
        v["error"]["message"]
            .as_str()
            .unwrap()
            .contains("a `cut` in a `race` branch"),
        "{v}"
    );
}
