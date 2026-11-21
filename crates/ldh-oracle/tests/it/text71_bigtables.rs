//! Leaf jhPZgQ (4): a table past 256 rows read at a computed row (03 ▸
//! Tables; 06 Revision 1135): its row is a `u16`, and the value cursor
//! moves on by the row times the row's bytes, as for a table of fewer rows
//! (table_rows.rs). Names carry the `bt71-` prefix: must_agree's work
//! folder is shared by name.

use crate::rv114_probes::{must_agree, ticks};

/// A 300-row table read at a `u16` row that walks past 256, by a subscript,
/// through each column.
fn source() -> String {
    let rows: Vec<String> = (0..300u32)
        .map(|i| format!("  {} {}", i % 251, (i * 7919) % 65536))
        .collect();
    format!(
        r#"game Bt71Big {{ target: dmg, edition: 1 }}
record R {{ a: u8, b: u16 }}
table big: R (a, b) {{
{}
}}
var k: u16 = 250
var ra: u8 = 0
var rb: u16 = 0
scene S {{
  every frame {{
    ra = big[k].a
    rb = big[k].b
    k = (k + 13) % 300
  }}
}}
start S
"#,
        rows.join("\n")
    )
}

#[test]
fn a_table_past_256_rows_reads_at_a_computed_row() {
    must_agree("bt71-big", &source(), &ticks(12));
}
