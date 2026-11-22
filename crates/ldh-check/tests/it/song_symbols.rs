//! D-SONG-SYMBOL (08 Revision 1389; review rv245 F1, leaf `RHib5L`):
//! gbcli's song source exports `song_NAME` and its `_TIMER` and `_TMA`
//! (ldh-ir lir/songs.rs ▸ Song::symbols_of), so a song whose symbols
//! another song's meet is refused at its name, before rgblink would stop
//! the build on the symbol defined twice.

use ldh_diag::{Code, Diagnostic};

fn diagnostics(src: &str) -> Vec<Diagnostic> {
    let parses = [ldh_syntax::check("t.ldh", src)];
    assert!(parses[0].errors().is_empty(), "{:?}", parses[0].errors());
    ldh_check::check(&parses).diagnostics
}

fn errors(src: &str) -> Vec<Diagnostic> {
    diagnostics(src)
        .into_iter()
        .filter(|d| d.severity == ldh_diag::Severity::Error)
        .collect()
}

fn songs(names: &[&str]) -> String {
    let mut s: String = names.iter().map(|n| format!("song {n}\n")).collect();
    s.push_str("scene Play {\n  wait 1\n}\nstart Play\n");
    s
}

#[test]
fn a_song_named_for_another_songs_timer_is_refused_at_its_name() {
    let d = errors(&songs(&["a", "a_TIMER"]));
    assert_eq!(d.len(), 1, "{d:#?}");
    assert_eq!(d[0].code, Code::SongSymbol);
    assert_eq!(
        d[0].message,
        "song a_TIMER would define song_a_TIMER for gbcli, as song a does"
    );
    assert_eq!((d[0].primary.line, d[0].primary.col), (2, 6));
    assert_eq!(d[0].secondary.len(), 1, "{:#?}", d[0]);
    assert_eq!(d[0].secondary[0].span.line, 1);
    assert_eq!(d[0].secondary[0].message, "song a defines song_a_TIMER");
    assert!(d[0].fixes.is_empty());
}

/// The later song is the one refused, whichever defines the symbol as its
/// descriptor.
#[test]
fn the_later_song_is_refused_whichever_comes_first() {
    let d = errors(&songs(&["a_TMA", "a"]));
    assert_eq!(d.len(), 1, "{d:#?}");
    assert_eq!(
        d[0].message,
        "song a would define song_a_TMA for gbcli, as song a_TMA does"
    );
    assert_eq!(d[0].primary.line, 2);
}

#[test]
fn each_meeting_song_is_reported_once() {
    let d = errors(&songs(&["a", "a_TIMER", "a_TMA", "a_TIMER_TMA"]));
    let names: Vec<&str> = d.iter().map(|d| d.message.as_str()).collect();
    assert_eq!(d.len(), 3, "{names:#?}");
    assert!(names[0].starts_with("song a_TIMER "), "{names:?}");
    assert!(names[1].starts_with("song a_TMA "), "{names:?}");
    assert!(names[2].starts_with("song a_TIMER_TMA "), "{names:?}");
}

/// Symbols are case-sensitive, and only a song's own suffixes meet.
#[test]
fn songs_whose_symbols_differ_check_clean() {
    for names in [
        &["a", "b_TIMER"][..],
        &["a", "a_timer"],
        &["a", "a_TIMERS"],
        &["a_TIMER", "b"],
        &["tune"],
    ] {
        let d = errors(&songs(names));
        assert!(d.is_empty(), "{names:?}: {d:#?}");
    }
}

/// Two songs of one name are the duplicate name's alone.
#[test]
fn two_songs_of_one_name_are_not_this_codes() {
    let d = errors(&songs(&["a", "a"]));
    assert!(d.iter().all(|d| d.code != Code::SongSymbol), "{d:#?}");
    assert!(!d.is_empty(), "{d:#?}");
}

/// Beside another error the refusal still stands.
#[test]
fn the_refusal_stands_beside_another_error() {
    let mut src = songs(&["a", "a_TIMER"]);
    src.push_str("var n: u8 = 300\n");
    let d = diagnostics(&src);
    assert!(d.iter().any(|d| d.code == Code::SongSymbol), "{d:#?}");
}
