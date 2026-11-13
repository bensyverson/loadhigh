//! Review rv60's F3, F4, S3 and S4, fixed in both checkers in the same
//! words: `none` as a compound assignment's operand, a used module's name
//! read as a value, `reg.scx += 1` without its `use` reported once, and a
//! member of a type with none (`-facing == .up`) given a remedy that can be
//! followed.

use ldh_check::core_lang::debug::elaborated;

fn parses(files: &[(&str, &str)]) -> Vec<ldh_syntax::Parse> {
    let out: Vec<_> = files.iter().map(|(n, s)| ldh_syntax::check(n, s)).collect();
    for p in &out {
        assert!(p.errors().is_empty(), "{:?}\n{files:?}", p.errors());
    }
    out
}

/// Today's checker's errors, as `CODE message | remedy`.
fn today(src: &str) -> Vec<String> {
    ldh_check::check(&parses(&[("t.ldh", src)]))
        .diagnostics
        .iter()
        .filter(|d| d.code.name().starts_with("D-"))
        .map(|d| {
            format!(
                "{} {} | {}",
                d.code.name(),
                d.message,
                d.remedy.as_deref().unwrap_or("")
            )
        })
        .collect()
}

/// The elaborator's own errors, as `CODE message | remedy` (its `[text]`
/// dropped), then its defects marked `DEFECT`.
fn core(src: &str) -> Vec<String> {
    let p = elaborated(&parses(&[("t.ldh", src)]));
    p.diags
        .iter()
        .map(|d| match d.split_once(" [") {
            Some((code, rest)) => {
                let rest = rest.split_once("] ").map_or(rest, |(_, r)| r);
                format!("{code} {rest}")
            }
            None => d.clone(),
        })
        .chain(p.defects.iter().map(|d| format!("DEFECT {d}")))
        .collect()
}

/// Both checkers give exactly `want`, once.
#[track_caller]
fn both(src: &str, want: &str) {
    assert_eq!(today(src), [want], "today:\n{src}");
    assert_eq!(core(src), [want], "elaborator:\n{src}");
}

// ---- F3: `none` as a compound assignment's operand ----------------------

fn compound(decl: &str, stmt: &str) -> String {
    format!("{decl}\nproc q() {{\n  {stmt}\n}}\n")
}

#[test]
fn none_added_to_an_integer_is_refused() {
    for op in ["+=", "-=", "|=", "&=", "^=", "+%=", "*%=", "%="] {
        both(
            &compound("var x: u8 = 0", &format!("x {op} none")),
            &format!(
                "D-TYPE-MISMATCH expected u8 in operand of {op}, found none (none) \
                 | write a value of u8, or change the declaration"
            ),
        );
    }
}

#[test]
fn none_added_to_a_vector_is_refused() {
    both(
        &compound("var p: v2 = (0, 0)", "p += none"),
        "D-TYPE-MISMATCH expected v2 in operand of +=, found none (none) \
         | write a value of v2, or change the declaration",
    );
    both(
        &compound("var v: vel2 = (0, 0)", "v -= none"),
        "D-TYPE-MISMATCH expected vel2 in operand of -=, found none (none) \
         | write a value of vel2, or change the declaration",
    );
}

#[test]
fn none_scaling_a_vector_is_refused_as_its_component() {
    both(
        &compound("var p: v2 = (0, 0)", "p *= none"),
        "D-TYPE-MISMATCH expected px in operand of *=, found none (none) \
         | write a value of px, or change the declaration",
    );
}

#[test]
fn none_as_a_shift_count_is_refused() {
    // The remedy was 08's "convert it (as), or change the declaration"
    // until review rv63 F6: no `as` turns none into a count, so it is the
    // plain shift's (`n << none`) followable remedy now.
    both(
        &compound("var x: u8 = 0", "x <<= none"),
        "D-TYPE-MISMATCH expected an unsigned integer in count of <<=, found none (none) \
         | write an unsigned integer here; none is no number",
    );
}

#[test]
fn none_into_an_optional_place_by_compound_is_not_this_rule() {
    // An optional place takes no arithmetic at all; whatever refuses it,
    // it is not "found none".
    let src = "actor A 8x8 {\n  hp: u8 = 1\n}\nvar o: A? = none\nproc q() {\n  o += none\n}\n";
    assert!(
        today(src).iter().all(|d| !d.contains("found none")),
        "{:?}",
        today(src)
    );
}

// ---- F4: a used module's name as a value --------------------------------

const REG_AS_VALUE: &str = "D-TYPE-AS-VALUE reg is the module std.hw.gb.reg, not a value \
                            | write one of its members, reg.div";

#[test]
fn a_used_module_read_as_a_value_is_refused() {
    for src in [
        "use std.hw.gb.reg\nvar k: u8 = 0\nproc p() {\n  k = reg\n}\n",
        "use std.hw.gb.reg\nproc q(x: u8) { }\nproc p() {\n  q(reg)\n}\n",
        "use std.hw.gb.reg\nproc p() {\n  let r = reg\n}\n",
        "use std.hw.gb.reg\nproc p() {\n  if reg == 1 { }\n}\n",
    ] {
        both(src, REG_AS_VALUE);
    }
}

#[test]
fn another_module_names_its_own_first_value() {
    both(
        "use std.sound\nvar k: u8 = 0\nproc p() {\n  k = sound\n}\n",
        "D-TYPE-AS-VALUE sound is the module std.sound, not a value \
         | write one of its members, sound.P1",
    );
}

#[test]
fn a_used_module_written_as_a_place_is_refused() {
    both(
        "use std.hw.gb.reg\nproc p() {\n  reg = 1\n}\n",
        REG_AS_VALUE,
    );
}

#[test]
fn a_module_member_is_still_a_value() {
    assert_eq!(
        today("use std.hw.gb.reg\nvar k: u8 = 0\nproc p() {\n  k = reg.scx\n}\n"),
        Vec::<String>::new()
    );
}

// ---- S4: a member of a type that has none -------------------------------

#[test]
fn a_member_of_a_vector_has_a_remedy_that_can_be_followed() {
    both(
        "var facing: Dir = .up\nproc p() {\n  if -facing == .up { }\n}\n",
        "D-UNKNOWN-NAME v2.up is not declared \
         | v2 has no members: write a value of v2 in place of .up",
    );
}

#[test]
fn a_member_of_an_integer_has_the_same_remedy() {
    both(
        "proc p() {\n  let x: u8 = .up\n}\n",
        "D-UNKNOWN-NAME u8.up is not declared \
         | u8 has no members: write a value of u8 in place of .up",
    );
}

#[test]
fn the_followed_remedy_checks() {
    // In place of `.up`, a value of v2.
    let src = "var facing: Dir = .up\nproc p() {\n  if -facing == (0, -1) { }\n}\n";
    assert_eq!(today(src), Vec::<String>::new());
    assert_eq!(core(src), Vec::<String>::new());
}

// ---- S3: `reg.scx += 1` without its use, reported once -------------------

/// The resolver's diagnostics, before `ldh_check::check`'s dedup could hide
/// a second report (project/gotchas.md).
fn earlier(src: &str) -> Vec<String> {
    elaborated(&parses(&[("t.ldh", src)])).earlier
}

#[test]
fn a_compound_write_to_a_register_without_its_use_is_one_unknown_name() {
    for (stmt, want) in [
        ("reg.scx += 1", 1),
        ("reg.scx = 1", 1),
        ("reg.scx = reg.scy", 2),
    ] {
        let src = format!("proc p() {{\n  {stmt}\n}}\n");
        let e = earlier(&src);
        let unknown = e.iter().filter(|d| d.starts_with("D-UNKNOWN-NAME")).count();
        assert_eq!(unknown, want, "{stmt}: {e:?}");
        // The read of the place, which spans `reg.scx`, is the same
        // unknown name, never a name the resolver forgot.
        let defects = elaborated(&parses(&[("t.ldh", &src)])).defects;
        assert!(defects.is_empty(), "{stmt}: {defects:?}");
    }
}
