//! Four targets of the wrong type, each refused by the elaborator where
//! today's checker accepted the program and the interpreter met it (leaves
//! zZ1Nse, KfIG61, XTI68Q, 8OYIzo; 12 Revisions 42 to 45): a spawn of one
//! kind into a pool of another, a spawn into a name that is no pool, a kill
//! of a value that is no actor, and an index of a value that is no array,
//! ring or pool. Each is D-TYPE-MISMATCH (a name that names nothing,
//! D-UNKNOWN-NAME); until the cut-over (leaf kVipam) today's checker still
//! accepts them, so the default build shows each as no typed AST, and shadow
//! mode as the elaborator's diagnostic.

use super::core_elab_stmts::{DECLS, probe, refused};
use super::shadow::CORE_TYPING;

const POOLS: &str = "actor Mortal 8x8 {
  id: u8 = 0
}
actor Caller 8x8 {
}
pool ms: Caller[3]
pool mortals: Mortal[3]
";

#[track_caller]
fn starts(d: &str, want: &str) {
    assert!(d.starts_with(want), "wanted {want} at the start of:\n{d}");
}

/// What `ldh_check::check` makes of `src` (after [`DECLS`]): its errors'
/// messages, and whether it has a typed AST.
fn checked(src: &str) -> (Vec<String>, bool) {
    let src = format!("{DECLS}{src}\n");
    let parses = [ldh_syntax::check("t.ldh", &src)];
    let c = ldh_check::check(&parses);
    let errors = c
        .diagnostics
        .iter()
        .filter(|d| d.severity == ldh_diag::Severity::Error)
        .map(|d| format!("{} {}", d.code.name(), d.message))
        .collect();
    (errors, c.typed.is_some())
}

/// Today's checker accepts `src` with no typed AST; shadow mode refuses it
/// with an error whose text starts `want`.
#[track_caller]
fn untyped_until_cut_over(src: &str, want: &str) {
    let (errors, typed) = checked(src);
    assert!(!typed, "a typed AST for:\n{src}");
    if CORE_TYPING {
        assert!(
            errors.iter().any(|e| e.starts_with(want)),
            "wanted {want} among {errors:?}"
        );
    } else {
        assert!(errors.is_empty(), "today's checker refuses it: {errors:?}");
    }
}

// zZ1Nse: a spawn into a pool of another kind.

const SPAWN_MISMATCH: &str = "D-TYPE-MISMATCH [Mortal] expected Caller in a spawn into ms, a pool Caller, found Mortal (Mortal(…))";

#[test]
fn a_spawn_into_a_declared_pool_of_another_kind_is_a_mismatch() {
    // The fuzzer's minimized case (campaign.rs, seed 1 case 1033).
    let d = refused(&format!(
        "{POOLS}scene K {{\n  spawn Mortal(id: 4) in ms\n}}"
    ));
    starts(&d, SPAWN_MISMATCH);
    assert!(
        d.contains("spawn Caller(…) in ms, or spawn Mortal(…) in a pool of Mortal"),
        "{d}"
    );
}

#[test]
fn a_spawn_read_as_a_value_into_a_pool_of_another_kind_is_a_mismatch() {
    let d = refused(&format!(
        "{POOLS}scene K {{\n  if let m = spawn Mortal() in ms {{\n    m.id = 1\n  }}\n}}"
    ));
    starts(&d, SPAWN_MISMATCH);
}

#[test]
fn a_spawn_into_a_pool_parameter_of_another_kind_is_a_mismatch() {
    // Revision 111's rule, for a kind into a `pool K` parameter.
    let d = refused(&format!(
        "{POOLS}proc add(into: pool Caller) {{\n  spawn Mortal() in into\n}}"
    ));
    starts(
        &d,
        "D-TYPE-MISMATCH [Mortal] expected Caller in a spawn into into, a pool Caller, found Mortal",
    );
}

#[test]
fn a_spawn_into_a_pool_of_its_own_kind_stays_typed() {
    let p = probe(&format!(
        "{POOLS}scene K {{\n  spawn Mortal(id: 4) in mortals\n  spawn Caller() in ms\n}}"
    ));
    assert!(p.defects.is_empty(), "{:?}", p.defects);
    assert!(p.diags.is_empty(), "{:?}", p.diags);
    assert!(p.program.is_some(), "{:?}", p.earlier);
}

#[test]
fn a_spawn_into_a_pool_of_another_kind_has_no_typed_ast() {
    untyped_until_cut_over(
        &format!("{POOLS}scene K {{\n  spawn Mortal(id: 4) in ms\n}}\nstart K"),
        "D-TYPE-MISMATCH expected Caller in a spawn into ms, a pool Caller, found Mortal",
    );
}

// KfIG61: a spawn into a name that is no pool.

#[test]
fn a_spawn_into_a_parameter_that_is_no_pool_is_a_mismatch() {
    let d = refused(&format!(
        "{POOLS}proc add(n: u8) {{\n  spawn Mortal() in n\n}}"
    ));
    starts(
        &d,
        "D-TYPE-MISMATCH [n] expected a pool in spawn, found u8 (n)",
    );
    assert!(
        d.contains("spawn Mortal(…) in mortals, a pool of Mortal"),
        "{d}"
    );
}

#[test]
fn a_spawn_into_a_non_pool_with_no_pool_of_its_kind_says_how_to_make_one() {
    let d = refused("actor Rock 8x8 {\n}\nproc add(n: u8) {\n  spawn Rock() in n\n}");
    starts(
        &d,
        "D-TYPE-MISMATCH [n] expected a pool in spawn, found u8 (n)",
    );
    assert!(
        d.contains(
            "spawn Rock(…) in a pool of Rock: declare pool NAME: Rock[N], or take into: pool Rock"
        ),
        "{d}"
    );
}

#[test]
fn a_spawn_into_a_global_that_is_no_pool_is_a_mismatch() {
    let d = refused(&format!("{POOLS}scene K {{\n  spawn Mortal() in x\n}}"));
    starts(
        &d,
        "D-TYPE-MISMATCH [x] expected a pool in spawn, found u8 (x)",
    );
}

#[test]
fn a_local_hides_a_declared_pool_of_its_name_in_a_spawn() {
    // The resolver's scope rule: a local nearer than a declaration.
    let d = refused(&format!(
        "{POOLS}scene K {{\n  let mortals: u8 = 3\n  spawn Mortal() in mortals\n}}"
    ));
    starts(
        &d,
        "D-TYPE-MISMATCH [mortals] expected a pool in spawn, found u8 (mortals)",
    );
}

#[test]
fn a_spawn_into_a_name_that_is_no_value_has_no_defect() {
    // A kind, a scene and an enum named where a pool goes: refused, never
    // a checker defect.
    for target in ["Caller", "K", "Mood"] {
        let p = probe(&format!(
            "{POOLS}enum Mood {{ up, down }}\nscene K {{\n  spawn Mortal() in {target}\n}}"
        ));
        assert!(p.defects.is_empty(), "{target}: {:?}", p.defects);
        assert!(p.program.is_none(), "{target}");
        assert!(
            !p.diags.is_empty() || !p.earlier.is_empty(),
            "{target}: refused with nothing said"
        );
    }
    let d = refused(&format!("{POOLS}scene K {{\n  spawn Mortal() in K\n}}"));
    starts(
        &d,
        "D-TYPE-MISMATCH [K] expected a pool in spawn, found scene (K)",
    );
}

#[test]
fn a_spawn_statement_with_else_into_a_non_pool_is_a_mismatch() {
    let d = refused(&format!(
        "{POOLS}proc add(n: u8) {{\n  spawn Mortal() in n else {{ return }}\n}}"
    ));
    starts(
        &d,
        "D-TYPE-MISMATCH [n] expected a pool in spawn, found u8 (n)",
    );
}

#[test]
fn a_spawn_into_a_name_that_names_nothing_is_unknown() {
    let p = probe(&format!("{POOLS}scene K {{\n  spawn Mortal() in nope\n}}"));
    assert!(p.defects.is_empty(), "{:?}", p.defects);
    assert!(p.diags.is_empty(), "{:?}", p.diags);
    assert!(p.program.is_none());
    assert_eq!(p.earlier, ["D-UNKNOWN-NAME nope is not declared"]);
}

#[test]
fn a_spawn_into_a_misspelled_pool_offers_the_pool() {
    let p = probe(&format!(
        "{POOLS}scene K {{\n  spawn Mortal() in mortal\n}}"
    ));
    assert!(p.defects.is_empty(), "{:?}", p.defects);
    assert!(p.program.is_none());
    assert_eq!(
        p.earlier,
        ["D-UNKNOWN-NAME mortal is not declared; nearest: Mortal, mortals"]
    );
}

#[test]
fn a_spawn_into_a_non_pool_has_no_typed_ast() {
    untyped_until_cut_over(
        &format!("{POOLS}scene K {{\n  spawn Mortal() in x\n}}\nstart K"),
        "D-TYPE-MISMATCH expected a pool in spawn, found u8",
    );
    // D-UNKNOWN-NAME is no judge's code: shadow mode does not take it.
    let (errors, typed) = checked(&format!(
        "{POOLS}scene K {{\n  spawn Mortal() in nope\n}}\nstart K"
    ));
    assert!(!typed);
    assert!(errors.is_empty(), "{errors:?}");
}

// XTI68Q: a kill of a value that is no actor.

#[test]
fn a_kill_of_a_number_is_a_mismatch() {
    let d = refused("scene K {\n  kill 5\n}");
    starts(
        &d,
        "D-TYPE-MISMATCH [5] expected an actor in kill, found u8 (5)",
    );
    assert!(d.contains("kill an actor here; 5 is no actor"), "{d}");
}

#[test]
fn a_kill_of_a_name_that_is_no_actor_is_a_mismatch() {
    let d = refused("scene K {\n  kill ok\n}");
    starts(
        &d,
        "D-TYPE-MISMATCH [ok] expected an actor in kill, found bool (ok)",
    );
}

#[test]
fn a_kill_of_a_pool_is_a_mismatch() {
    let d = refused(&format!("{POOLS}scene K {{\n  kill ms\n}}"));
    starts(
        &d,
        "D-TYPE-MISMATCH [ms] expected an actor in kill, found pool Caller (ms)",
    );
}

#[test]
fn a_kill_of_a_number_has_no_typed_ast() {
    untyped_until_cut_over(
        "scene K {\n  kill x\n}\nstart K",
        "D-TYPE-MISMATCH expected an actor in kill, found u8",
    );
}

// 8OYIzo: an index of a value that is no array, ring or pool.

#[test]
fn an_index_of_a_number_is_a_mismatch() {
    let d = refused("scene K {\n  let k: u8 = 2\n  let a = k[1]\n}");
    starts(
        &d,
        "D-TYPE-MISMATCH [k] expected an array in an index, found u8 (k)",
    );
    assert!(
        d.contains("index an array, a ring or a pool; k is a u8"),
        "{d}"
    );
}

#[test]
fn an_index_of_a_number_as_a_place_is_a_mismatch() {
    let d = refused("scene K {\n  var k: u8 = 2\n  k[1] = 3\n}");
    starts(
        &d,
        "D-TYPE-MISMATCH [k] expected an array in an index, found u8 (k)",
    );
}

#[test]
fn an_index_of_a_field_that_is_no_array_is_a_mismatch() {
    let d = refused(&format!(
        "{POOLS}scene K {{\n  for m in mortals {{\n    x = m.id[0]\n  }}\n}}"
    ));
    starts(
        &d,
        "D-TYPE-MISMATCH [m.id] expected an array in an index, found u8 (m.id)",
    );
}

#[test]
fn an_index_of_an_actor_is_a_mismatch() {
    let d = refused(&format!(
        "{POOLS}scene K {{\n  for m in mortals {{\n    let b = m[0]\n  }}\n}}"
    ));
    starts(
        &d,
        "D-TYPE-MISMATCH [m] expected an array in an index, found Mortal (m)",
    );
}

#[test]
fn an_index_of_a_number_has_no_typed_ast() {
    untyped_until_cut_over(
        "scene K {\n  x = x[1]\n}\nstart K",
        "D-TYPE-MISMATCH expected an array in an index, found u8",
    );
}
