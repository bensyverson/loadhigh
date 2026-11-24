//! Review rv265's probes of commit 8254ab21 (ldh-ir canvas/handles.rs): a
//! canvas is a scene's own only when every mention of it in the program
//! is the canvas argument of a canvas built-in or field or of `blit`.
//! What `ink_at(pad, 0, 0)` reads at scene S's second start: 0 when `pad`
//! is S's own (reset at each start), 3 when it is program state.

use crate::support::{input, parse_clean, run};

fn seen_at_restart(decls: &str, uses: &str) -> i64 {
    let src = format!(
        "canvas pad 16x16\ncanvas other 8x8\nvar starts: u8 = 0\nvar seen: u8 = 9\n{decls}\nscene S {{\n{uses}\n  seen = ink_at(pad, 0, 0)\n  plot(pad, 0, 0, 3)\n  starts += 1\n  wait 1\n  if starts < 2 {{ goto S }}\n  loop {{ yield }}\n}}\nstart S\n"
    );
    let files = parse_clean("t.ldh", &src);
    let r = run(&files, &input(4, &[])).unwrap_or_else(|e| panic!("{e:?}\n{src}"));
    let last = r.last().expect("records");
    assert_eq!(last.vars["starts"], 2, "{src}");
    last.vars["seen"]
}

/// F3: a map legend spawn's argument stores the handle in the spawned
/// actor's field (the actor draws through it), but handles.rs walks no
/// asset, so `pad` stays S's own: reset at each start on the
/// interpreter, and on the cartridge placed in S's arm of the union
/// though program code holds its handle.
#[test]
fn rv265_f3_a_canvas_in_a_legend_spawns_argument_is_program_state() {
    let decls = "tiles ts (empty)\nactor K 8x8 {\n  c: canvas = other\n  loop { yield }\n}\nmap lvl cell 8 legend { '.': empty, 'k': empty spawn K(c: pad) } \"\"\"\n.k\n\"\"\"";
    assert_eq!(seen_at_restart(decls, "  map lvl"), 3);
}

/// Sound: a spawn statement's argument flows the handle.
#[test]
fn rv265_a_canvas_in_a_spawn_statements_argument_is_program_state() {
    let decls = "actor K 8x8 {\n  c: canvas = other\n  loop { yield }\n}";
    assert_eq!(seen_at_restart(decls, "  spawn K(c: pad)"), 3);
}

/// Sound: a `for` over an array literal that holds the canvas.
#[test]
fn rv265_a_canvas_in_a_for_source_is_program_state() {
    assert_eq!(
        seen_at_restart("", "  for c in [other, pad] {\n    plot(c, 9, 9, 1)\n  }"),
        3
    );
}

/// Sound: only canvas fields and built-ins (width, height, pending,
/// ink_at, clear, blit) leave it the scene's own.
#[test]
fn rv265_canvas_fields_alone_keep_it_the_scenes_own() {
    let uses = "  var w: u8 = pad.width\n  w = pad.height\n  if pad.pending { w = 1 }\n  w = ink_at(pad, 2, 2)";
    assert_eq!(seen_at_restart("", uses), 0);
}

/// F3's other side: a legend spawn whose arguments mention no canvas, and
/// a map with no spawn at all, leave a canvas only a built-in names the
/// scene's own; the spawn's canvas argument makes the named canvas
/// program state and no other.
#[test]
fn rv265_f3_a_legend_spawn_flows_only_the_canvas_it_names() {
    let decls = "tiles ts (empty)\nactor K 8x8 {\n  c: canvas = other\n  n: u8 = 0\n  loop { yield }\n}\nmap lvl cell 8 legend { '.': empty, 'k': empty spawn K(n: 3) } \"\"\"\n.k\n\"\"\"";
    assert_eq!(seen_at_restart(decls, "  map lvl"), 0);
    let bare = "tiles ts (empty)\nmap lvl cell 8 legend { '.': empty } \"\"\"\n..\n\"\"\"";
    assert_eq!(seen_at_restart(bare, "  map lvl"), 0);
    // `other` is the one the spawn's argument names: it flows, `pad` does not.
    let decls = "tiles ts (empty)\nactor K 8x8 {\n  c: canvas = other\n  loop { yield }\n}\nmap lvl cell 8 legend { '.': empty, 'k': empty spawn K(c: other) } \"\"\"\n.k\n\"\"\"";
    assert_eq!(seen_at_restart(decls, "  map lvl"), 0);
}
