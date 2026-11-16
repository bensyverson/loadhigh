//! Review rv132's probes of the inline sfx tone's checker (03 ▸ An `sfx`
//! declared inline; 04 §7a ▸ An inline tone): a note word that is also a
//! declared name.

use ldh_diag::Severity;
use ldh_ir::ast::{AssetData, Tone};

fn tone(src: &str) -> Tone {
    let parse = ldh_syntax::check("t.ldh", src);
    assert!(parse.errors().is_empty(), "{:?}", parse.errors());
    let files: &'static [ldh_syntax::Parse] = Box::leak(Box::new([parse]));
    let checked = ldh_check::check(files);
    let errs: Vec<_> = checked
        .diagnostics
        .iter()
        .filter(|d| d.severity == Severity::Error)
        .collect();
    assert!(errs.is_empty(), "{errs:?}");
    let typed = checked.runnable().expect("runnable");
    match typed.assets.iter().find(|a| a.name == "blip").unwrap().data {
        AssetData::Tone(t) => t,
        ref other => panic!("{other:?}"),
    }
}

/// A note word is a note even where a declaration takes its spelling.
#[test]
fn rv132_a_note_word_that_is_a_declared_name() {
    let t = tone(
        "game G { target: dmg, edition: 1 }\nlet E6: u8 = 3\nvar A6: u8 = 0\nsfx blip: tone E6 to A6 for 4\nscene S {\n  A6 = E6\n  play blip\n  loop { yield }\n}\nstart S\n",
    );
    assert_eq!((t.from, t.to, t.ticks), (64, 69, 4));
}
