//! Canvases in both checkers (03 ▸ A canvas, Revision 1542; 04 §7 ▸
//! Canvases; 08 ▸ D-CANVAS-SIZE, Revision 1546): the `canvas` handle type,
//! its three read-only fields, the seven built-ins with their signatures,
//! drawing as a proc-level write and reading as `fn`-level, `blit` of a
//! canvas, and D-CANVAS-SIZE at each of 08's wordings. The typed AST
//! carries each canvas as an asset, its size and `saved` with it.

use ldh_diag::{Diagnostic, Severity};
use ldh_ir::ast::{AssetData, AssetKind, Builtin, CanvasOp};

fn checked(src: &str) -> (Vec<Diagnostic>, ldh_ir::ast::Program) {
    let parses = [ldh_syntax::check("t.ldh", src)];
    assert!(
        parses[0].errors().is_empty(),
        "{:?}\n{src}",
        parses[0].errors()
    );
    let c = ldh_check::check(&parses);
    (c.diagnostics, c.typed)
}

/// Each error as `line:col CODE message`.
fn errors(src: &str) -> Vec<String> {
    checked(src)
        .0
        .iter()
        .filter(|d| d.severity == Severity::Error)
        .map(|d| {
            format!(
                "{}:{} {} {}",
                d.primary.line,
                d.primary.col,
                d.code.name(),
                d.message
            )
        })
        .collect()
}

/// The codes of the errors, in order.
fn codes(src: &str) -> Vec<&'static str> {
    checked(src)
        .0
        .iter()
        .filter(|d| d.severity == Severity::Error)
        .map(|d| d.code.name())
        .collect()
}

#[track_caller]
fn clean(src: &str) {
    let e = errors(src);
    assert!(e.is_empty(), "{e:#?}\n{src}");
}

const SPRITE: &str = "sprite brush 8x8 (tip, wide)\npicture art 16x16 from \"art.png\"\n";

#[test]
fn the_whole_surface_checks_clean() {
    clean(&format!(
        "canvas pad 128x96\n{SPRITE}scene Easel {{
  blit(pad, 2, 1)
  plot(pad, 1, 2, 3)
  hline(pad, 0, 7, 4, 1)
  vline(pad, 3, 0, 9, 2)
  stamp(pad, brush, 1, 3, 4)
  fill(pad, 0)
  let k = ink_at(pad, 1, 2)
  let e: u8 = extent(pad, 0, 4, -1)
  let w: u8 = pad.width
  let h = pad.height
  if pad.pending && k == 3 && e < w && h > 0 {{ plot(pad, 0, 0, 1) }}
  wait until !pad.pending
  loop {{ yield }}
}}
start Easel
"
    ));
}

#[test]
fn a_handle_is_passed_and_stored_as_a_picture_is() {
    clean(&format!(
        "canvas pad 128x96\ncanvas tiny 8x8\n{SPRITE}var cur: canvas = pad
record Tool {{ slate: canvas, ink: u8 = 3 }}
proc dab(c: canvas, x: u8, y: u8, ink: u8) {{
  plot(c, x, y, ink)
  if c.width > 8 && !c.pending {{ hline(c, 0, c.width -| 1, c.height -| 1, ink) }}
}}
fn dark(c: canvas, x: u8, y: u8) -> bool {{
  return ink_at(c, x, y) == 3 && extent(c, x, y, 1) > x
}}
scene Easel {{
  cur = tiny
  let t = Tool(slate: pad)
  dab(cur, 1, 1, 2)
  dab(t.slate, 0, 0, t.ink)
  if dark(pad, 0, 0) {{ fill(cur, 0) }}
  loop {{ yield }}
}}
start Easel
"
    ));
}

/// 05-kernel-draw.md's kernel, its module's members declared at the top
/// level, and its program fragment with `pad` declared (02 Revision 1541).
/// The kernel's `todo.size` is written `todo.size()` here, the ring's
/// method as 03 ▸ Types spells it (the field form is a checker gap).
#[test]
fn the_draw_kernel_checks_clean() {
    clean(&format!("canvas pad 128x96\n{SPRITE}{KERNEL}"));
}

const KERNEL: &str = "record Pen { x: u8 = 0, y: u8 = 0, ink: u8 = 3, size: u8 = 1 }
record Seed { x: u8, y: u8 }
proc dab(c: canvas, p: Pen) {
  var r: u8 = 0
  while r < p.size max 8 {
    hline(c, p.x, p.x +| (p.size -| 1), p.y +| r, p.ink)
    r += 1
  }
}
proc box(c: canvas, x0: u8, y0: u8, x1: u8, y1: u8, ink: u8) {
  hline(c, x0, x1, y0, ink)
  hline(c, x0, x1, y1, ink)
  vline(c, x0, y0, y1, ink)
  vline(c, x1, y0, y1, ink)
}
proc put(c: canvas, x: i16, y: i16, ink: u8) {
  if x >= 0 && y >= 0 && x < 256 && y < 256 { plot(c, x as u8, y as u8, ink) }
}
task line(c: canvas, x0: u8, y0: u8, x1: u8, y1: u8, ink: u8, rate: u8) {
  let dx = abs((x1 as i16) - (x0 as i16))
  let dy = abs((y1 as i16) - (y0 as i16))
  let sx: i16 = if x0 < x1 { 1 } else { -1 }
  let sy: i16 = if y0 < y1 { 1 } else { -1 }
  var x = x0 as i16
  var y = y0 as i16
  var err = dx - dy
  var left = rate
  while x != (x1 as i16) || y != (y1 as i16) max rate {
    plot(c, x as u8, y as u8, ink)
    let e2 = err + err
    if e2 > -dy {
      err -= dy
      x += sx
    }
    if e2 < dx {
      err += dx
      y += sy
    }
    left -= 1
    if left == 0 {
      yield
      left = rate
    }
  }
  plot(c, x1, y1, ink)
}
task block(c: canvas, x0: u8, y0: u8, x1: u8, y1: u8, ink: u8, rate: u8) {
  var y = y0
  var left = rate
  while y <= y1 max rate {
    hline(c, x0, x1, y, ink)
    if y == 255 { return }
    y += 1
    left -= 1
    if left == 0 {
      yield
      left = rate
    }
  }
}
task circle(c: canvas, cx: u8, cy: u8, r: u8, ink: u8) {
  var x: i16 = r as i16
  var y: i16 = 0
  var err: i16 = 1 - x
  while x >= y max 4 {
    plot8(c, cx as i16, cy as i16, x, y, ink)
    y += 1
    if err < 0 {
      err += y + y + 1
    } else {
      x -= 1
      err += (y - x) + (y - x) + 1
    }
    if (y & 3) == 0 { yield }
  }
}
proc plot8(c: canvas, ox: i16, oy: i16, x: i16, y: i16, ink: u8) {
  put(c, ox + x, oy + y, ink)
  put(c, ox - x, oy + y, ink)
  put(c, ox + x, oy - y, ink)
  put(c, ox - x, oy - y, ink)
  put(c, ox + y, oy + x, ink)
  put(c, ox - y, oy + x, ink)
  put(c, ox + y, oy - x, ink)
  put(c, ox - y, oy - x, ink)
}
task flood(c: canvas, x: u8, y: u8, ink: u8, rate: u8) {
  let old = ink_at(c, x, y)
  if old == ink { return }
  var todo: ring<Seed, 32> = []
  todo.push(Seed(x: x, y: y))
  var left = rate
  while todo.size() > 0 max rate {
    let s = todo.pop() else { break }
    if ink_at(c, s.x, s.y) == old {
      let xl = extent(c, s.x, s.y, -1)
      let xr = extent(c, s.x, s.y, 1)
      hline(c, xl, xr, s.y, ink)
      if s.y > 0 { seed_row(c, &todo, xl, xr, s.y -| 1, old) }
      if s.y +| 1 < c.height { seed_row(c, &todo, xl, xr, s.y +| 1, old) }
    }
    left -= 1
    if left == 0 {
      yield
      left = rate
    }
  }
}
proc seed_row(c: canvas, inout todo: ring<Seed, 32>, xl: u8, xr: u8, y: u8, old: u8) {
  var x = xl
  while x <= xr max 160 {
    let end = extent(c, x, y, 1)
    if ink_at(c, x, y) == old && todo.size() < 32 { todo.push(Seed(x: x, y: y)) }
    if end == 255 { return }
    x = end + 1
  }
}
proc wobble(inout p: Pen, reach: u8) {
  let dx = rand(0, reach + reach)
  let dy = rand(0, reach + reach)
  p.x = clamp((p.x as i16) + (dx as i16) - (reach as i16), 0, 255) as u8
  p.y = clamp((p.y as i16) + (dy as i16) - (reach as i16), 0, 255) as u8
}
proc spray(c: canvas, p: Pen, reach: u8, count: u8) {
  repeat count {
    let dx = rand(0, reach + reach)
    let dy = rand(0, reach + reach)
    put(c, (p.x as i16) + (dx as i16) - (reach as i16), (p.y as i16) + (dy as i16) - (reach as i16), p.ink)
  }
}
proc confetti(c: canvas, count: u8) {
  repeat count {
    let x = rand(0, c.width -| 1)
    let y = rand(0, c.height -| 1)
    let n = rand(1, 6)
    let ink = rand(0, 3)
    hline(c, x, x +| n, y, ink)
  }
}
task bomb(c: canvas, x: u8, y: u8, reach: u8) {
  var r: u8 = 2
  while r <= reach max 1 {
    spray(c, Pen(x: x, y: y, ink: 3), r, 8)
    spray(c, Pen(x: x, y: y, ink: 0), r, 24)
    r +|= 2
    wait 2
  }
  await block(c, x -| (reach >> 1), y -| (reach >> 1), x +| (reach >> 1), y +| (reach >> 1), 0, 4)
}
actor Brush 8x8 sprite brush {
  pen: Pen = Pen()
  shaky: bool = false
  on press b { await bomb(pad, pen.x, pen.y, 24) }
  on press select { await flood(pad, pen.x, pen.y, pen.ink, 4) }
  every frame {
    if held.left { pen.x -|= 1 }
    if held.right { pen.x = min(pen.x +| 1, pad.width -| 1) }
    if held.up { pen.y -|= 1 }
    if held.down { pen.y = min(pen.y +| 1, pad.height -| 1) }
    if shaky { wobble(&pen, 2) }
    pos = ((pen.x as px) + 16, (pen.y as px) + 8)
    if held.a { dab(pad, pen) }
  }
}
scene Easel {
  blit(pad, 2, 1)
  spawn Brush(pos: (80, 56))
  loop {
    wait press start
    await line(pad, 0, 0, 127, 95, 3, 16)
  }
}
start Easel
";

#[test]
fn the_fields_are_typed() {
    let src = |e: &str| {
        format!("canvas pad 128x96\nscene S {{\n  let v: {e}\n  loop {{ yield }}\n}}\nstart S\n")
    };
    clean(&src("u8 = pad.width"));
    clean(&src("u8 = pad.height"));
    clean(&src("bool = pad.pending"));
    assert_eq!(codes(&src("bool = pad.width")), ["D-TYPE-MISMATCH"]);
    assert_eq!(codes(&src("u8 = pad.pending")), ["D-TYPE-MISMATCH"]);
    // A `u8` into an `i8` narrows.
    assert_eq!(codes(&src("i8 = pad.height")), ["D-NARROWING"]);
}

#[test]
fn a_member_a_canvas_lacks_is_unknown() {
    let e = errors(
        "canvas pad 128x96\nproc f(c: canvas) {\n  let a = c.widht\n}\nscene S {\n  let b = pad.size\n  f(pad)\n  loop { yield }\n}\nstart S\n",
    );
    assert_eq!(e.len(), 2, "{e:#?}");
    assert!(e[0].starts_with("3:13 D-UNKNOWN-NAME"), "{e:#?}");
    assert!(e[0].contains("c.widht"), "{e:#?}");
    assert!(e[1].starts_with("6:15 D-UNKNOWN-NAME"), "{e:#?}");
    assert!(e[1].contains("pad.size"), "{e:#?}");
}

#[test]
fn the_fields_are_read_only() {
    let src = |stmt: &str| {
        format!(
            "canvas pad 128x96\nproc f(c: canvas) {{\n  plot(c, 0, 0, 1)\n}}\nscene S {{\n  {stmt}\n  loop {{ yield }}\n}}\nstart S\n"
        )
    };
    assert_eq!(
        errors(&src("pad.width = 3")),
        ["6:3 D-BUILTIN-READONLY pad.width is read-only; the runtime sets it"]
    );
    assert_eq!(
        errors(&src("pad.height += 8")),
        ["6:3 D-BUILTIN-READONLY pad.height is read-only; the runtime sets it"]
    );
    assert_eq!(
        errors(&src("pad.pending = false")),
        ["6:3 D-BUILTIN-READONLY pad.pending is read-only; the runtime sets it"]
    );
    let e = errors(
        "proc f(c: canvas) {\n  c.pending = true\n}\nscene S {\n  loop { yield }\n}\nstart S\n",
    );
    assert_eq!(
        e,
        ["2:3 D-BUILTIN-READONLY c.pending is read-only; the runtime sets it"]
    );
    // What must still work: the handle itself is a place like any other.
    clean(
        "canvas pad 128x96\ncanvas b 8x8\nscene S {\n  var c: canvas = pad\n  c = b\n  loop { yield }\n}\nstart S\n",
    );
}

#[test]
fn the_built_ins_take_their_signatures() {
    let src = |stmt: &str| {
        format!(
            "canvas pad 128x96\n{SPRITE}scene S {{\n  {stmt}\n  loop {{ yield }}\n}}\nstart S\n"
        )
    };
    assert_eq!(codes(&src("plot(pad, 1, 2)")), ["D-ARG-COUNT"]);
    assert_eq!(codes(&src("hline(pad, 1, 2, 3)")), ["D-ARG-COUNT"]);
    assert_eq!(codes(&src("fill(pad)")), ["D-ARG-COUNT"]);
    assert_eq!(codes(&src("plot(3, 1, 2, 3)")), ["D-TYPE-MISMATCH"]);
    assert_eq!(codes(&src("plot(art, 1, 2, 3)")), ["D-TYPE-MISMATCH"]);
    assert_eq!(
        codes(&src("vline(pad, 1, 2, 3, true)")),
        ["D-TYPE-MISMATCH"]
    );
    assert_eq!(codes(&src("stamp(pad, art, 0, 1, 2)")), ["D-TYPE-MISMATCH"]);
    assert_eq!(codes(&src("let k = ink_at(pad, 1)")), ["D-ARG-COUNT"]);
    assert_eq!(
        codes(&src("let k: bool = ink_at(pad, 1, 2)")),
        ["D-TYPE-MISMATCH"]
    );
    assert_eq!(
        codes(&src("let k = extent(pad, 1, 2, true)")),
        ["D-TYPE-MISMATCH"]
    );
    // `step` is an `i8`: -1 and 1 fit, a `u8` narrows.
    let e = src("let s: u8 = 1\n  let k = extent(pad, 1, 2, s)");
    assert_eq!(codes(&e), ["D-NARROWING"]);
}

#[test]
fn drawing_is_a_statement_with_no_result() {
    let src = |stmt: &str| {
        format!("canvas pad 128x96\nscene S {{\n  {stmt}\n  loop {{ yield }}\n}}\nstart S\n")
    };
    assert_eq!(codes(&src("let x = plot(pad, 0, 0, 1)")), ["D-NO-RESULT"]);
    assert_eq!(codes(&src("let x = fill(pad, 1)")), ["D-NO-RESULT"]);
}

#[test]
fn drawing_is_proc_level_and_reading_fn_level() {
    let e = errors(
        "fn mark(c: canvas) -> u8 {\n  plot(c, 0, 0, 1)\n  return 1\n}\nscene S {\n  loop { yield }\n}\nstart S\n",
    );
    assert_eq!(e.len(), 1, "{e:#?}");
    assert!(e[0].starts_with("2:3 D-FN-IMPURE fn mark"), "{e:#?}");
    for call in ["hline(c, 0, 1, 0, 1)", "vline(c, 0, 0, 1, 1)", "fill(c, 0)"] {
        let src = format!(
            "fn mark(c: canvas) -> u8 {{\n  {call}\n  return 1\n}}\nscene S {{\n  loop {{ yield }}\n}}\nstart S\n"
        );
        assert_eq!(codes(&src), ["D-FN-IMPURE"], "{src}");
    }
    let src = format!(
        "{SPRITE}fn mark(c: canvas) -> u8 {{\n  stamp(c, brush, 0, 0, 0)\n  return 1\n}}\nscene S {{\n  loop {{ yield }}\n}}\nstart S\n"
    );
    assert_eq!(codes(&src), ["D-FN-IMPURE"], "{src}");
    // Through a proc that draws, a fn calls a proc.
    let src = "proc dot(c: canvas) {\n  plot(c, 0, 0, 1)\n}\nfn mark(c: canvas) -> u8 {\n  dot(c)\n  return 1\n}\nscene S {\n  loop { yield }\n}\nstart S\n";
    assert_eq!(codes(src), ["D-FN-IMPURE"], "{src}");
    // What must still work: reading stands in a fn and in any expression.
    clean(
        "canvas pad 8x8\nfn dark(c: canvas, x: u8) -> bool {\n  return ink_at(c, x, 0) == 3 && extent(c, x, 0, -1) < c.width\n}\nscene S {\n  if dark(pad, 1) || ink_at(pad, 0, 0) > 1 { fill(pad, 0) }\n  loop { yield }\n}\nstart S\n",
    );
}

#[test]
fn blit_takes_a_canvas_wherever_it_takes_a_picture() {
    let src = |stmt: &str| {
        format!(
            "canvas pad 128x96\n{SPRITE}proc show(p: picture) {{\n  blit(p, 1, 1)\n}}\nscene S {{\n  {stmt}\n  loop {{ yield }}\n}}\nstart S\n"
        )
    };
    clean(&src("blit(pad, 2, 1)\n  blit(art, 0, 0)\n  show(art)"));
    // Only a canvas named at the call: a held one is
    // D-BLIT-CANVAS-HANDLE's (canvas_blit_handle.rs).
    assert_eq!(codes(&src("blit(3, 0, 0)")), ["D-TYPE-MISMATCH"]);
    assert_eq!(codes(&src("blit(brush, 0, 0)")), ["D-TYPE-MISMATCH"]);
}

/// A canvas's blit is a background write as a picture's is: a whole
/// canvas outside a cut is over the budget (04 §7), and inside one is not.
#[test]
fn a_whole_canvas_blitted_outside_a_cut_is_over_the_write_budget() {
    let src = |stmt: &str| {
        format!(
            "canvas pad 128x96\nscene S {{\n  wait 1\n  {stmt}\n  loop {{ yield }}\n}}\nstart S\n"
        )
    };
    let e = errors(&src("blit(pad, 2, 1)"));
    assert_eq!(e.len(), 1, "{e:#?}");
    assert!(
        e[0].starts_with("4:3 D-WRITES-EXCEED-BUDGET blit pad writes 192 bytes in 12 entries"),
        "{e:#?}"
    );
    clean(&src("cut {\n    blit(pad, 2, 1)\n  }"));
}

// ---- D-CANVAS-SIZE -------------------------------------------------------------

const SIDES: &str = "each side is a multiple of 8 from 8 to 248";

#[test]
fn a_side_that_is_no_multiple_of_8_from_8_to_248_is_refused() {
    for (size, col) in [
        ("100x96", 12),
        ("128x4", 12),
        ("0x8", 12),
        ("8x0", 12),
        ("256x8", 12),
        ("8x256", 12),
        ("252x8", 12),
        ("4x4", 12),
    ] {
        let src = format!("canvas pad {size}\nscene S {{\n  loop {{ yield }}\n}}\nstart S\n");
        assert_eq!(
            errors(&src),
            [format!(
                "1:{col} D-CANVAS-SIZE canvas pad is {size}; {SIDES}"
            )],
            "{src}"
        );
    }
    for size in ["8x8", "248x8", "8x248", "128x96", "16x240"] {
        clean(&format!(
            "canvas pad {size}\nscene S {{\n  loop {{ yield }}\n}}\nstart S\n"
        ));
    }
}

#[test]
fn a_bad_side_is_refused_whether_or_not_a_scene_names_the_canvas() {
    let e = errors(
        "canvas pad 100x96\nscene S {\n  plot(pad, 0, 0, 1)\n  loop { yield }\n}\nstart S\n",
    );
    assert_eq!(
        e,
        [format!("1:12 D-CANVAS-SIZE canvas pad is 100x96; {SIDES}")]
    );
}

#[test]
fn a_canvas_over_the_background_in_a_scene_that_names_it_is_refused() {
    // 248x248 is 31 by 31 tiles, 961, past the 256 the background holds.
    let e = errors("canvas big 248x248\nscene S {\n  fill(big, 1)\n  loop { yield }\n}\nstart S\n");
    assert_eq!(
        e,
        ["1:12 D-CANVAS-SIZE canvas big needs 961 tiles; scene S has 256 background tiles left"]
    );
    // No scene names it: it never shows, so its tiles take no room.
    clean("canvas big 248x248\nscene S {\n  loop { yield }\n}\nstart S\n");
}

#[test]
fn a_canvas_is_counted_beside_the_other_canvases_its_scene_names() {
    // 192 + 64 is the whole background: it fits.
    clean(
        "canvas pad 128x96\ncanvas side 64x64\nscene S {\n  blit(pad, 0, 0)\n  plot(side, 0, 0, 1)\n  loop { yield }\n}\nstart S\n",
    );
    // 192 + 72 does not, and each is refused beside the other.
    assert_eq!(
        errors(
            "canvas pad 128x96\ncanvas side 72x64\nscene S {\n  blit(pad, 0, 0)\n  plot(side, 0, 0, 1)\n  loop { yield }\n}\nstart S\n",
        ),
        [
            "1:12 D-CANVAS-SIZE canvas pad needs 192 tiles; scene S has 184 background tiles left",
            "2:13 D-CANVAS-SIZE canvas side needs 72 tiles; scene S has 64 background tiles left",
        ]
    );
    // Two scenes, each naming one, each fits.
    clean(
        "canvas pad 128x96\ncanvas side 72x64\nscene S {\n  blit(pad, 0, 0)\n  goto T\n}\nscene T {\n  plot(side, 0, 0, 1)\n  loop { yield }\n}\nstart S\n",
    );
}

#[test]
fn a_scene_names_a_canvas_through_its_callables_and_its_actors() {
    let head = "canvas pad 128x96\ncanvas side 72x64\nsprite s 8x8 (a)\nproc mark() {\n  plot(side, 0, 0, 1)\n}\nproc via() {\n  mark()\n}\n";
    let refused = |e: Vec<String>| {
        assert_eq!(e.len(), 2, "{e:#?}");
        assert!(
            e[0].contains("canvas pad needs 192 tiles; scene S"),
            "{e:#?}"
        );
        assert!(
            e[1].contains("canvas side needs 72 tiles; scene S"),
            "{e:#?}"
        );
    };
    // Through a chain of procs.
    refused(errors(&format!(
        "{head}scene S {{\n  blit(pad, 0, 0)\n  via()\n  loop {{ yield }}\n}}\nstart S\n"
    )));
    // Through an actor the scene spawns, and that actor's handler's call.
    refused(errors(&format!(
        "{head}actor A 8x8 sprite s {{\n  on press a {{ mark() }}\n  loop {{ yield }}\n}}\nscene S {{\n  blit(pad, 0, 0)\n  spawn A(pos: (0, 0))\n  loop {{ yield }}\n}}\nstart S\n"
    )));
    // A field default that holds the handle names it too.
    refused(errors(&format!(
        "{head}scene S {{\n  slate: canvas = side\n  blit(pad, 0, 0)\n  loop {{ yield }}\n}}\nstart S\n"
    )));
    // A callable no scene calls names it for none.
    clean(&format!(
        "{head}scene S {{\n  blit(pad, 0, 0)\n  loop {{ yield }}\n}}\nstart S\n"
    ));
}

#[test]
fn each_scene_that_names_an_oversized_canvas_is_named() {
    let e = errors(
        "canvas big 248x248\nscene S {\n  fill(big, 1)\n  goto T\n}\nscene T {\n  fill(big, 2)\n  loop { yield }\n}\nstart S\n",
    );
    assert_eq!(
        e,
        [
            "1:12 D-CANVAS-SIZE canvas big needs 961 tiles; scene S has 256 background tiles left",
            "1:12 D-CANVAS-SIZE canvas big needs 961 tiles; scene T has 256 background tiles left",
        ]
    );
}

const GAME: &str = "game G { target: dmg, edition: 1, sram: 8192";

#[test]
fn a_saved_canvas_larger_than_a_save_slot_is_refused() {
    // Four slots of an 8 KiB bank: (8192 - 8 - 8) / 4 = 2,044 bytes each.
    let e = errors(&format!(
        "{GAME}, save_slots: 4 }}\ncanvas pad 128x96 saved\nscene S {{\n  loop {{ yield }}\n}}\nstart S\n"
    ));
    assert_eq!(
        e,
        ["2:12 D-CANVAS-SIZE saved canvas pad takes 3,072 bytes; a save slot holds 2,044"]
    );
    // With no count, one slot: the first bank less its header, 8,182.
    clean(&format!(
        "{GAME} }}\ncanvas pad 128x96 saved\nscene S {{\n  loop {{ yield }}\n}}\nstart S\n"
    ));
    let e = errors(&format!(
        "{GAME} }}\ncanvas big 240x240 saved\nscene S {{\n  loop {{ yield }}\n}}\nstart S\n"
    ));
    assert_eq!(
        e,
        ["2:12 D-CANVAS-SIZE saved canvas big takes 14,400 bytes; a save slot holds 8,182"]
    );
    // A canvas that is not saved takes no slot.
    clean(&format!(
        "{GAME}, save_slots: 4 }}\ncanvas pad 128x96\nscene S {{\n  loop {{ yield }}\n}}\nstart S\n"
    ));
}

// ---- the typed AST ---------------------------------------------------------------

#[test]
fn the_typed_ast_carries_each_canvas() {
    let (d, typed) = checked(
        "canvas pad 128x96 saved\ncanvas tiny 8x16\ngame G { target: dmg, edition: 1, sram: 8192 }\nscene S {\n  plot(pad, 1, 2, 3)\n  let w = tiny.width\n  loop { yield }\n}\nstart S\n",
    );
    assert!(d.iter().all(|d| d.severity != Severity::Error), "{d:#?}");
    let canvases: Vec<_> = typed
        .assets
        .iter()
        .filter(|a| a.kind == AssetKind::Canvas)
        .map(|a| (a.name.as_str(), a.data.clone(), a.path.clone()))
        .collect();
    let data = |w, h, saved| AssetData::Canvas {
        size: ldh_ir::ast::Size {
            width: w,
            height: h,
        },
        saved,
    };
    assert_eq!(
        canvases,
        [
            ("pad", data(128, 96, true), None),
            ("tiny", data(8, 16, false), None)
        ]
    );
    assert_eq!(typed.verdict, ldh_ir::ast::Verdict::Accepted);
}

#[test]
fn each_drawing_call_is_its_built_in_in_the_typed_ast() {
    use ldh_ir::ast::{Callee, ExprKind, StmtKind};
    let (_, typed) = checked(&format!(
        "canvas pad 128x96\n{SPRITE}scene S {{
  plot(pad, 1, 2, 3)
  hline(pad, 0, 7, 4, 1)
  vline(pad, 3, 0, 9, 2)
  stamp(pad, brush, 1, 3, 4)
  fill(pad, 0)
  let k = ink_at(pad, 1, 2)
  let e = extent(pad, 0, 4, 1)
  let p = pad.pending
  loop {{ yield }}
}}
start S
"
    ));
    let script = &typed.scenes[0].script.block;
    let ops: Vec<CanvasOp> = script
        .iter()
        .filter_map(|s| {
            let c = match &s.kind {
                StmtKind::Call(c) => c,
                StmtKind::Let { value, .. } => match &value.kind {
                    ExprKind::Call(c) => c,
                    _ => return None,
                },
                _ => return None,
            };
            match c.callee {
                Callee::Builtin(Builtin::Canvas(op)) => Some(op),
                _ => None,
            }
        })
        .collect();
    assert_eq!(
        ops,
        [
            CanvasOp::Plot,
            CanvasOp::Hline,
            CanvasOp::Vline,
            CanvasOp::Stamp,
            CanvasOp::Fill,
            CanvasOp::InkAt,
            CanvasOp::Extent,
            CanvasOp::Pending,
        ]
    );
    assert!(CanvasOp::Plot.draws() && CanvasOp::Fill.draws() && CanvasOp::Stamp.draws());
    assert!(!CanvasOp::InkAt.draws() && !CanvasOp::Extent.draws() && !CanvasOp::Pending.draws());
}

/// A named canvas's sides are constants, as an array's `len` is (03 ▸
/// Arrays): the base is not read.
#[test]
fn a_named_canvas_s_sides_fold_to_constants() {
    use ldh_ir::ast::{ExprKind, StmtKind};
    let (_, typed) = checked(
        "canvas pad 128x96\nscene S {\n  let w = pad.width\n  let h = pad.height\n  loop { yield }\n}\nstart S\n",
    );
    let values: Vec<i64> = typed.scenes[0]
        .script
        .block
        .iter()
        .filter_map(|s| match &s.kind {
            StmtKind::Let { value, .. } => match &value.kind {
                ExprKind::Const(v) => Some(v.raw()),
                _ => None,
            },
            _ => None,
        })
        .collect();
    assert_eq!(values, [128, 96]);
}

// ---- a saved canvas asks for save RAM --------------------------------------------

/// A `saved` canvas's pixels join the save record (04 §8), so it saves as
/// a `saved` var does: a program with no `game`, or an MBC5 game with no
/// `sram:`, is D-SAVE-NEEDS-SRAM (rulings ▸ Hundred-second round 1).
#[test]
fn a_saved_canvas_needs_declared_save_ram() {
    let body = "scene S {\n  loop { yield }\n}\nstart S\n";
    assert_eq!(
        errors(&format!("canvas pad 128x96 saved\n{body}")),
        ["1:8 D-SAVE-NEEDS-SRAM the program saves here but declares no game with sram:"]
    );
    assert_eq!(
        errors(&format!(
            "game G {{ target: dmg, edition: 1 }}\ncanvas pad 128x96 saved\n{body}"
        )),
        ["1:6 D-SAVE-NEEDS-SRAM game G saves at :2 but declares no sram:"]
    );
    // The first place that saves is named, a var before a canvas.
    assert_eq!(
        errors(&format!(
            "game G {{ target: dmg, edition: 1 }}\nvar best: u8 = 0 saved\ncanvas pad 128x96 saved\n{body}"
        )),
        ["1:6 D-SAVE-NEEDS-SRAM game G saves at :2 but declares no sram:"]
    );
    assert_eq!(
        errors(&format!(
            "game G {{ target: dmg, edition: 1 }}\ncanvas pad 128x96 saved\nvar best: u8 = 0 saved\n{body}"
        )),
        ["1:6 D-SAVE-NEEDS-SRAM game G saves at :2 but declares no sram:"]
    );
    // What must still work: a canvas that is not saved asks for nothing.
    clean(&format!("canvas pad 128x96\n{body}"));
}

#[test]
fn the_printed_typed_ast_shows_each_canvas_and_its_calls() {
    let (_, typed) = checked(
        "canvas pad 128x96\nproc dab(c: canvas) {\n  plot(c, 0, 0, c.width -| 1)\n}\nscene S {\n  dab(pad)\n  loop { yield }\n}\nstart S\n",
    );
    let printed = ldh_ir::ast::Printer::new(&typed).program();
    assert!(printed.contains("size 128x96"), "{printed}");
    assert!(printed.contains("plot("), "{printed}");
    assert!(printed.contains("width("), "{printed}");
}

// ---- what the seven new built-in names reach -------------------------------------

/// A built-in's spelling is a palette's trap (W-PALETTE-NAME-BUILTIN), and
/// the seven are built-ins now; a program's own callable or local of such
/// a name still means itself, as `proc abs()` does.
#[test]
fn the_new_names_are_built_in_spellings_a_program_may_still_declare() {
    let (d, _) = checked(
        "palette fill (white, lightgray, darkgray, black)\nscene S {\n  bg.pal = fill\n  loop { yield }\n}\nstart S\n",
    );
    assert!(
        d.iter().any(|d| d.code.name() == "W-PALETTE-NAME-BUILTIN"),
        "{d:#?}"
    );
    clean(
        "proc fill(n: u8) {\n  let plot = n\n  let extent: u8 = plot + 1\n}\nscene S {\n  fill(3)\n  loop { yield }\n}\nstart S\n",
    );
}

/// Under `rom: 32k` there is no save RAM, so a `saved` canvas is refused at
/// its name, as a `saved` var is (08 ▸ D-NO-SAVE-RAM, Revision 1597).
#[test]
fn a_saved_canvas_on_a_cartridge_with_no_save_ram_is_refused() {
    let body = "scene S {\n  loop { yield }\n}\nstart S\n";
    assert_eq!(
        errors(&format!(
            "game G {{ target: dmg, edition: 1, rom: 32k }}\ncanvas pad 128x96 saved\n{body}"
        )),
        ["2:8 D-NO-SAVE-RAM canvas pad is saved, but a rom: 32k cartridge has no save RAM"]
    );
    // Beside a saved var, each at its own name, in source order.
    assert_eq!(
        codes(&format!(
            "game G {{ target: dmg, edition: 1, rom: 32k }}\nvar best: u8 = 0 saved\ncanvas pad 128x96 saved\n{body}"
        )),
        ["D-NO-SAVE-RAM", "D-NO-SAVE-RAM"]
    );
    clean(&format!(
        "game G {{ target: dmg, edition: 1, rom: 32k }}\ncanvas pad 128x96\n{body}"
    ));
}

/// D-BLIT-OUTSIDE-MAP names a canvas as it names a picture (08 Revision
/// 1598): `pad` is 16 tiles wide and 12 tall.
#[test]
fn a_canvas_blitted_past_the_map_is_refused() {
    let src = |stmt: &str| {
        format!("canvas pad 128x96\nscene S {{\n  {stmt}\n  loop {{ yield }}\n}}\nstart S\n")
    };
    assert_eq!(
        errors(&src("blit(pad, 20, 0)")),
        [
            "3:13 D-BLIT-OUTSIDE-MAP canvas pad is 16 tiles wide; blitted from column 20 it runs past the dmg tile map's last column, 31"
        ]
    );
    assert_eq!(
        errors(&src("blit(pad, 0, 21)")),
        [
            "3:16 D-BLIT-OUTSIDE-MAP canvas pad is 12 tiles tall; blitted from row 21 it runs past the dmg tile map's last row, 31"
        ]
    );
    clean(&src("blit(pad, 16, 20)"));
}

/// A `saved` canvas's pixels are what `save` copies and `restore`
/// replaces (04 §8), so their facts read and write the canvas.
#[test]
fn save_and_restore_reach_a_saved_canvas() {
    use ldh_check::{Device, Target};
    let canvas = Target::Device(Device::Canvas);
    let src = |saved: &str| {
        format!(
            "game G {{ target: dmg, edition: 1, sram: 8192 }}\ncanvas pad 8x8{saved}\nproc keep() {{\n  save(0)\n}}\nproc undo() {{\n  let ok = restore(0)\n}}\nscene S {{\n  keep()\n  undo()\n  loop {{ yield }}\n}}\nstart S\n"
        )
    };
    let saved = src(" saved");
    let parses = [ldh_syntax::check("t.ldh", &saved)];
    let c = ldh_check::check(&parses);
    let facts = &c.program.effects;
    assert!(
        facts
            .callable("keep")
            .unwrap()
            .reads()
            .any(|t| *t == canvas)
    );
    assert!(facts.callable("undo").unwrap().writes_target(&canvas));
    // A canvas that is not saved is not in the save record.
    let plain = src("");
    let parses = [ldh_syntax::check("t.ldh", &plain)];
    let c = ldh_check::check(&parses);
    let facts = &c.program.effects;
    assert!(
        !facts
            .callable("keep")
            .unwrap()
            .reads()
            .any(|t| *t == canvas)
    );
    assert!(!facts.callable("undo").unwrap().writes_target(&canvas));
}
