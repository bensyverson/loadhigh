//! L-SHADOWS-FRAME (rulings ▸ Forty-second round 4, open question 134):
//! inside an actor, a local, a field, a built-in or a top-level declaration
//! is found before a frame or animation of the actor's sprite of the same
//! name, and the checker says so once per actor and name, at the first bare
//! use that resolves to the declaration. Where the expected type is an enum
//! with a member of the name, D-BARE-MEMBER stands instead.

use ldh_diag::{Diagnostic, Severity};

fn checked(src: &str) -> Vec<Diagnostic> {
    let parse = ldh_syntax::check("t.ldh", src);
    assert!(parse.errors().is_empty(), "{src}\n{:?}", parse.errors());
    let parses = [parse];
    ldh_check::check(&parses).diagnostics
}

fn all(src: &str) -> Vec<String> {
    checked(src)
        .iter()
        .map(|d| {
            format!(
                "{}: {} | {} :{}:{}",
                d.code.name(),
                d.message,
                d.remedy.as_deref().unwrap_or(""),
                d.primary.line,
                d.primary.col
            )
        })
        .collect()
}

fn lints(src: &str) -> Vec<String> {
    all(src)
        .into_iter()
        .filter(|d| d.starts_with("L-SHADOWS-FRAME"))
        .collect()
}

const HEAD: &str = "game Drawing { target: dmg, edition: 1 }\nsprite hero 8x8 (stand, walk1) {\n  walk: [stand, walk1] every 8\n}\n";

#[test]
fn a_field_named_like_a_frame_is_named_once_at_its_first_bare_use() {
    let src = format!(
        "{HEAD}actor Hero 8x8 sprite hero {{\n  stand: bool = false\n  every frame {{\n    stand = true\n    let s: bool = stand\n  }}\n}}\n"
    );
    assert_eq!(
        lints(&src),
        vec![
            "L-SHADOWS-FRAME: stand in actor Hero names its field, which hides frame stand of sprite hero | rename one of the two, or write the frame as hero.stand :8:5"
        ]
    );
    let d = checked(&src);
    assert!(d.iter().all(|d| d.severity == Severity::Lint), "{d:?}");
}

#[test]
fn a_local_a_top_level_declaration_and_an_animation_are_named() {
    let src = format!(
        "{HEAD}var walk1: u8 = 0\nactor Hero 8x8 sprite hero {{\n  every frame {{\n    let stand: u8 = walk1\n    let n: u8 = stand\n    let walk: u8 = 2\n    walk1 = walk + n\n  }}\n}}\n"
    );
    let got = lints(&src);
    assert_eq!(got.len(), 3, "{got:#?}");
    assert!(
        got[0]
            .contains("walk1 in actor Hero names a top-level declaration, which hides frame walk1"),
        "{got:#?}"
    );
    assert!(
        got[1].contains("stand in actor Hero names a local, which hides frame stand"),
        "{got:#?}"
    );
    assert!(
        got[2].contains("walk in actor Hero names a local, which hides animation walk"),
        "{got:#?}"
    );
}

#[test]
fn each_actor_is_told_once() {
    let src = format!(
        "{HEAD}actor Hero 8x8 sprite hero {{\n  stand: u8 = 0\n  every frame {{ stand += 1 }}\n  on press a {{ stand = 0 }}\n}}\nactor Twin 8x8 sprite hero {{\n  stand: u8 = 0\n  every frame {{ stand += 1 }}\n}}\n"
    );
    let got = lints(&src);
    assert_eq!(got.len(), 2, "{got:#?}");
    assert!(got[1].contains("actor Twin"), "{got:#?}");
}

#[test]
fn a_frame_itself_a_qualified_frame_or_a_name_outside_the_actor_is_not_named() {
    let src = format!(
        "{HEAD}var stand: u8 = 0\nactor Hero 8x8 sprite hero {{\n  every frame {{\n    frame = walk1\n    frame = hero.stand\n  }}\n}}\nactor Dot 8x8 {{\n  every frame {{ stand += 1 }}\n}}\nproc p() {{\n  stand = 1\n}}\n"
    );
    assert_eq!(lints(&src), Vec::<String>::new(), "{:#?}", all(&src));
}

/// rv14 H1: the expected type's member wins over the frame, as before
/// 3aeb0d0, and no lint is added (the name resolves to no declaration).
#[test]
fn a_frame_named_like_a_member_of_the_expected_enum_is_d_bare_member() {
    let src = format!(
        "{HEAD}enum Pose {{ stand, sit }}\nactor Hero 8x8 sprite hero {{\n  pose: Pose = .sit\n  every frame {{ pose = stand }}\n}}\n"
    );
    let d = checked(&src);
    assert_eq!(d.len(), 1, "{:#?}", all(&src));
    assert_eq!(d[0].code.name(), "D-BARE-MEMBER");
    assert_eq!(d[0].fixes.len(), 1, "{:#?}", all(&src));
    assert_eq!(d[0].fixes[0].replacement, ".");
}
