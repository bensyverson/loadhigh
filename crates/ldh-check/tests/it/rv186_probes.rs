//! Review rv186's probes of 58d7c55f (D-DEFAULT-NEEDS-TRAIL): defaults
//! the checker accepts whose run the interpreter stops as Unsupported.

use super::rv101_probes::diags_files;

fn errors(src: &str) -> Vec<String> {
    diags_files(&[("t.ldh", src)])
        .iter()
        .filter(|d| d.severity == ldh_diag::Severity::Error)
        .map(|d| d.code.name().to_owned())
        .collect()
}

/// F3: a `suspend` reached from a field default. The interpreter stops
/// the run there ("`suspend` outside a trail", ldh-interp control.rs ▸
/// suspend_stmt) and `ldh build` panics in ldh-gb lifecycle.rs (index
/// out of bounds); the checker accepts it.
#[test]
#[ignore = "red probe: review rv186 F3"]
fn rv186_f3_a_suspend_a_default_reaches_is_refused() {
    let src = "game T { target: dmg, edition: 1 }\nvar n: u8 = 0\nvar a: u8 = 0\nproc frz() -> u8 {\n  suspend others { a = n }\n  return 3\n}\nactor K 8x8 {\n  x: u8 = frz()\n  loop {\n    n += 1\n    yield\n  }\n}\nscene S {\n  spawn K\n  loop { yield }\n}\nstart S\n";
    assert_ne!(errors(src), Vec::<String>::new());
}

/// F4: a record default that goes to a scene, constructed in a spawn's
/// argument. The module doc says a record's default constructed in a
/// statement runs on that statement's trail, but a spawn's arguments are
/// evaluated where a stop is Unsupported (ldh-interp lifecycle.rs ▸
/// spawn_in: `map_err(Fault::outside_trail)`), and the interpreter stops
/// the run; the checker accepts it.
#[test]
#[ignore = "red probe: review rv186 F4"]
fn rv186_f4_a_goto_in_a_spawn_arguments_record_default_is_refused() {
    let src = "game T { target: dmg, edition: 1 }\nscene S {\n  spawn K(q: Q())\n  loop { yield }\n}\nscene B {\n  loop { yield }\n}\nstart S\nvar go: bool = true\nproc leave() -> u8 {\n  if go {\n    goto B\n  }\n  return 1\n}\nrecord Q { b: u8 = leave() }\nactor K 8x8 {\n  q: Q = Q(b: 1)\n  loop { yield }\n}\n";
    assert_ne!(errors(src), Vec::<String>::new());
}

/// Control: the same record constructed in a `let` runs on the trail
/// (question 352) and stays clean.
#[test]
fn rv186_control_a_goto_in_a_let_record_default_is_clean() {
    let src = "game T { target: dmg, edition: 1 }\nscene S {\n  let q = Q()\n  loop { yield }\n}\nscene B {\n  loop { yield }\n}\nstart S\nvar go: bool = true\nproc leave() -> u8 {\n  if go {\n    goto B\n  }\n  return 1\n}\nrecord Q { b: u8 = leave() }\n";
    assert_eq!(errors(src), Vec::<String>::new());
}
