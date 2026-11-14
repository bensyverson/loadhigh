//! Types a selective import brings from an embedded std module (03 ▸ How
//! `use std.m` resolves, Revision 38's open half): after `use std.grid {
//! Cell, Gridded }`, a written `Cell` is the module's `grid.Cell`, and a kind
//! declared `actor Hero: Gridded` conforms to `grid.Gridded`, so it may be
//! passed where the module's callables take one (leaf 1Kvtb8).

fn diags(src: &str) -> Vec<(String, u32, String)> {
    let parses = [ldh_syntax::check("t.ldh", src)];
    assert!(parses[0].errors().is_empty(), "{:?}", parses[0].errors());
    ldh_check::check(&parses)
        .diagnostics
        .iter()
        // D-CHECKER-GAP stays filtered: a module ldh-std does not embed leaves its members untyped,
        // so fail-closed refuses them (part 12 Revision 65; 03 Revision 136, the backlog). These
        // tests ask about the other codes.
        .filter(|d| d.code != ldh_diag::Code::CheckerGap)
        .map(|d| (d.code.name().to_owned(), d.primary.line, d.message.clone()))
        .collect()
}

#[track_caller]
fn expect(src: &str, code: &str, line: u32, says: &str) {
    let got = diags(src);
    assert!(
        got.iter()
            .any(|(c, l, m)| c == code && *l == line && m.contains(says)),
        "want {code} at :{line} saying `{says}`, got {got:#?}\n{src}"
    );
}

#[track_caller]
fn clean(src: &str) {
    let got = diags(src);
    assert!(got.is_empty(), "want no diagnostics, got {got:#?}\n{src}");
}

const HERO: &str = "use std.grid { Cell, Gridded }\nactor Hero: Gridded 16x16 {\n  cell: Cell = Cell(x: 1, y: 1)\n";

#[test]
fn a_kind_conforming_to_an_imported_protocol_is_the_modules_conformer() {
    clean(&format!(
        "{HERO}  every frame {{ grid.face(self, Dir.left) }}\n}}\n"
    ));
}

#[test]
fn a_kind_conforming_to_no_grid_protocol_is_still_refused() {
    let src = "use std.grid { Cell }\nactor Rock 16x16 {\n  cell: Cell = Cell(x: 1, y: 1)\n  every frame { grid.face(self, Dir.left) }\n}\n";
    expect(
        src,
        "D-TYPE-MISMATCH",
        4,
        "expected grid.Gridded in argument mover of grid.face",
    );
}

#[test]
fn an_imported_written_type_is_the_modules_type() {
    let src = "use std.grid { Cell }\nvar c: Cell = Cell(x: 1, y: 2)\nproc p() {\n  let b: bool = c.x\n}\n";
    expect(src, "D-TYPE-MISMATCH", 4, "found i8");
    let src = "use std.grid { Cell }\nvar c: Cell = 3\n";
    expect(src, "D-TYPE-MISMATCH", 2, "grid.Cell");
}

#[test]
fn a_conformer_missing_an_imported_protocols_field_is_refused() {
    let src = "use std.grid { Gridded }\nactor Rock: Gridded 16x16 {\n  hp: u8 = 1\n}\n";
    expect(src, "D-PROTOCOL-FIELD-MISSING", 2, "cell");
}

#[test]
fn a_cell_passed_by_value_beside_its_writer_is_exclusivity() {
    // `grid.place` writes `Gridded.cell` (03 ▸ Parameters: a place the
    // callee can write is not also passed by value).
    let src = format!("{HERO}  every frame {{ grid.place(self, cell) }}\n}}\n");
    expect(&src, "D-EXCLUSIVITY", 4, "cell is passed beside it");
}

#[test]
fn a_name_from_a_module_ldh_std_does_not_embed_stays_untyped() {
    clean(
        "use std.topdown { Talkable }\nactor Npc: Talkable 16x16 {\n  hp: u8 = 1\n}\nvar t: Talkable? = none\n",
    );
}
