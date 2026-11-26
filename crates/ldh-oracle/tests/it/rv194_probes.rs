//! Review rv194's probes of commit 0380822c (leaf RcpyGL: integer text
//! holes of every type and format on the ROM): the shapes text_ints.rs
//! leaves out, each built, run and compared with the interpreter by trace
//! and by map cell. Names carry the `rv194-` prefix: the work folders are
//! shared by name.

use crate::rv114_probes::{must_agree, ticks};
use crate::text_cells::cell_differences;
use crate::text_waits::{box_series, input};

/// The glyphs `source`'s built ROM holds in the background map after
/// `ticks` ticks, `len` cells from row `row`'s first, read past the
/// screen's 20 columns (a 128-glyph text runs along the map's 32-cell
/// rows), each cell decoded through the game font; None when it skips.
fn rom_map_text(name: &str, source: &str, ticks_n: u32, row: u16, len: u32) -> Option<String> {
    use gbcli_protocol::{Op, ReadArgs};
    use ldh_oracle::gbcli::{Plan, Serve, Symbols, run_rom};
    let bin = crate::support::gbcli()?;
    let parses = vec![ldh_syntax::check(&format!("{name}.ldh"), source)];
    let checked = ldh_check::check(&parses);
    let lir = crate::built_roms::optimized(ldh_lower::lower(&checked).expect("lowers"));
    let asm = ldh_gb::emit(&lir).expect("emits");
    let work = crate::support::workdir("rv194-map", name);
    let rom = crate::built_roms::build(&bin, &work, name, &asm)?;
    let layout = ldh_lower::layout_map(&lir);
    let sym = std::fs::read_to_string(rom.with_extension("sym")).unwrap();
    let plan = Plan::new(&layout, &Symbols::parse(&sym)).unwrap();
    let mut serve = Serve::start(&bin, &work, Some((name, &rom))).unwrap();
    let input = ldh_ir::Input::from_json(&ticks(ticks_n)).unwrap();
    run_rom(&mut serve, &plan, &input).unwrap();
    let base = 0x9800 + 32 * u32::from(row);
    let reads = (0..len).map(|i| format!("u8[${:04X}]", base + i)).collect();
    let body = serve
        .call(Op::Read(ReadArgs {
            reads,
            since: None,
            allow_uninit: false,
        }))
        .unwrap();
    Some(
        body.reads
            .unwrap()
            .into_iter()
            .map(|r| r.value.expect("a map byte") as u8)
            .map(|g| {
                if g == ldh_ir::lir::BLANK_TILE {
                    ' '
                } else {
                    lir.font[usize::from(g - ldh_ir::lir::FIRST_GLYPH)]
                }
            })
            .collect(),
    )
}

/// The holes of a stored text that has less room than their widest cells
/// (textstore.asm ▸ TsDry), which land past the screen's 20 columns where
/// cell_differences cannot see them: read from the map and checked
/// against 03 ▸ Formats by hand.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_the_dry_run_holes_show_their_digits() {
    let fill = "ABCDEFGHIJKLMNOPQRSTUVWXYZ";
    let lit = |n: usize| -> String { fill.chars().cycle().take(n).collect() };
    let src = format!(
        "game Rv194Dry2 {{ target: dmg, edition: 1 }}\nvar u: u32 = 5\nvar s: i32 = -3\nvar t: i16 = -7\n\
         var two: text = \"{}{{s:05}}\"\nvar three: text = \"{}{{t:+}}{{u:+}}\"\n\
         scene S {{\n  wait 1\n  text two at (0, 0)\n  wait 2\n  text three at (0, 8)\n  \
         loop {{ yield }}\n}}\nstart S\n",
        lit(123),
        lit(124)
    );
    must_agree("rv194-dry2", &src, &ticks(9));
    let Some(two) = rom_map_text("rv194-dry2-two", &src, 7, 0, 128) else {
        return;
    };
    assert_eq!(two, format!("{}-0003", lit(123)));
    let three = rom_map_text("rv194-dry2-three", &src, 7, 8, 128).unwrap();
    assert_eq!(three, format!("{}-7+5", lit(124)));
}

/// text_ints.rs ▸ a_text_of_128_glyphs_with_wide_holes_agrees compares
/// the screen's 20 columns, which see 2 of `{e}`'s 10 glyphs and 5 of
/// `{f}`'s 11; the whole 128 cells, read from the map.
#[test]
fn a_128_glyph_text_holds_every_digit_of_its_wide_holes() {
    let fill = "ABCDEFGHIJKLMNOPQRSTUVWXYZ";
    let lit = |n: usize| -> String { fill.chars().cycle().take(n).collect() };
    let show = format!("{}{{e}}{}{{f}}{}", lit(50), lit(30), lit(27));
    let src = format!(
        "game Rv194Wide {{ target: dmg, edition: 1 }}\n{VARS}scene S {{\n  wait 1\n  text \"{show}\" at (0, 0)\n  loop {{ yield }}\n}}\nstart S\n"
    );
    let Some(got) = rom_map_text("rv194-wide", &src, 5, 0, 128) else {
        return;
    };
    assert_eq!(
        got,
        format!("{}4294967295{}-2147483648{}", lit(50), lit(30), lit(27))
    );
}

fn agree(name: &str, src: &str, n: u32) {
    must_agree(name, src, &ticks(n + 3));
    if let Some(d) = cell_differences(&format!("{name}-cells"), src, n) {
        assert!(d.is_empty(), "{name}: {}", d.join("\n"));
    }
}

const VARS: &str = "var b: i8 = -128\nvar b1: i8 = -1\nvar a: u8 = 200\nvar c: u16 = 65535\n\
var d: i16 = -32768\nvar e: u32 = 4294967295\nvar f: i32 = -2147483648\nvar g: i32 = 7\n\
var x: u8 = 3\n";

/// Holes of a cast or an arithmetic expression: the operand is widened
/// (sign-extended from an `i8`, zero-extended from a `u8`) into a hole of
/// another type before TextInt reads it.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_holes_of_casts_and_expressions_agree() {
    let src = format!(
        "game Rv194Casts {{ target: dmg, edition: 1 }}\n{VARS}scene S {{\n  wait 1\n  \
         text \"{{b as i32}}|{{b1 as i16:+}}|{{a as i16:05}}\" at (0, 0)\n  \
         text \"{{(c as i32) - 70000}}|{{d as i32:+}}\" at (0, 1)\n  \
         text \"{{(b as i16) * 2:07}}|{{g - 9:+}}|{{e - 1:012}}\" at (0, 2)\n  \
         text \"{{f + 1}}|{{f + 1:+}}\" at (0, 3)\n  loop {{ yield }}\n}}\nstart S\n"
    );
    agree("rv194-casts", &src, 4);
}

/// Holes of constants in a scene's own text: top-level `let`s of each
/// signed width at their extremes and a literal, which reach TextInt as
/// immediates or fold into the literal.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_constant_holes_in_a_scene_text_agree() {
    let src = "game Rv194Imm { target: dmg, edition: 1 }\nlet K: i32 = -2147483648\nlet M: u32 = 4294967295\n\
let N: i8 = -128\nlet P: i16 = -32768\nlet Z: i32 = 0\n\
scene S {\n  wait 1\n  text \"{K}|{K:+}|{M:+}\" at (0, 0)\n  text \"{N:05}|{P:+}|{Z:+}|{Z:03}\" at (0, 1)\n  \
let loc: i32 = K + 1\n  text \"{loc:012}|{M - 1:011}\" at (0, 2)\n  loop { yield }\n}\nstart S\n";
    agree("rv194-imm", src, 4);
}

/// A text placed at a column known only when it runs (textplace.asm), and
/// `center` of a text with integer holes, whose width is known only then.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_placed_and_centered_integer_holes_agree() {
    let src = format!(
        "game Rv194Placed {{ target: dmg, edition: 1 }}\n{VARS}scene S {{\n  wait 1\n  \
         text \"{{f}}|{{b:+}}\" at (x, 0)\n  center(\"{{d:+}} {{e:011}}\", 2)\n  \
         center(\"{{b1:03}}\", 4)\n  text \"{{g:04}}\" at (x + 2, 6)\n  loop {{ yield }}\n}}\nstart S\n"
    );
    agree("rv194-placed", &src, 4);
}

/// A proc's locals and parameters of every signed width in holes, the
/// values computed there (a frame slot, not a fixed address), shown twice
/// in one text so a clobbered register would show in the second.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_locals_and_parameters_in_holes_agree() {
    let src = "game Rv194Locals { target: dmg, edition: 1 }\nvar k: u8 = 0\n\
proc show(v: i32, w: i16, y: i8, r: u8) {\n  let z: i32 = v * -3\n  let q: u32 = 4000000000\n  \
text \"{v:+}{z:012}{v}{y}\" at (0, r)\n  text \"{w:06}{y:+}{q}{w}{z}\" at (0, r + 1)\n}\n\
scene S {\n  wait 1\n  show(-700000000, -32767, -128, 0)\n  wait 1\n  show(5, 99, 127, 3)\n  wait 1\n  \
show(0, 0, 0, 6)\n  loop { yield }\n}\nstart S\n";
    agree("rv194-locals", src, 7);
}

/// An actor's own `i32` and `i16` fields shown by its script, two actors
/// in a pool each at its own row.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_actor_fields_in_holes_agree() {
    let src = "game Rv194Actors { target: dmg, edition: 1 }\n\
actor A 8x8 {\n  v: i32 = 0\n  w: i16 = 0\n  r: u8 = 0\n  wait 1\n  \
text \"{v:+}|{w:05}|{v}|{w:+}\" at (0, r)\n  loop { yield }\n}\npool As: A[2]\n\
scene S {\n  spawn A(v: -2147483648, w: -9, r: 1) in As\n  spawn A(v: 2147483647, w: 32767, r: 4) in As\n  \
loop { yield }\n}\nstart S\n";
    agree("rv194-actors", src, 5);
}

/// A scene's `for` over a pool shows each member's fields, two holes of
/// the member after a TextInt (which kills HL), at a row it reads.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_walk_over_a_pool_shows_member_fields() {
    let src = "game Rv194Walk { target: dmg, edition: 1 }\n\
actor A 8x8 {\n  v: i32 = 0\n  w: i16 = 0\n  r: u8 = 0\n  loop { yield }\n}\npool As: A[3]\n\
scene S {\n  spawn A(v: -2147483648, w: -9, r: 1) in As\n  spawn A(v: 2147483647, w: 32767, r: 4) in As\n  \
spawn A(v: -1, w: -32768, r: 7) in As\n  wait 1\n  for m in As {\n    text \"{m.v:+}|{m.w:05}|{m.v}|{m.w:+}\" at (0, m.r)\n    wait 1\n  }\n  \
loop { yield }\n}\nstart S\n";
    agree("rv194-walk", src, 7);
}

/// A top-level stored text whose holes are constants drawn into its
/// literal at build time (text_statics.rs ▸ int_shown), beside `var`s
/// read when shown.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_constant_holes_in_a_top_level_text_agree() {
    let src = format!(
        "game Rv194Consts {{ target: dmg, edition: 1 }}\n{VARS}let K: i32 = -2147483648\nlet M: u32 = 4294967295\n\
         let N: i8 = -5\nlet P: i16 = 300\n\
         var msg: text = \"{{K}}|{{K:+}}|{{M:+}}\"\nvar msg2: text = \"{{N:04}}|{{N:+}}|{{P:+}}|{{P:07}}|{{b:+}}\"\n\
         scene S {{\n  wait 1\n  text msg at (0, 0)\n  text msg2 at (0, 2)\n  loop {{ yield }}\n}}\nstart S\n"
    );
    agree("rv194-consts", &src, 4);
}

/// A stored text whose integer hole has less room than its widest cells
/// but enough for what it shows: textstore.asm ▸ TsDry writes it into the
/// stack to count its cells, then copies it (118 glyphs of literal, a
/// `u32` hole showing one glyph, widest 10; an `i32` showing two, with a
/// zero-padded width).
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_stored_integer_hole_near_the_buffers_end_agrees() {
    let fill = "ABCDEFGHIJKLMNOPQRSTUVWXYZ";
    let lit = |n: usize| -> String { fill.chars().cycle().take(n).collect() };
    let src = format!(
        "game Rv194Dry {{ target: dmg, edition: 1 }}\nvar u: u32 = 5\nvar s: i32 = -3\nvar t: i16 = -7\n\
         var one: text = \"{}{{u}}\"\nvar two: text = \"{}{{s:05}}\"\nvar three: text = \"{}{{t:+}}{{u:+}}\"\n\
         scene S {{\n  wait 1\n  text one at (0, 0)\n  wait 2\n  text two at (0, 7)\n  wait 2\n  text three at (0, 14)\n  \
         loop {{ yield }}\n}}\nstart S\n",
        lit(118),
        lit(123),
        lit(124)
    );
    agree("rv194-dry", &src, 9);
}

/// A `say` at its default speed shows an integer hole a glyph at a time.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_a_typed_out_say_shows_integers() {
    let src = format!(
        "game Rv194Typed {{ target: dmg, edition: 1 }}\n{VARS}scene S {{\n  messages rows 3 at row 12\n  wait 1\n  \
         await say \"{{f}} {{e:+}} {{b:05}}\"\n  loop {{ yield }}\n}}\nstart S\n"
    );
    must_agree("rv194-typed", &src, &input(60, &[]));
    if let Some(d) = box_series("rv194-typedcells", &src, &[], &[4, 9, 15, 22, 30, 45], 12) {
        assert!(d.is_empty(), "{}", d.join("\n"));
    }
}
