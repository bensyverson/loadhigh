//! Review rv65's interpreter probes of b1ceef0 (the interpreter evaluates
//! the typed AST). Each red probe is ignored with its finding's number.

use ldh_interp::{Limit, RunError};

use crate::support::{input, parse_clean, run};

const HEAD: &str = "game T { target: dmg, edition: 1 }\n";

/// rv65 coverage gap: an accepted program reaches the tick's step budget
/// (exec.rs ▸ STEPS_PER_TICK); b1ceef0 deleted the only test that reached
/// it (its program was refused, D-EVENT-CYCLE). Green today: the test the
/// fix should adopt (pre-release if it is slow).
#[test]
#[ignore = "rv65 coverage: green, the step budget's missing test"]
fn rv65_an_accepted_nested_repeat_stops_at_the_step_budget() {
    let src = format!(
        "{HEAD}var r: u8 = 0\nscene S {{\n  repeat 65535 {{\n    repeat 65535 {{\n      r = r +% 1\n    }}\n  }}\n  loop {{ yield }}\n}}\nstart S\n"
    );
    let files = parse_clean("t.ldh", &src);
    match run(&files, &input(1, &[])) {
        Err(RunError::Limit {
            tick: 0,
            limit: Limit::StepBudget,
            ..
        }) => {}
        other => panic!("expected the step budget, got {:?}", other.map(|_| ())),
    }
}

/// rv65 F1: a field default that reads one of its own actor's root
/// `Actor` fields (`pos`, `visible`, `flip`) stops with Unsupported ("a
/// value read before it is initialized"). The kind's fields now come in
/// the typed AST's order, its own fields first and the root fields after
/// them (model.rs ▸ owner), and start_fields pushes each field as its
/// default runs (lifecycle.rs), so no root field exists yet when an own
/// default reads it. Before b1ceef0 the root fields came first: `sx` was
/// 4 (pos is zero until the arguments, 04 ▸ 3: defaults, then the
/// arguments) and `v` true.
#[test]
#[ignore = "rv65 F1: a default reading a root Actor field stops"]
fn rv65_f1_a_field_default_reads_a_root_actor_field() {
    let src = format!(
        "{HEAD}var hx: px = 0\nvar hv: bool = false\nactor B 8x8 {{\n  sx: px = pos.x + 4\n  v: bool = visible\n  f: bool = flip\n  hx = sx\n  hv = v\n  loop {{ yield }}\n}}\nscene S {{\n  spawn B(pos: (10, 20))\n  loop {{ yield }}\n}}\nstart S\n"
    );
    let files = parse_clean("t.ldh", &src);
    let r = run(&files, &input(3, &[])).unwrap_or_else(|e| panic!("{e:?}"));
    assert_eq!(r[2].vars["hx"], 4 * 256);
    assert_eq!(r[2].vars["hv"], 1);
}

/// rv65 F1, second symptom: a default that kills its own actor zeroes
/// every field after it (lifecycle.rs ▸ start_fields), and the root
/// fields now come after the kind's own, so `visible` reads false; every
/// actor starts visible (04 ▸ 3), and before b1ceef0 it read true.
#[test]
#[ignore = "rv65 F1: a killed-in-default actor's visible reads false"]
fn rv65_f1_an_actor_killed_by_its_default_is_still_visible() {
    let src = format!(
        "{HEAD}var vis: bool = false\npool zs: Z[1]\nproc zap(z: Z) -> u8 {{\n  kill z\n  return 1\n}}\nactor Z 8x8 {{\n  x: u8 = zap(self)\n  loop {{ yield }}\n}}\nscene S {{\n  let z = spawn Z in zs else {{\n    return\n  }}\n  vis = z.visible\n  loop {{ yield }}\n}}\nstart S\n"
    );
    let files = parse_clean("t.ldh", &src);
    let r = run(&files, &input(1, &[])).unwrap_or_else(|e| panic!("{e:?}"));
    assert_eq!(r[0].vars["vis"], 1);
}

/// rv65 F2: `k as arr.Index` (03 ▸ Arrays: "`arr.Index` casts, `k as
/// party.Index`, interpreter-checked") stops with Unsupported ("a cast
/// into a typed index or row (not run yet)", forms.rs ▸ cast). Before
/// b1ceef0 it ran: `i` became 1 and `r` 12.
#[test]
#[ignore = "rv65 F2: a cast into a typed index stops"]
fn rv65_f2_a_cast_into_a_typed_index_runs() {
    let src = format!(
        "{HEAD}var foes: u8[4]\nvar i: foes.Index = 0\nvar j: foes.Index = 2\nvar n: u8 = 1\nvar r: u8 = 0\nscene S {{\n  foes[j] = 7\n  i = j\n  r = foes[i]\n  i = n as foes.Index\n  foes[i] = 5\n  r = r + foes[1]\n  loop {{ yield }}\n}}\nstart S\n"
    );
    let files = parse_clean("t.ldh", &src);
    let r = run(&files, &input(1, &[])).unwrap_or_else(|e| panic!("{e:?}"));
    assert_eq!((r[0].vars["i"], r[0].vars["r"]), (1, 12));
}
