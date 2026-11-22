//! `music rewind` (04 §7a ▸ Music, Revision 1369; 02 Revision 1362; leaf
//! 3AYbrv): a contextual keyword after `music`, as `stop` and `pause` are,
//! which elaborates to `Music::Rewind` and names no song, so a song named
//! `rewind` cannot be played by `music`.

use ldh_ir::ast::{Music, Stmt, StmtKind};

fn checked(src: &str) -> ldh_check::Checked<'static> {
    let p = Box::leak(Box::new([ldh_syntax::check("t.ldh", src)]));
    assert!(p[0].errors().is_empty(), "{src}\n{:?}", p[0].errors());
    ldh_check::check(&p[..])
}

fn errors(c: &ldh_check::Checked<'_>) -> Vec<String> {
    c.diagnostics
        .iter()
        .filter(|d| d.severity == ldh_diag::Severity::Error)
        .map(|d| format!("{}: {}", d.code.name(), d.message))
        .collect()
}

/// Every `music` statement of the start scene's script, in order.
fn musics(c: &ldh_check::Checked<'_>) -> Vec<Music> {
    let stmts: &[Stmt] = &c.typed.scenes[0].script.block;
    stmts
        .iter()
        .filter_map(|s| match &s.kind {
            StmtKind::Music(m) => Some(m.clone()),
            _ => None,
        })
        .collect()
}

const GAME: &str = "game G { target: dmg, edition: 1 }
song tune
scene S {
  music tune
  music pause
  music rewind
  music stop
  loop { yield }
}
start S
";

#[test]
fn music_rewind_elaborates_to_rewind_beside_its_siblings() {
    let c = checked(GAME);
    assert_eq!(errors(&c), Vec::<String>::new());
    let got = musics(&c);
    assert_eq!(got.len(), 4, "{got:?}");
    assert!(matches!(got[0], Music::Play(_)), "{got:?}");
    assert_eq!(got[1..], [Music::Pause, Music::Rewind, Music::Stop]);
}

/// A song named `rewind` is declared as any other, but `music rewind`
/// stays the keyword, as with `stop` and `pause` (02 Revision 1362).
#[test]
fn music_rewind_is_the_keyword_even_beside_a_song_named_rewind() {
    let c = checked(&GAME.replace("song tune\n", "song tune\nsong rewind\n"));
    assert_eq!(errors(&c), Vec::<String>::new());
    assert_eq!(musics(&c)[2], Music::Rewind);
}

/// Without a `song` declared, `music rewind` is still clean: it names
/// nothing.
#[test]
fn music_rewind_names_no_song() {
    let src = "game G { target: dmg, edition: 1 }
scene S {
  music rewind
  loop { yield }
}
start S
";
    let c = checked(src);
    assert_eq!(errors(&c), Vec::<String>::new());
    assert_eq!(musics(&c), [Music::Rewind]);
}
