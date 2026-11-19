//! Review rv151's probes of commit 10ffeff2's camera rule (local_args.rs
//! ▸ beyond: `camera` passed by value to a callee that writes it is
//! D-EXCLUSIVITY): the valid programs it must not refuse, and the invalid
//! ones it must reach.

fn diags(src: &str) -> Vec<(String, u32, u32, String)> {
    let parse = ldh_syntax::check("t.ldh", src);
    assert!(parse.errors().is_empty(), "{:?}\n{src}", parse.errors());
    ldh_check::check(&[parse])
        .diagnostics
        .into_iter()
        .map(|d| {
            let (l, c) = (d.primary.line, d.primary.col);
            (d.code.name().to_owned(), l, c, d.message)
        })
        .collect()
}

#[track_caller]
fn exclusive_at(src: &str, line: u32) {
    let got = diags(src);
    assert!(
        got.iter()
            .any(|(c, l, _, _)| c == "D-EXCLUSIVITY" && *l == line),
        "want D-EXCLUSIVITY on line {line}\ngot {got:#?}\n{src}"
    );
}

#[track_caller]
fn clean(src: &str) {
    let got = diags(src);
    assert!(got.is_empty(), "want nothing, got {got:#?}\n{src}");
}

#[test]
fn rv151_a_fn_reading_the_camera_by_value_is_accepted() {
    clean(
        "var seen: px = 0\nfn off(v: v2) -> px {\n  return v.x\n}\nproc q() {\n  seen = off(camera)\n}\n",
    );
}

#[test]
fn rv151_a_local_copy_of_the_camera_passed_to_a_writer_is_accepted() {
    clean(
        "var seen: px = 0\nproc shift(v: v2) {\n  camera.x = 50\n  seen = v.x\n}\nproc q() {\n  let c = camera\n  shift(c)\n}\n",
    );
}

#[test]
fn rv151_lending_the_camera_to_a_callee_that_writes_only_its_parameter_is_accepted() {
    // The mutant "every `&camera` is passed beside a write" refuses this.
    clean("proc nudge(inout v: v2) {\n  v.x = 2\n}\nproc q() {\n  nudge(&camera)\n}\n");
}

#[test]
fn rv151_a_camera_write_two_calls_down_is_refused() {
    exclusive_at(
        "var seen: px = 0\nproc w() {\n  camera.x = 1\n}\nproc shift(v: v2) {\n  w()\n  seen = v.x\n}\nproc q() {\n  shift(camera)\n}\n",
        10,
    );
}

#[test]
fn rv151_a_whole_camera_assignment_in_the_callee_is_refused() {
    exclusive_at(
        "var seen: px = 0\nproc shift(v: v2) {\n  camera = (3, 4)\n  seen = v.y\n}\nproc q() {\n  shift(camera)\n}\n",
        7,
    );
}

#[test]
fn rv151_a_compound_camera_write_in_the_callee_is_refused() {
    exclusive_at(
        "var seen: px = 0\nproc shift(v: v2) {\n  camera += (1, 0)\n  seen = v.x\n}\nproc q() {\n  shift(camera)\n}\n",
        7,
    );
}

#[test]
fn rv151_the_camera_lent_and_passed_beside_itself_is_refused() {
    exclusive_at(
        "var seen: px = 0\nproc two(inout a: v2, b: v2) {\n  a.x = 9\n  seen = b.x\n}\nproc q() {\n  two(&camera, camera)\n}\n",
        7,
    );
}

/// SUSPECTED S1 (latent): a handler the callee's `emit` enters writes the
/// place passed by value, and the call checks clean, for a `var` as for
/// the camera. The ROM refuses `emit` in a proc today, so nothing builds
/// that diverges; once it does, the interpreter's copy and the ROM's
/// address would disagree (ldh-oracle's rv151_probes.rs ▸
/// rv151_an_emit_in_the_callee_writes_a_by_value_argument).
#[test]
#[ignore = "rv151 S1: a write by a handler the callee emits to is not the callee's write for by-value exclusivity"]
fn rv151_a_handler_the_callee_emits_to_writing_the_camera_is_refused() {
    exclusive_at(
        "event Bump\nvar seen: px = 0\nproc look(v: v2) {\n  emit Bump\n  seen = v.x\n}\nscene S {\n  on Bump {\n    camera.x = 9\n  }\n  every frame {\n    look(camera)\n  }\n}\nstart S\n",
        12,
    );
}

/// Not refused: a task call is outside by-value exclusivity, for a `var`
/// too, and the ROM copies a task's arguments into its frame, so the two
/// agree (ldh-oracle's rv151_probes.rs ▸
/// rv151_the_camera_passed_by_value_to_a_task_that_writes_it).
#[test]
fn rv151_the_camera_passed_to_a_task_that_writes_it_is_accepted() {
    clean(
        "var seen: px = 0\ntask t(v: v2) {\n  camera.x = 5\n  wait 1\n  seen = v.x\n}\nscene S {\n  await t(camera)\n}\nstart S\n",
    );
}
