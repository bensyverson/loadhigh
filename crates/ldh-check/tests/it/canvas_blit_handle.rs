//! D-BLIT-CANVAS-HANDLE (08 Revision 1690; 04 §7 ▸ Canvases, Revision 1661
//! ruled by Ben, option A): a scene shows a canvas only by writing its
//! name, so a `blit` of a canvas held in a variable or a place (a
//! parameter, a `let`, a `var`, a field, an element, a call's result) is
//! refused at the call, with the remedy of naming the canvas there. The
//! lowering's late "unsupported: a `blit` of a canvas held in a place" was
//! the only refusal before; a checked program never reaches it.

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

const ART: &str = "picture art 16x16 from \"art.png\"\n";

/// `decls` after two canvases and a picture, then a scene running `stmts`.
fn program(decls: &str, stmts: &str) -> String {
    format!(
        "canvas pad 16x16\ncanvas side 8x8\n{ART}{decls}scene S {{\n{stmts}  loop {{ yield }}\n}}\nstart S\n"
    )
}

#[test]
fn a_blit_of_a_parameter_is_refused_at_the_handle() {
    let src = program("proc show(c: canvas) {\n  blit(c, 1, 1)\n}\n", "");
    assert_eq!(
        errors(&src),
        [
            "5:8 D-BLIT-CANVAS-HANDLE c holds a canvas in a variable or place; blit shows only a canvas named at the call | name the canvas in the blit, as blit(pad, 2, 1), in the scene that shows it"
        ],
        "{src}"
    );
}

/// Each way a canvas is held: a local, a `var`, a scene's field, a
/// record's field, an array's element, a call's result.
#[test]
fn a_blit_of_a_canvas_held_anywhere_is_refused() {
    let held = [
        ("", "  let h: canvas = pad\n  blit(h, 0, 0)\n"),
        ("var cur: canvas = pad\n", "  blit(cur, 0, 0)\n"),
        ("", "  slate: canvas = pad\n  blit(slate, 0, 0)\n"),
        (
            "record Tool { slate: canvas }\n",
            "  let t = Tool(slate: pad)\n  blit(t.slate, 0, 0)\n",
        ),
        (
            "var all: canvas[2] = [pad, side]\n",
            "  blit(all[1], 0, 0)\n",
        ),
        (
            "fn pick() -> canvas { return side }\n",
            "  blit(pick(), 0, 0)\n",
        ),
    ];
    for (decls, stmts) in held {
        let src = program(decls, stmts);
        assert_eq!(codes(&src), ["D-BLIT-CANVAS-HANDLE"], "{src}");
    }
}

/// Once per `blit`, wherever it is: a handler, an actor's script, a
/// callable no scene calls.
#[test]
fn the_refusal_is_given_once_where_the_blit_stands() {
    let src = program(
        "proc show(c: canvas) {\n  blit(c, 0, 0)\n}\nactor A 8x8 {\n  on press a { blit(side, 0, 0) }\n  loop { yield }\n}\n",
        "  show(pad)\n  show(side)\n",
    );
    assert_eq!(codes(&src), ["D-BLIT-CANVAS-HANDLE"], "{src}");
}

/// What must still work: a canvas named at the call, a picture held in a
/// place, and a held canvas drawn into, read, and passed on.
#[test]
fn a_named_canvas_and_a_held_picture_still_blit() {
    let clean = [
        ("", "  blit(pad, 2, 1)\n  blit(side, 0, 0)\n"),
        ("", "  blit(art, 0, 0)\n"),
        ("", "  let p: picture = art\n  blit(p, 0, 0)\n"),
        (
            "proc show(p: picture) {\n  blit(p, 0, 0)\n}\n",
            "  show(art)\n",
        ),
        (
            "proc dab(c: canvas) {\n  plot(c, 0, 0, 1)\n  if !c.pending { fill(c, 0) }\n}\nvar cur: canvas = pad\n",
            "  blit(pad, 0, 0)\n  dab(cur)\n  cur = side\n",
        ),
    ];
    for (decls, stmts) in clean {
        let src = program(decls, stmts);
        assert_eq!(errors(&src), Vec::<String>::new(), "{src}");
    }
}

/// The refusal stands for the whole call: the arguments after the handle
/// are not judged beside it, so a wrong one is the one reported once the
/// handle is fixed, not a second error now.
#[test]
fn the_handle_is_the_one_fault_reported() {
    let src = program(
        "proc show(c: canvas) {\n  blit(c, 40, 0)\n}\n",
        "  show(pad)\n",
    );
    assert_eq!(codes(&src), ["D-BLIT-CANVAS-HANDLE"], "{src}");
}
