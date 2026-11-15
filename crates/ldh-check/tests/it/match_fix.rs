//! D-MATCH-NOT-EXHAUSTIVE's fix (rulings ▸ Seventy-third round 16,
//! question 361 (a)): `ldh fix` inserts one arm per missing member before
//! the `match`'s closing brace, `.Run => { }`, indented as the arms are; a
//! union's payload variant takes `_` for each field. Applied, the program
//! checks clean.

use ldh_diag::Diagnostic;

fn diags(src: &str) -> Vec<Diagnostic> {
    let p = ldh_syntax::check("t.ldh", src);
    assert!(p.errors().is_empty(), "{src}\n{:?}", p.errors());
    ldh_check::check(&[p]).diagnostics
}

/// `src` with every fix of its diagnostics applied.
fn fixed(src: &str) -> String {
    let ds = diags(src);
    let d = ds
        .iter()
        .find(|d| d.code.name() == "D-MATCH-NOT-EXHAUSTIVE")
        .unwrap_or_else(|| panic!("no D-MATCH-NOT-EXHAUSTIVE: {ds:#?}\n{src}"));
    assert_eq!(d.fixes.len(), 1, "{d:#?}");
    let e = &d.fixes[0];
    let mut out = src.to_owned();
    out.replace_range(e.span.start..e.span.end, &e.replacement);
    out
}

#[track_caller]
fn fixes_to(src: &str, want: &str) {
    let got = fixed(src);
    assert_eq!(got, want);
    let after: Vec<String> = diags(&got)
        .iter()
        .map(|d| format!("{} {}", d.code.name(), d.message))
        .collect();
    assert!(after.is_empty(), "{after:#?}\n{got}");
}

const MOOD: &str = "enum Mood { calm, angry, sad }\nvar m: Mood = .calm\nvar g: u8 = 0\n";

#[test]
fn the_missing_members_are_added_as_empty_arms() {
    fixes_to(
        &format!("{MOOD}proc p() {{\n  match m {{\n    .calm => {{ g = 1 }}\n  }}\n}}\n"),
        &format!(
            "{MOOD}proc p() {{\n  match m {{\n    .calm => {{ g = 1 }}\n    .angry => {{ }}\n    .sad => {{ }}\n  }}\n}}\n"
        ),
    );
}

#[test]
fn a_union_variant_with_a_payload_takes_a_wildcard_per_field() {
    let head = "union Act { Move(dx: i8, dy: i8), Heal(n: u8), Wait }\nvar a: Act = .Wait\n";
    fixes_to(
        &format!("{head}proc p() {{\n  match a {{\n    .Wait => {{ }}\n  }}\n}}\n"),
        &format!(
            "{head}proc p() {{\n  match a {{\n    .Wait => {{ }}\n    .Move(_, _) => {{ }}\n    .Heal(_) => {{ }}\n  }}\n}}\n"
        ),
    );
}

#[test]
fn a_tables_rows_are_added_by_name() {
    let head = "record Foe { hp: u8 }\ntable foes: Foe (hp) {\n  SLIME: 1\n  GHOST: 2\n}\nvar f: foes.Row = .SLIME\n";
    fixes_to(
        &format!("{head}proc p() {{\n  match f {{\n    .SLIME => {{ }}\n  }}\n}}\n"),
        &format!(
            "{head}proc p() {{\n  match f {{\n    .SLIME => {{ }}\n    .GHOST => {{ }}\n  }}\n}}\n"
        ),
    );
}

#[test]
fn a_guarded_arm_covers_nothing_so_its_member_is_added() {
    fixes_to(
        &format!(
            "{MOOD}proc p() {{\n  match m {{\n    .calm => {{ }}\n    .angry if g == 0 => {{ }}\n    .sad => {{ }}\n  }}\n}}\n"
        ),
        &format!(
            "{MOOD}proc p() {{\n  match m {{\n    .calm => {{ }}\n    .angry if g == 0 => {{ }}\n    .sad => {{ }}\n    .angry => {{ }}\n  }}\n}}\n"
        ),
    );
}

#[test]
fn a_match_on_one_line_gets_its_arms_on_lines_of_their_own() {
    fixes_to(
        &format!(
            "{MOOD}proc p() {{\n  match m {{ .calm => {{ g = 1 }}, .sad => {{ g = 2 }} }}\n}}\n"
        ),
        &format!(
            "{MOOD}proc p() {{\n  match m {{ .calm => {{ g = 1 }}, .sad => {{ g = 2 }}\n    .angry => {{ }}\n  }}\n}}\n"
        ),
    );
}

#[test]
fn a_match_with_no_arms_indents_them_one_step_in() {
    fixes_to(
        &format!("{MOOD}proc p() {{\n  match m {{\n  }}\n}}\n"),
        &format!(
            "{MOOD}proc p() {{\n  match m {{\n    .calm => {{ }}\n    .angry => {{ }}\n    .sad => {{ }}\n  }}\n}}\n"
        ),
    );
}

#[test]
fn arms_in_a_scene_script_are_indented_as_written() {
    // A tab-free deeper body: the arms' own indentation is copied.
    fixes_to(
        &format!(
            "{MOOD}scene S {{\n  every frame {{\n      match m {{\n          .calm => {{ }}\n          .angry => {{ }}\n      }}\n  }}\n}}\n"
        ),
        &format!(
            "{MOOD}scene S {{\n  every frame {{\n      match m {{\n          .calm => {{ }}\n          .angry => {{ }}\n          .sad => {{ }}\n      }}\n  }}\n}}\n"
        ),
    );
}
