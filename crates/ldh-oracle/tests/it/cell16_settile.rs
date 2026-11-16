//! Leaf BO2BZy (review rv141 F2): `settile` on a `cell 16` ram map
//! queues the cell's two tile rows, two entries of two bytes, kind k
//! showing first + 4k onward (ldh-interp assets.rs ▸ queue_cell; ldh-gb
//! maps.asm ▸ MapSetTile16), as the scene start's picture draws it
//! (MapPictureRow16). rv141_probes.rs holds the review's case; these reach
//! the hardware map's right and bottom edges, check the bytes the ROM
//! lands against the picture's own, and the refusal one cell past the
//! hardware map.

use gbcli_protocol::{Op, ReadArgs};
use ldh_ir::Input;
use ldh_oracle::gbcli::{Plan, Serve, Symbols, run_rom};

use crate::built_roms::build;
use crate::rv114_probes::{must_agree, ticks};
use crate::support::{gbcli, workdir};

/// A 16 by 16 `cell 16` map, the hardware map's whole 32 by 32 tiles:
/// coins along the top row and at the second row's start, else empty; at
/// tick 2 the four corner cells and eight inside are set, 12 cells of 14
/// (two entries of 2 + E), a group of 8 + 168 over B = 170, so the
/// charges show in the backlog as well as the bytes in the cells.
fn edges() -> String {
    let mut rows = vec!["o".repeat(16), format!("o{}", ".".repeat(15))];
    rows.resize(16, ".".repeat(16));
    format!(
        r#"game Cell16Edges {{ target: dmg, edition: 1 }}
tiles t (empty, coin, wall)
map lv cell 16 ram legend {{ '.': empty, 'o': coin, '#': wall }} """
{}
"""
var n: u8 = 0
var c: i16 = 15
var k: i16 = 0
scene Level allow tear {{
  map lv
  every frame {{
    n += 1
    if n == 2 {{
      settile(lv, 15, 15, t.coin)
      settile(lv, 0, 15, t.coin)
      settile(lv, c, 0, t.empty)
      settile(lv, 0, 0, t.empty)
      settile(lv, 7, 8, t.wall)
      k = 3
      while k < 10 max 7 {{
        settile(lv, k, 10, t.wall)
        k += 1
      }}
    }}
  }}
}}
start Level
"#,
        rows.join("\n")
    )
}

#[test]
fn settiles_at_the_hardware_maps_edges_agree() {
    must_agree("cell16edges", &edges(), &ticks(8));
}

/// A map cell's column and row.
type Cell = (u16, u16);

/// The four bytes of cell (`cx`, `cy`) in the first hardware map.
fn cell_addresses(cx: u16, cy: u16) -> [u16; 4] {
    let at = 0x9800 + 64 * cy + 2 * cx;
    [at, at + 1, at + 32, at + 33]
}

#[test]
fn a_set_cell_lands_the_tiles_the_picture_draws() {
    let Some(bin) = gbcli() else {
        eprintln!("skipped: no gbcli (set LDH_GBCLI)");
        return;
    };
    let name = "cell16tiles";
    let source = edges();
    let parses = vec![ldh_syntax::check(&format!("{name}.ldh"), &source)];
    let checked = ldh_check::check(&parses);
    let lir = crate::built_roms::optimized(ldh_lower::lower(&checked).expect("lowers"));
    let first = lir.maps[0].first_tile;
    let asm = ldh_gb::emit(&lir).expect("emits");
    let work = workdir("cell16-settile", name);
    let Some(rom) = build(&bin, &work, name, &asm) else {
        return;
    };
    let layout = ldh_lower::layout_map(&lir);
    let sym = std::fs::read_to_string(rom.with_extension("sym")).unwrap();
    let plan = Plan::new(&layout, &Symbols::parse(&sym)).unwrap();
    let mut serve = Serve::start(&bin, &work, Some((name, &rom))).unwrap();
    let input = Input {
        ticks: 8,
        keys: Vec::new(),
        pokes: Vec::new(),
    };
    run_rom(&mut serve, &plan, &input).unwrap();
    // Each set cell, the kind it was set to, and a cell of that kind the
    // picture drew (or None for wall, which no cell started as).
    let cells: [(Cell, u8, Option<Cell>); 5] = [
        ((15, 15), 1, Some((1, 0))),
        ((0, 15), 1, Some((0, 1))),
        ((15, 0), 0, Some((1, 1))),
        ((0, 0), 0, Some((2, 2))),
        ((7, 8), 2, None),
    ];
    let reads = cells
        .iter()
        .flat_map(|&((cx, cy), _, like)| {
            let like = like.map_or([0x9800; 4], |(x, y)| cell_addresses(x, y));
            cell_addresses(cx, cy).into_iter().chain(like)
        })
        .map(|a| format!("u8[${a:04X}]"))
        .collect();
    let body = serve
        .call(Op::Read(ReadArgs {
            reads,
            since: None,
            allow_uninit: false,
        }))
        .unwrap();
    let bytes: Vec<u8> = body
        .reads
        .unwrap()
        .into_iter()
        .map(|r| r.value.expect("a map byte") as u8)
        .collect();
    for (i, ((cx, cy), kind, like)) in cells.iter().enumerate() {
        let got = &bytes[8 * i..8 * i + 4];
        let base = first.wrapping_add(4 * kind);
        let want = [base, base + 1, base + 2, base + 3];
        assert_eq!(got, want, "cell ({cx}, {cy}) set to kind {kind}");
        if like.is_some() {
            assert_eq!(
                got,
                &bytes[8 * i + 4..8 * i + 8],
                "cell ({cx}, {cy}) as the picture draws its kind"
            );
        }
    }
}

/// Column 16 of a `cell 16` map is tiles 32 and 33, past the hardware
/// map: the interpreter stops it (the camera streamer's ring), so the
/// backend must not build it.
#[test]
fn a_settile_one_cell_past_the_hardware_map_is_refused() {
    let wide = ".".repeat(18);
    let src = format!(
        r#"game Cell16Wide {{ target: dmg, edition: 1 }}
tiles t (empty, coin)
map lv cell 16 ram legend {{ '.': empty, 'o': coin }} """
{wide}
{wide}
"""
scene Level {{
  map lv
  settile(lv, 16, 0, t.coin)
  loop {{ yield }}
}}
start Level
"#
    );
    let parses = vec![ldh_syntax::check("cell16wide.ldh", &src)];
    assert!(parses[0].errors().is_empty(), "{:?}", parses[0].errors());
    let checked = ldh_check::check(&parses);
    assert!(
        !checked
            .diagnostics
            .iter()
            .any(|d| d.severity == ldh_diag::Severity::Error),
        "the checker accepts it"
    );
    let input = Input::from_json(&ticks(3)).unwrap();
    let stop = format!(
        "{:?}",
        ldh_interp::trace(&checked, &input).expect_err("the interpreter stops it")
    );
    assert!(stop.contains("hardware"), "{stop}");
    let built = ldh_lower::lower(&checked)
        .map(crate::built_roms::optimized)
        .map_err(|e| e.to_string())
        .and_then(|l| ldh_gb::emit(&l).map_err(|e| e.to_string()));
    assert!(
        built.is_err(),
        "the backend builds what the interpreter stops"
    );
}
