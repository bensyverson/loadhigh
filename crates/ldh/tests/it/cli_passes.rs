//! `--passes LIST` on `ldh ir` (and `ldh build`, `ldh measure`, which
//! share its parser): ldh-opt's passes run on the LIR by default, `none`
//! shows the lowering's own, and a name that is no pass is a usage error
//! (07 Revision 512).

use std::path::Path;
use std::process::{Command, Output};

fn ldh(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_ldh"))
        .args(args)
        .current_dir(Path::new(env!("CARGO_MANIFEST_DIR")).join("../.."))
        .output()
        .unwrap()
}

/// The routines' names in `ldh ir --json`'s LIR.
fn routines(args: &[&str]) -> Vec<String> {
    let o = ldh(args);
    assert_eq!(o.status.code(), Some(0), "{o:?}");
    let v: serde_json::Value = serde_json::from_slice(&o.stdout).unwrap();
    v["result"]["lir"]["routines"]
        .as_array()
        .map(|a| {
            a.iter()
                .map(|r| r["name"].as_str().unwrap().to_owned())
                .collect()
        })
        .unwrap_or_default()
}

#[test]
fn ir_prints_the_lir_after_the_passes_unless_told_none() {
    let plat = "fixtures/programs/plat.ldh";
    let none = routines(&["ir", plat, "--json", "--passes", "none"]);
    let all = routines(&["ir", plat, "--json"]);
    assert!(none.iter().any(|r| r == "platformer.cell_of"), "{none:?}");
    assert!(!all.iter().any(|r| r == "platformer.cell_of"), "{all:?}");
    assert_eq!(
        all,
        routines(&["ir", plat, "--json", "--passes", "forward,inline"])
    );
}

#[test]
fn a_name_that_is_no_pass_is_a_usage_error() {
    for verb in ["ir", "build", "measure"] {
        let o = ldh(&[verb, "fixtures/programs/plat.ldh", "--passes", "unroll"]);
        assert_eq!(o.status.code(), Some(2), "{verb}: {o:?}");
        let err = String::from_utf8_lossy(&o.stderr);
        assert!(err.contains("`unroll` is not a pass"), "{verb}: {err}");
        assert!(
            err.contains("absolute, inline, specialize, fold, forward"),
            "{verb}: {err}"
        );
    }
}
