//! Review rv193's probes of 82b6897a (off_trail.rs, starts.rs ▸ spawnable).

use super::rv101_probes::diags_files;

/// Lines 1 to 16: a game, two scenes, a flag and `proc leave`, whose
/// `goto B` is on line 13; line 17 is `record Q`, whose default calls it.
const BASE: &str = "game T { target: dmg, edition: 1 }\nscene S {\n  loop { yield }\n}\nscene B {\n  loop { yield }\n}\nstart S\nvar go: bool = false\nvar n: u8 = 0\nproc leave() -> u8 {\n  if go {\n    goto B\n  }\n  return 1\n}\nrecord Q { b: u8 = leave() }\n";

fn all(decls: &str) -> Vec<String> {
    diags_files(&[("t.ldh", &format!("{BASE}{decls}"))])
        .iter()
        .map(|d| {
            format!(
                "{}:{} {}: {}",
                d.primary.line,
                d.primary.col,
                d.code.name(),
                d.message
            )
        })
        .collect()
}

fn pure(decls: &str) -> Vec<String> {
    diags_files(&[(
        "t.ldh",
        &format!("{}{decls}", &BASE[..BASE.find("record Q").unwrap()]),
    )])
    .iter()
    .map(|d| {
        format!(
            "{}:{} {}: {}",
            d.primary.line,
            d.primary.col,
            d.code.name(),
            d.message
        )
    })
    .collect()
}

/// A `wait until` whose condition's default only writes a var: clean.
#[test]
fn a_wait_until_with_a_write_only_default_is_clean() {
    let src = "proc bump() -> u8 {\n  n += 1\n  return n\n}\nrecord R { b: u8 = bump() }\nscene P {\n  wait until R().b > 3\n  loop { yield }\n}\n";
    assert_eq!(pure(src), Vec::<String>::new());
}

/// A protocol spawn of a protocol no actor conforms to: no panic, no
/// D-DEFAULT-* report.
#[test]
fn a_protocol_spawn_with_no_conformer_does_not_refuse_by_defaults() {
    let src = "protocol Lonely { k: u8 }\nactor K 8x8 {\n  k: u8 = 0\n  loop { yield }\n}\npool ks: K[2]\nproc mk(p: pool Lonely) {\n  spawn Lonely(k: 1) in p\n}\nscene P {\n  loop { yield }\n}\n";
    let got = pure(src);
    assert!(got.iter().all(|e| !e.contains("D-DEFAULT")), "{got:?}");
}

/// A guard of `on hit` whose condition constructs a trail default:
/// evaluated by the scheduler (scheduler.rs ▸ guard_holds).
#[test]
fn an_on_hit_guard_reaching_a_goto_is_refused() {
    let src = "actor B 8x8 {\n  loop { yield }\n}\nactor A 8x8 {\n  on hit B when Q().b >= 1 {\n    n += 1\n  }\n  loop { yield }\n}\nscene P {\n  spawn A()\n  spawn B()\n  loop { yield }\n}\n";
    let got = all(src);
    assert!(
        got.iter().any(|e| e.contains("D-DEFAULT-NEEDS-TRAIL")),
        "{got:?}"
    );
}

/// An `on` event's guard.
#[test]
fn an_on_event_guard_reaching_a_goto_is_refused() {
    let src = "event Ping(x: u8)\nscene P {\n  on Ping(v) when Q().b >= 1 {\n    n += 1\n  }\n  loop { yield }\n}\n";
    let got = all(src);
    assert!(
        got.iter().any(|e| e.contains("D-DEFAULT-NEEDS-TRAIL")),
        "{got:?}"
    );
}

/// A pool parameter protocol spawn whose conformer A's default spawns
/// through a *different* concrete pool (a kind B, not A): the spawn can
/// never make an A there, yet the conformer rule refuses A.k's default as
/// spawning its own kind.
#[test]
#[ignore = "red probe: review rv193 F1"]
fn a_protocol_spawn_into_another_kinds_concrete_pool_from_a_default() {
    let src = "protocol Has { k: u8 }\nactor A: Has 8x8 {\n  k: u8 = mk(bs)\n  loop { yield }\n}\nactor Bk: Has 8x8 {\n  k: u8 = 0\n  loop { yield }\n}\npool as_: A[4]\npool bs: Bk[4]\nproc mk(p: pool Has) -> u8 {\n  spawn Has(k: 1) in p\n  return 1\n}\nscene P {\n  spawn A() in as_\n  loop { yield }\n}\n";
    let got = pure(src);
    eprintln!("{got:#?}");
    assert_eq!(got, Vec::<String>::new());
}
