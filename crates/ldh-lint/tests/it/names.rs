//! The lints on names: L-VAR-NEVER-MUTATED, L-UNUSED and L-NONE-TEST.

use crate::support::{GAME, fixed, lint, one, silent, with_code};

fn scene(body: &str) -> String {
    format!("{GAME}scene S {{\n{body}  wait 1\n}}\nstart S\n")
}

// ---- L-VAR-NEVER-MUTATED --------------------------------------------------

#[test]
fn a_var_never_written_after_its_initializer_is_a_let() {
    let src = scene("  var x: u8 = 3\n  text \"{x}\" at (1, 1)\n");
    let d = one(&src, "L-VAR-NEVER-MUTATED");
    assert_eq!(d.message, "var x is never written after its initializer");
    assert_eq!(
        d.remedy.as_deref(),
        Some("declare it with let (ldh fix rewrites it)")
    );
    assert_eq!(d.item.as_deref(), Some("scene S"));
    assert_eq!((d.primary.line, d.primary.col), (3, 3));
    let after = fixed(&src, &d);
    assert!(after.contains("  let x: u8 = 3\n"), "{after}");
    silent(&after, "L-VAR-NEVER-MUTATED");
}

#[test]
fn a_var_written_assigned_or_passed_inout_is_not_flagged() {
    silent(
        &scene("  var x: u8 = 3\n  x += 1\n  text \"{x}\" at (1, 1)\n"),
        "L-VAR-NEVER-MUTATED",
    );
    let inout = format!(
        "{GAME}proc bump(inout n: u8) {{\n  n += 1\n}}\nscene S {{\n  var x: u8 = 3\n  bump(&x)\n  text \"{{x}}\" at (1, 1)\n  wait 1\n}}\nstart S\n"
    );
    silent(&inout, "L-VAR-NEVER-MUTATED");
}

#[test]
fn a_var_written_in_a_nested_block_or_a_handler_body_counts() {
    let src = format!(
        "{GAME}actor A 8x8 {{\n  every frame {{\n    var n: u8 = 0\n    if held.a {{\n      n = 2\n    }}\n    pos.x += n as px\n  }}\n}}\nscene S {{\n  spawn A()\n  wait 1\n}}\nstart S\n"
    );
    silent(&src, "L-VAR-NEVER-MUTATED");
    let flagged = src.replace("      n = 2\n", "      pos.y = 2\n");
    let d = one(&flagged, "L-VAR-NEVER-MUTATED");
    assert_eq!(d.item.as_deref(), Some("actor A, handler every frame"));
}

// ---- L-UNUSED -------------------------------------------------------------

fn hero(fields: &str, body: &str) -> String {
    format!(
        "{GAME}actor Hero 8x8 {{\n{fields}  every frame {{\n{body}    pos.x += 1\n  }}\n}}\nscene S {{\n  spawn Hero()\n  wait 1\n}}\nstart S\n"
    )
}

#[test]
fn a_field_never_read_is_unused() {
    let src = hero("  combo: u8 = 0\n", "");
    let d = one(&src, "L-UNUSED");
    assert_eq!(d.message, "field combo of actor Hero is never read");
    assert_eq!(d.remedy.as_deref(), Some("delete it, or use it"));
    assert_eq!(d.item.as_deref(), Some("actor Hero"));
}

#[test]
fn a_field_read_in_its_owner_or_through_a_reference_is_used() {
    silent(
        &hero("  combo: u8 = 0\n", "    if combo > 0 { pos.y = 1 }\n"),
        "L-UNUSED",
    );
    let through = format!(
        "{GAME}actor Hero 8x8 {{\n  combo: u8 = 0\n}}\nscene S {{\n  let h = spawn Hero() else {{\n    return\n  }}\n  text \"{{h.combo}}\" at (1, 1)\n  wait 1\n}}\nstart S\n"
    );
    silent(&through, "L-UNUSED");
}

#[test]
fn a_ring_field_its_methods_read_is_used() {
    // sokoban.ldh's `Level.history.push(…)`: the ring is passed inout.
    let src = format!(
        "{GAME}scene Level {{\n  history: ring<u8, 4>\n  Level.history.push(3)\n  wait 1\n}}\nstart Level\n"
    );
    silent(&src, "L-UNUSED");
}

#[test]
fn a_local_never_read_is_unused() {
    let src = scene("  let y: u8 = 2\n");
    let d = one(&src, "L-UNUSED");
    assert_eq!(d.message, "let y is never read");
    silent(
        &scene("  let y: u8 = 2\n  text \"{y}\" at (1, 1)\n"),
        "L-UNUSED",
    );
}

#[test]
fn a_top_level_let_or_sfx_never_named_is_unused() {
    let src = format!(
        "{GAME}let SPEED: u8 = 2\nsfx coin: tone C5 for 3\n{}",
        &scene("")[GAME.len()..]
    );
    let ds = with_code(&src, "L-UNUSED");
    let messages: Vec<&str> = ds.iter().map(|d| d.message.as_str()).collect();
    assert_eq!(
        messages,
        ["let SPEED is never read", "sfx coin is never read"]
    );
    let used = format!(
        "{GAME}let SPEED: u8 = 2\nsfx coin: tone C5 for 3\nscene S {{\n  play coin\n  text \"{{SPEED}}\" at (1, 1)\n  wait 1\n}}\nstart S\n"
    );
    silent(&used, "L-UNUSED");
}

/// A frame is named in its sprite's declaration and drawn by `stamp` by
/// its number (04 §7 ▸ Canvases, Revision 1860), so a stamped sprite's
/// frames are read; a sprite nothing stamps keeps the rule.
#[test]
fn the_frames_of_a_stamped_sprite_are_read_by_number() {
    let stamped = format!(
        "{GAME}canvas pad 16x16\nsprite brush 8x8 (tip, wide, tall)\nscene S {{\n  stamp(pad, brush, 1, 0, 0)\n  wait 1\n}}\nstart S\n"
    );
    silent(&stamped, "L-UNUSED");
    let held = format!(
        "{GAME}canvas pad 16x16\nsprite brush 8x8 (tip, wide)\nsprite other 8x8 (a, b)\nscene S {{\n  stamp(pad, brush, 1, 0, 0)\n  wait 1\n}}\nstart S\n"
    );
    let ds = with_code(&held, "L-UNUSED");
    let messages: Vec<&str> = ds.iter().map(|d| d.message.as_str()).collect();
    assert_eq!(messages, ["frame b of sprite other is never read"]);
}

#[test]
fn a_root_field_is_never_unused() {
    // pos, frame and the rest are the runtime's to read.
    silent(&hero("", ""), "L-UNUSED");
}

// ---- L-NONE-TEST ----------------------------------------------------------

fn tester(body: &str) -> String {
    format!(
        "{GAME}actor Ball 8x8 {{\n  vx: i8 = 0\n}}\npool balls: Ball[2]\nscene S {{\n  let b = spawn Ball() in balls\n{body}  wait 1\n}}\nstart S\n"
    )
}

#[test]
fn a_test_against_none_is_rewritten_to_if_let() {
    let src = tester("  if b != none {\n    play_none()\n  }\n")
        .replace("scene S", "proc play_none() {\n}\nscene S");
    let d = one(&src, "L-NONE-TEST");
    assert_eq!(d.message, "if b != none tests b and leaves it optional");
    assert_eq!(
        d.remedy.as_deref(),
        Some(
            "unwrap it where you test it: if let b { … }, or guard let b else { … } (ldh fix rewrites it)"
        )
    );
    let after = fixed(&src, &d);
    assert!(after.contains("  if let b {\n"), "{after}");
    silent(&after, "L-NONE-TEST");
    // none on the left reads the same.
    let flipped = src.replace("b != none", "none != b");
    assert_eq!(fixed(&flipped, &one(&flipped, "L-NONE-TEST")), after);
}

#[test]
fn an_early_exit_on_none_is_rewritten_to_guard_let() {
    let src = tester("  if b == none {\n    return\n  }\n");
    let d = one(&src, "L-NONE-TEST");
    assert_eq!(
        d.message,
        "if b == none { … } tests b and leaves it optional"
    );
    let after = fixed(&src, &d);
    assert!(
        after.contains("  guard let b else {\n    return\n  }\n"),
        "{after}"
    );
    silent(&after, "L-NONE-TEST");
}

#[test]
fn a_none_test_that_neither_branches_nor_leaves_is_not_flagged() {
    // `== none` that goes on, an else, or a chain: no one-for-one rewrite.
    silent(
        &tester("  if b == none {\n    wait 2\n  }\n"),
        "L-NONE-TEST",
    );
    silent(
        &tester("  if b == none {\n    return\n  } else {\n    wait 2\n  }\n"),
        "L-NONE-TEST",
    );
    silent(
        &tester("  if b != none && held.a {\n    wait 2\n  }\n"),
        "L-NONE-TEST",
    );
    silent(
        &tester("  let f = b != none\n  if f {\n    wait 2\n  }\n"),
        "L-NONE-TEST",
    );
}

#[test]
fn a_none_test_on_a_parameter_is_flagged_but_on_a_field_is_not() {
    let param = format!(
        "{GAME}actor Ball 8x8 {{\n}}\nproc p(b: Ball?) {{\n  if b == none {{\n    return\n  }}\n}}\n"
    );
    let after = fixed(&param, &one(&param, "L-NONE-TEST"));
    assert!(after.contains("  guard let b else {\n"), "{after}");
    // The rewritten program still checks.
    silent(&after, "L-NONE-TEST");
    let field = format!(
        "{GAME}actor Ball 8x8 {{\n  target: Ball? = none\n  every frame {{\n    if target != none {{\n      pos.x += 1\n    }}\n  }}\n}}\n"
    );
    silent(&field, "L-NONE-TEST");
}

/// `src` with each suggestion of `d` applied.
fn suggested(src: &str, d: &ldh_diag::Diagnostic) -> String {
    let mut out = src.to_owned();
    let mut edits = d.suggestions.clone();
    edits.sort_by_key(|e| std::cmp::Reverse(e.span.start));
    for e in edits {
        assert_eq!(&out[e.span.start..e.span.end], e.old);
        out.replace_range(e.span.start..e.span.end, &e.replacement);
    }
    out
}

/// Optional chaining's P13 (rulings ▸ Fifty-first round 16): a block that
/// is one write or one call through `b` is offered as that statement
/// through `?.`, a suggestion, never an automatic fix.
#[test]
fn a_block_of_one_write_through_the_name_is_offered_as_a_chain() {
    let src = tester("  if b != none {\n    b?.vx = 1\n  }\n");
    let d = one(&src, "L-NONE-TEST");
    assert!(d.fixes.is_empty(), "{d:#?}");
    let after = suggested(&src, &d);
    assert!(after.contains("\n  b?.vx = 1\n  wait 1\n"), "{after}");
    // The chain checks, and is not flagged again.
    silent(&after, "L-NONE-TEST");
    // A ring call through the name, too.
    let call = format!(
        "{GAME}actor Ball 8x8 {{\n  hist: ring<u8, 4>\n}}\npool balls: Ball[2]\nscene S {{\n  let b = spawn Ball() in balls\n  if b != none {{\n    b?.hist.push(3)\n  }}\n  wait 1\n}}\nstart S\n"
    );
    let d = one(&call, "L-NONE-TEST");
    let after = suggested(&call, &d);
    assert!(after.contains("\n  b?.hist.push(3)\n  wait 1\n"), "{after}");
    silent(&after, "L-NONE-TEST");
}

#[test]
fn a_longer_block_or_an_else_is_not_offered_as_a_chain() {
    let two = tester("  if b != none {\n    b?.vx = 1\n    b?.vx += 1\n  }\n");
    assert!(one(&two, "L-NONE-TEST").suggestions.is_empty());
    let other = tester("  if b != none {\n    b?.vx = 1\n  } else {\n    wait 2\n  }\n");
    assert!(one(&other, "L-NONE-TEST").suggestions.is_empty());
    // A write that is not through the name keeps the `if let` fix alone.
    let plain = tester("  var n: u8 = 0\n  if b != none {\n    n = 1\n  }\n  n += 1\n");
    let d = one(&plain, "L-NONE-TEST");
    assert!(d.suggestions.is_empty() && !d.fixes.is_empty(), "{d:#?}");
}

#[test]
fn the_fix_is_withheld_where_the_block_reassigns_the_name() {
    let src = format!(
        "{GAME}actor Ball 8x8 {{\n}}\npool balls: Ball[2]\nscene S {{\n  var b = spawn Ball() in balls\n  if b != none {{\n    b = none\n  }}\n  wait 1\n}}\nstart S\n"
    );
    let d = one(&src, "L-NONE-TEST");
    assert!(d.fixes.is_empty(), "{d:#?}");
    // Nothing else draws a lint here.
    assert_eq!(lint(&src).len(), 1, "{:#?}", lint(&src));
}
