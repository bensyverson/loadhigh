//! Review rv260's probes of commit f96e31c4, the audit's suggestions for
//! names, patterns, syntax and targets (leaf 2OtNqN): each runs `ldh fix
//! --all` with every code on, as a user would, and asserts that no applied
//! suggestion changes what the game does beyond its row's stated edit.

use ldh_fix::FixOptions;

use crate::support::{after, all, file, fix_one};

/// The diagnostics of the game `files` as `ldh check` reports them, as
/// `code message` lines.
fn shown(files: &[(&str, &str)]) -> Vec<String> {
    let sources: Vec<_> = files.iter().map(|(n, t)| file(n, t)).collect();
    ldh_interp::check_game(&sources, &ldh_check::CheckOptions::default())
        .expect("the target settles")
        .diagnostics
        .iter()
        .map(|d| format!("{} {}", d.code.name(), d.message))
        .collect()
}

/// Each file of the game `files` after `ldh fix --all`, every code on.
fn fixed_all(files: &[(&str, &str)]) -> Vec<String> {
    let sources: Vec<_> = files.iter().map(|(n, t)| file(n, t)).collect();
    let r = ldh_fix::fix(&sources, &all()).expect("the target settles");
    files.iter().map(|(n, _)| after(&r, n).to_owned()).collect()
}

fn hero(body: &str) -> String {
    format!(
        "actor Hero 8x8 {{\n  cpu: u8 = 0\n  n: u8 = 0\n  loop {{\n{body}    wait 1\n  }}\n}}\nscene Main {{\n  spawn Hero()\n  loop {{ wait 1 }}\n}}\n"
    )
}

// ---- F1: the nearest name lands on a use whose `use` fix was dropped ----

#[test]
#[ignore = "red probe: rv260 F1"]
fn rv260_f1_a_second_naming_of_a_missing_use_keeps_its_name() {
    // b.ldh names scx twice without the `use` that a.ldh has. The first
    // naming carries the `use` fix; one_fix_per_use drops it from the
    // second, and nearest_suggestions then gives that one `scz`, so
    // `--all` writes the register at one place and the var at the other,
    // and the game checks clean.
    let a = "use std.hw.gb.reg { scx }\nproc p() {\n  scx = 1\n}\n";
    let b = "var scz: u8 = 0\nproc q() {\n  scx = 2\n  scx = 3\n}\nscene Main {\n  p()\n  q()\n  wait 1\n}\n";
    let files = [("a.ldh", a), ("b.ldh", b)];
    let out = fixed_all(&files);
    assert!(
        !out[1].contains("scz = 3"),
        "--all rewrote a register write as a var write:\n{}\nreported before: {:?}",
        out[1],
        shown(&files)
    );
}

// ---- probes of the renames -------------------------------------------------

#[test]
fn rv260_a_shadow_rename_reaches_a_text_hole() {
    let src = hero("    let cpu = 3\n    text \"{cpu}\" at (1, 1)\n    n = cpu\n");
    let out = fix_one(&src, &all());
    let fixed = after(&out, "a.ldh");
    // Either no rename, or a rename that reaches the hole too: a hole left
    // at `cpu` would read the field.
    assert!(
        fixed == src || (fixed.contains("{cpu2}") && fixed.contains("n = cpu2")),
        "{fixed}"
    );
}

#[test]
fn rv260_a_shadow_rename_keeps_a_label_and_a_member() {
    let src = format!(
        "record P {{ cpu: u8 }}\n{}",
        hero("    let cpu = 3\n    let p = P(cpu: cpu)\n    n = p.cpu + self.cpu\n")
    );
    let fixed = after(&fix_one(&src, &all()), "a.ldh").to_owned();
    assert_eq!(
        fixed,
        format!(
            "record P {{ cpu: u8 }}\n{}",
            hero("    let cpu2 = 3\n    let p = P(cpu: cpu2)\n    n = p.cpu + self.cpu\n")
        )
    );
}

#[test]
fn rv260_nested_shadows_both_renamed_keep_their_uses() {
    // Both locals hide something and both take `cpu2`: the inner still
    // hides the outer, so each use names what it named.
    let src = hero(
        "    let cpu = 3\n    if n == 0 {\n      let cpu = 4\n      n = cpu\n    }\n    n = n + cpu\n",
    );
    let fixed = after(&fix_one(&src, &all()), "a.ldh").to_owned();
    let renamed = hero(
        "    let cpu2 = 3\n    if n == 0 {\n      let cpu2 = 4\n      n = cpu2\n    }\n    n = n + cpu2\n",
    );
    // Seen: the outer alone is renamed, the inner keeps `cpu` and its use.
    let outer = hero(
        "    let cpu2 = 3\n    if n == 0 {\n      let cpu = 4\n      n = cpu\n    }\n    n = n + cpu2\n",
    );
    assert!(
        fixed == src || fixed == renamed || fixed == outer,
        "{fixed}"
    );
}

#[test]
fn rv260_a_reserved_field_and_its_member_reads() {
    let src = "record R { song: u8 }\nvar r: R = R(song: 1)\nvar n: u8 = 0\nscene Main {\n  n = r.song\n  wait 1\n}\n";
    // The field, its label and its member read are each reported, so the
    // rename reaches all three.
    let fixed = after(&fix_one(src, &all()), "a.ldh").to_owned();
    assert_eq!(fixed, src.replace("song", "song2"));
}

#[test]
fn rv260_a_reserved_name_across_two_files_is_renamed_in_both() {
    let a = "var song: u8 = 0\nscene Main {\n  p()\n  wait 1\n}\n";
    let b = "var song2: u8 = 0\nproc p() {\n  song = song2\n}\n";
    let out = fixed_all(&[("a.ldh", a), ("b.ldh", b)]);
    // Either both places, to a name neither file holds, or neither.
    let both = out[0].contains("var song3") && out[1].contains("song3 = song2");
    assert!(both || (out[0] == a && out[1] == b), "{out:?}");
}

#[test]
fn rv260_an_unknown_enum_member_takes_its_nearest_only_over_the_member() {
    let src = "enum Mood { calm, angry }\nvar m: Mood = .calm\nscene Main {\n  m = Mood.angy\n  wait 1\n}\n";
    let fixed = after(&fix_one(src, &all()), "a.ldh").to_owned();
    assert!(
        fixed == src || fixed == src.replace("Mood.angy", "Mood.angry"),
        "{fixed}"
    );
}

// ---- probes of D-UNWRAP-NOT-LOCAL's rebind ---------------------------------

fn watcher(body: &str) -> String {
    format!(
        "actor Ball 8x8 {{\n  wait 1\n}}\nactor P 8x8 {{\n  target: Ball? = none\n  m: px = 0\n  loop {{\n{body}    wait 1\n  }}\n}}\nscene Main {{\n  spawn P()\n  loop {{ wait 1 }}\n}}\n"
    )
}

#[test]
#[ignore = "red probe: rv260 S1"]
fn rv260_s1_a_write_through_self_is_a_write_of_the_name() {
    // unwrap_rebind.rs's doc: none where the covered region writes the
    // name. `self.target = none` writes the same field, but `stands` reads
    // `.target` as a member and the rebind goes ahead, so the read after
    // it reads the old actor instead of the cleared field.
    let src =
        watcher("    if let target {\n      self.target = none\n      m = target.pos.x\n    }\n");
    let fixed = after(&fix_one(&src, &all()), "a.ldh").to_owned();
    assert!(!fixed.contains("m = t.pos.x"), "{fixed}");
}

#[test]
fn rv260_an_unwrap_on_one_line_and_after_a_semicolon() {
    let src = "actor Ball 8x8 {\n  wait 1\n}\nactor P 8x8 {\n  target: Ball? = none\n  m: px = 0\n  loop {\n    if let target { m = target.pos.x }; m = 1\n    wait 1\n  }\n}\nscene Main {\n  spawn P()\n  loop { wait 1 }\n}\n";
    let fixed = after(&fix_one(src, &all()), "a.ldh").to_owned();
    assert!(
        fixed == src || fixed.contains("if let t = target { m = t.pos.x }; m = 1"),
        "{fixed}"
    );
}

// ---- probes of D-OPTIONAL-UNCHECKED's else { return } ----------------------

#[test]
#[ignore = "red probe: rv260 F3"]
fn rv260_f3_else_return_lands_on_the_binding_the_access_reads() {
    // The access `n = b.vx` reads the outer binding; the inner `let b` in
    // the `if` is later in the text, so spawn_else picks it, though it is
    // out of scope at the access. The edit removes no error and adds none,
    // so `--all` makes it: the `if` now leaves the scene's body when its
    // spawn fails, and the outer binding's error stays.
    let src = "actor Ball 8x8 {\n  vx: u8 = 0\n  wait 1\n}\npool balls: Ball[1]\nvar n: u8 = 0\nscene Main {\n  let b = spawn Ball() in balls\n  if n == 0 {\n    let b = spawn Ball() in balls\n  }\n  n = b.vx\n  wait 1\n}\n";
    let before = shown(&[("a.ldh", src)]);
    let fixed = after(&fix_one(src, &all()), "a.ldh").to_owned();
    assert!(
        !fixed.contains("in balls else { return }\n  }"),
        "else {{ return }} went on the inner binding:\n{fixed}\nbefore {before:?}\nleft {:?}",
        shown(&[("a.ldh", &fixed)])
    );
}

// ---- probes of the voices merge and D-VAR-NOT-STARTED's move ---------------

#[test]
fn rv260_three_voices_lines_under_all() {
    let src =
        "scene Stage {\n  voices pulse1\n  voices wave\n  voices noise\n  wait 1\n}\nstart Stage\n";
    let fixed = after(&fix_one(src, &all()), "a.ldh").to_owned();
    let left = shown(&[("a.ldh", &fixed)]);
    // Whatever is applied, no voice of the three may be dropped.
    for v in ["pulse1", "wave", "noise"] {
        assert!(fixed.contains(v), "{v} dropped:\n{fixed}\nleft {left:?}");
    }
}

#[test]
fn rv260_a_var_moved_above_its_reader_with_crlf_and_comments() {
    let src = "// x\r\nvar x: u8 = later + 1\r\n// later's note\r\nvar later: u8 = 2 // two\r\nscene Main {\r\n  x = later\r\n  wait 1\r\n}\r\n";
    let fixed = after(&fix_one(src, &all()), "a.ldh").to_owned();
    assert_eq!(
        fixed,
        "// later's note\r\nvar later: u8 = 2 // two\r\n// x\r\nvar x: u8 = later + 1\r\nscene Main {\r\n  x = later\r\n  wait 1\r\n}\r\n"
    );
}

#[test]
fn rv260_two_readers_of_one_later_var_move_it_once() {
    let src = "var x: u8 = later + 1\nvar y: u8 = later + 2\nvar later: u8 = 2\nscene Main {\n  x = y\n  wait 1\n}\n";
    let fixed = after(&fix_one(src, &all()), "a.ldh").to_owned();
    assert_eq!(
        fixed.matches("var later").count(),
        1,
        "later moved twice or lost:\n{fixed}"
    );
    assert!(shown(&[("a.ldh", &fixed)]).is_empty(), "{fixed}");
}

#[test]
fn rv260_plain_fix_applies_none_of_these() {
    // Every one of the commit's new edits is a suggestion: plain `ldh fix`
    // leaves each game as written.
    let games = [
        hero("    let cpu = 3\n    n = cpu\n"),
        "var x: u8 = later + 1\nvar later: u8 = 2\nscene Main {\n  x = later\n  wait 1\n}\n"
            .to_owned(),
        "game G { target: dgm, edition: 2 }\nscene Main { wait 1 }\n".to_owned(),
        "var n: u8 = 0\nfunc p() {\n  n = 1\n}\nscene Main {\n  p()\n  wait 1\n}\n".to_owned(),
        "var song: u8 = 0\nscene Main {\n  song = 1\n  wait 1\n}\n".to_owned(),
    ];
    for g in games {
        let r = fix_one(&g, &FixOptions::default());
        assert!(r.applied.is_empty(), "{g}\napplied {:?}", r.applied);
    }
}
