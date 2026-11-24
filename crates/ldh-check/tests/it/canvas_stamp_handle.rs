//! D-STAMP-SPRITE-HANDLE (08 Revision 1923; 04 §7 ▸ Canvases): the cartridge
//! bakes the frames of each sprite a `stamp` names at the call, so a
//! `stamp` whose sprite is held in a variable or a place (a `let`, a `var`,
//! a parameter, a field, an element, a call's result, an `if`
//! value, a `for` binder) is refused at the sprite, whether or not any
//! scene reaches the code. It was accepted here and the interpreter drew it,
//! and only the lowering stopped it late, so the two executors disagreed.
//! The language folds no asset alias (an untyped top-level `let` of a
//! sprite is a held handle too), so only the sprite's own name stands.

use ldh_diag::Severity;

/// Each error as `line:col CODE message | remedy`.
fn errors(src: &str) -> Vec<String> {
    let parses = [ldh_syntax::check("t.ldh", src)];
    assert!(parses[0].errors().is_empty(), "{:?}", parses[0].errors());
    ldh_check::check(&parses)
        .diagnostics
        .iter()
        .filter(|d| d.severity == Severity::Error)
        .map(|d| {
            format!(
                "{}:{} {} {} | {}",
                d.primary.line,
                d.primary.col,
                d.code.name(),
                d.message,
                d.remedy.as_deref().unwrap_or("")
            )
        })
        .collect()
}

fn codes(src: &str) -> Vec<String> {
    errors(src)
        .into_iter()
        .map(|e| e.split(' ').nth(1).unwrap_or("").to_owned())
        .collect()
}

const HEAD: &str = "canvas pad 16x16\nsprite brush 8x8 (a, b)\nsprite star 8x8 (a, b)\n";

/// `decls` after two canvases-and-sprites header, then a scene running
/// `stmts`.
fn program(decls: &str, stmts: &str) -> String {
    format!("{HEAD}{decls}scene S {{\n{stmts}  loop {{ yield }}\n}}\nstart S\n")
}

#[track_caller]
fn refused(decls: &str, stmts: &str) {
    let src = program(decls, stmts);
    assert_eq!(codes(&src), ["D-STAMP-SPRITE-HANDLE"], "{src}");
}

#[test]
fn a_stamp_of_a_sprite_parameter_is_refused_at_the_sprite() {
    let src = program(
        "proc put(s: sprite) {\n  stamp(pad, s, 0, 4, 4)\n}\n",
        "  put(brush)\n",
    );
    assert_eq!(
        errors(&src),
        [
            "5:14 D-STAMP-SPRITE-HANDLE s holds a sprite in a variable or place; stamp draws only a sprite named at the call | name the sprite at the call, as stamp(pad, brush, 0, 8, 8); to choose between sprites, stamp in each branch of an if"
        ],
        "{src}"
    );
}

#[test]
fn a_stamp_of_a_local_let_is_refused() {
    refused("", "  let s = brush\n  stamp(pad, s, 0, 4, 4)\n");
}

#[test]
fn a_stamp_of_a_typed_local_is_refused() {
    refused("", "  let s: sprite = brush\n  stamp(pad, s, 0, 4, 4)\n");
}

#[test]
fn a_stamp_of_a_local_var_is_refused() {
    refused(
        "",
        "  var s: sprite = brush\n  s = star\n  stamp(pad, s, 0, 4, 4)\n",
    );
}

#[test]
fn a_stamp_of_a_top_level_var_is_refused() {
    refused("var cur: sprite = brush\n", "  stamp(pad, cur, 0, 4, 4)\n");
}

/// The language folds no asset alias: `let SP = brush` reads as a held
/// handle, as a typed `let` does.
#[test]
fn a_stamp_of_a_top_level_let_alias_is_refused() {
    refused("let SP = brush\n", "  stamp(pad, SP, 0, 4, 4)\n");
    refused("let SP: sprite = brush\n", "  stamp(pad, SP, 0, 4, 4)\n");
}

#[test]
fn a_stamp_of_a_scenes_field_is_refused() {
    refused(
        "",
        "  slate: sprite = brush\n  stamp(pad, slate, 0, 4, 4)\n",
    );
}

#[test]
fn a_stamp_of_a_record_field_is_refused() {
    refused(
        "record Tool { s: sprite }\nvar t: Tool = Tool(s: brush)\n",
        "  stamp(pad, t.s, 0, 4, 4)\n",
    );
}

#[test]
fn a_stamp_of_an_actors_field_is_refused() {
    refused(
        "actor A 8x8 {\n  s: sprite = brush\n  loop { yield }\n}\n",
        "  spawn A\n  stamp(pad, A.s, 0, 4, 4)\n",
    );
}

#[test]
fn a_stamp_of_an_array_element_is_refused() {
    refused(
        "let ALL: sprite[2] = [brush, star]\n",
        "  stamp(pad, ALL[1], 0, 4, 4)\n",
    );
    refused(
        "var all: sprite[2] = [brush, star]\n",
        "  var i: u8 = 1\n  stamp(pad, all[i], 0, 4, 4)\n",
    );
}

#[test]
fn a_stamp_of_a_for_binder_is_refused() {
    refused(
        "let ALL: sprite[2] = [brush, star]\n",
        "  for s in ALL {\n    stamp(pad, s, 0, 4, 4)\n  }\n",
    );
}

#[test]
fn a_stamp_of_a_calls_result_is_refused() {
    refused(
        "fn pick() -> sprite { return star }\n",
        "  stamp(pad, pick(), 0, 4, 4)\n",
    );
}

#[test]
fn a_stamp_of_an_if_value_is_refused() {
    refused(
        "var c: bool = true\n",
        "  stamp(pad, if c { brush } else { star }, 0, 4, 4)\n",
    );
}

/// A handle reaches the call through a task's or a handler's parameter
/// too, and the refusal is given once where the `stamp` stands, whether or
/// not any scene calls the code.
#[test]
fn the_refusal_is_given_once_where_the_stamp_stands() {
    let src = program(
        "proc put(s: sprite) {\n  stamp(pad, s, 0, 4, 4)\n}\ntask later(s: sprite) {\n  wait 1\n  stamp(pad, s, 1, 4, 4)\n}\nproc never(s: sprite) {\n  stamp(pad, s, 0, 0, 0)\n}\n",
        "  put(brush)\n  put(star)\n  await later(brush)\n",
    );
    assert_eq!(codes(&src), ["D-STAMP-SPRITE-HANDLE"; 3], "{src}");
}

/// The refusal stands for the whole call, as D-BLIT-CANVAS-HANDLE's does:
/// the arguments after the sprite are not judged beside it.
#[test]
fn the_sprite_is_the_one_fault_reported() {
    let src = program(
        "proc put(s: sprite) {\n  stamp(pad, s, 0, 4, 4)\n}\n",
        "  put(brush)\n",
    );
    assert_eq!(codes(&src), ["D-STAMP-SPRITE-HANDLE"], "{src}");
}

/// A sprite operand that is no sprite, or names nothing, keeps its own
/// code and gains no second one.
#[test]
fn other_faults_in_the_sprite_operand_keep_their_own_code() {
    let src = program(
        "picture art 16x16 from \"art.png\"\n",
        "  stamp(pad, art, 0, 4, 4)\n",
    );
    assert_eq!(codes(&src), ["D-TYPE-MISMATCH"], "{src}");
    let src = program("", "  stamp(pad, nothing, 0, 4, 4)\n");
    assert_eq!(codes(&src), ["D-UNKNOWN-NAME"], "{src}");
    let src = program("", "  let n: u8 = 3\n  stamp(pad, n, 0, 4, 4)\n");
    assert_eq!(codes(&src), ["D-TYPE-MISMATCH"], "{src}");
}

/// What must still work: a sprite named at the call wherever the call
/// stands, its frame and place computed or held, a held canvas, a picture
/// or frame held in a place, and a sprite handle that is never stamped.
#[test]
fn a_sprite_named_at_the_call_still_stamps() {
    let clean = [
        (
            "",
            "  stamp(pad, brush, 0, 4, 4)\n  stamp(pad, star, 1, 0, 0)\n",
        ),
        ("", "  stamp(pad, brush, brush.b as u8, 4, 4)\n"),
        (
            "var f: u8 = 1\nvar x: u8 = 2\n",
            "  stamp(pad, brush, f, x + 1, x * 2)\n",
        ),
        (
            "proc put(c: canvas, f: u8) {\n  stamp(c, brush, f, 4, 4)\n}\n",
            "  put(pad, 1)\n",
        ),
        (
            "actor A 8x8 {\n  on press a { stamp(pad, star, 0, 1, 1) }\n  loop { yield }\n}\n",
            "  spawn A\n",
        ),
        (
            "task later() {\n  wait 1\n  stamp(pad, brush, 1, 4, 4)\n}\n",
            "  await later()\n",
        ),
        // A held sprite handle that nothing stamps is no stamp's fault.
        (
            "var cur: sprite = brush\nproc keep(s: sprite) {\n  cur = s\n}\n",
            "  keep(star)\n  stamp(pad, brush, 0, 0, 0)\n",
        ),
        // A held frame number or canvas is not a held sprite.
        ("var cur: canvas = pad\n", "  stamp(cur, brush, 0, 0, 0)\n"),
    ];
    for (decls, stmts) in clean {
        let src = program(decls, stmts);
        assert_eq!(errors(&src), Vec::<String>::new(), "{src}");
    }
}
