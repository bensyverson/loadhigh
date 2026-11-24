//! Review rv189's probes of 5bb84faa (a shown text's 8-level limit).
//! Names carry the `rv189-` prefix: must_agree's work folder is shared by
//! name.

use crate::rv114_probes::{must_agree, ticks};

/// `depth` stored texts: `t1` holds `AB{n}`, each `tk` a letter and
/// `{t(k-1)}`.
fn nested_vars(depth: usize) -> String {
    // More than 30 cells, which text_cells asks for.
    let mut vars = format!(
        "var n: u8 = 7\nvar t1: text = \"{}{{n}}\"\n",
        "AB".repeat(20)
    );
    for k in 2..=depth {
        let c = char::from(b'C' + k as u8);
        vars += &format!("var t{k}: text = \"{c}{{t{}}}\"\n", k - 1);
    }
    vars
}

fn agrees(name: &str, src: &str) {
    must_agree(name, src, &ticks(5));
    if let Some(d) = crate::text_cells::cell_differences(&format!("{name}-cells"), src, 5) {
        assert!(d.is_empty(), "{name}: {}", d.join("\n"));
    }
}

/// Eight deep, shown by name (`text t8 at`): the interpreter shows all 8
/// levels; the ROM must too.
#[test]
fn rv189_eight_nested_texts_shown_by_name_agree() {
    let src = format!(
        "game Rv189Text {{ target: dmg, edition: 1 }}\n{}scene S {{\n  wait 1\n  text t8 at (0, 0)\n  loop {{ yield }}\n}}\nstart S\n",
        nested_vars(8)
    );
    agrees("rv189-name8", &src);
}

/// Eight deep through a text array's element at the second level.
#[test]
#[ignore = "pre-release: oracle sample, one full-path smoke per module stays warm"]
fn prerelease_rv189_eight_nested_texts_through_an_array_element_agree() {
    let vars = nested_vars(8)
        .replace(
            "var t2: text = \"E{t1}\"\n",
            "var ts: text[2] = [\"E{t1}\", \"Z\"]\n",
        )
        .replace("{t2}", "{ts[0]}");
    assert!(vars.contains("ts[0]"), "{vars}");
    let src = format!(
        "game Rv189Text {{ target: dmg, edition: 1 }}\n{vars}scene S {{\n  wait 1\n  text \"{{t8}}\" at (0, 0)\n  loop {{ yield }}\n}}\nstart S\n"
    );
    agrees("rv189-arr8", &src);
}
