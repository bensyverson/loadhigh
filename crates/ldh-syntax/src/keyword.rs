//! The reserved words and the words that continue a line (02 ▸ Lexical rules).

/// Never identifiers (02 ▸ Lexical rules: 71 words). Every other keyword is
/// contextual: a keyword only where the grammar expects it.
pub const RESERVED: &[&str] = &[
    "actor", "as", "asm", "await", "back", "break", "const", "continue", "cut", "else", "emit",
    "enum", "event", "every", "false", "fn", "for", "game", "goto", "guard", "hud", "if", "in",
    "inout", "is", "kill", "let", "loop", "map", "match", "menu", "messages", "music", "none",
    "on", "palette", "par", "play", "pool", "proc", "protocol", "race", "raster", "record",
    "repeat", "return", "rng", "saved", "say", "scene", "sfx", "song", "spawn", "sprite", "start",
    "suspend", "table", "task", "test", "text", "tiles", "true", "union", "until", "use", "var",
    "wait", "when", "while", "with", "yield",
];

pub fn is_reserved(word: &str) -> bool {
    RESERVED.contains(&word)
}

/// The reserved words that start a statement and never an expression, so
/// one where a match arm's body stands is D-STATEMENT-IN-ARM, not a name.
pub const STATEMENT_ONLY: &[&str] = &[
    "break", "continue", "cut", "emit", "for", "goto", "guard", "kill", "let", "loop", "music",
    "par", "play", "race", "repeat", "return", "suspend", "text", "var", "wait", "while", "yield",
];

pub fn starts_statement_only(word: &str) -> bool {
    STATEMENT_ONLY.contains(&word)
}

/// Words after which a newline continues the statement, as in Go: `else`,
/// `with` and `finally` (02 ▸ Lexical rules).
pub fn continues_after_word(word: &str) -> bool {
    matches!(word, "else" | "with" | "finally")
}

/// Why `hud` or `messages` cannot be a name: each opens a scene declaration
/// (rulings ▸ Fourteenth round 1).
pub fn scene_decl_reason(word: &str) -> Option<&'static str> {
    match word {
        "hud" => Some("it opens a scene's HUD declaration, hud top 1"),
        "messages" => Some("it opens a scene's message-box declaration, messages rows 4 at row 14"),
        _ => None,
    }
}

/// What system event `word` is, with its handler, where it is one: after
/// `on` each names a built-in handler, so a program event so named could
/// be emitted but never handled (rulings ▸ Eighty-first round 5). Not
/// reserved: each stays an ordinary name elsewhere.
pub fn system_event(word: &str) -> Option<&'static str> {
    match word {
        "press" => Some("button event (on press a)"),
        "release" => Some("button event (on release a)"),
        "hit" => Some("collision event (on hit Walker as w)"),
        _ => None,
    }
}

/// The buttons a `press`, `release`, `hold`, `wait press` or trigger names,
/// and the fields of a button set.
pub const BUTTONS: &[&str] = &["a", "b", "start", "select", "up", "down", "left", "right"];

/// The built-in names whose fields are the buttons, so that after one of
/// them and `.`, `start` is the Start button (rulings ▸ Twenty-third round
/// 3).
pub const BUTTON_SETS: &[&str] = &["held", "pressed", "released"];

/// Where a contextual keyword begins something and a name could also
/// stand (rulings ▸ Twenty-third round 2; 02 ▸ Lexical rules).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum KeywordContext {
    /// The start of a statement, a member or a test statement.
    Statement,
    /// What follows `await`.
    Await,
    /// What follows `wait`.
    Wait,
}

/// Contextual keywords that begin a statement in a block or an owner body,
/// so neither can name a field there.
pub const STATEMENT_WORDS: &[&str] = &["anim", "allow"];

/// What `word` begins in `context`, for D-KEYWORD-AS-NAME; None if it
/// begins nothing there.
pub fn keyword_construct(context: KeywordContext, word: &str) -> Option<&'static str> {
    Some(match (context, word) {
        (KeywordContext::Statement, "anim") => "an anim statement",
        (KeywordContext::Statement, "allow") => "an allow tear block",
        (KeywordContext::Statement, "sprites") => "a scene's sprite setting, sprites cycle",
        (KeywordContext::Statement, "voices") => "a scene's voices setting, voices all",
        (KeywordContext::Statement, "press") => "a test's press statement",
        (KeywordContext::Statement, "hold") => "a test's hold statement",
        (KeywordContext::Statement, "release") => "a test's release statement",
        (KeywordContext::Statement, "tick") => "a test's tick statement",
        (KeywordContext::Statement, "expect") => "a test's expect statement",
        (KeywordContext::Statement, "screen") => "a test's screen statement",
        (KeywordContext::Statement, "set") => "a test's set statement",
        (KeywordContext::Statement, "seed") => "a test's seed statement",
        (KeywordContext::Statement, "sav") => "a test's sav statement",
        (KeywordContext::Statement, "power_cycle") => "a test's power_cycle statement",
        (KeywordContext::Await, "fade") => "a screen fade, await fade out 8",
        (KeywordContext::Await, "dialog") => "a dialog box, await dialog lines",
        (KeywordContext::Wait, "press") => "a button wait, wait press a",
        (KeywordContext::Wait, "release") => "a button wait, wait release a",
        _ => return None,
    })
}

/// D-KEYWORD-AS-NAME's remedy for `anim = …`: `anim` is also every actor's
/// own field (01 ▸ Actor body), which the anim statement sets.
pub const ANIM_ASSIGNED: &str = "to set the actor's animation write anim NAME, without =; a variable of your own needs another name";

/// The `gb` target's registers (the REG terminal).
pub const REGISTERS: &[&str] = &["hl", "de", "bc", "a", "b", "c", "d", "e", "h", "l"];

#[cfg(test)]
mod tests {
    #[test]
    fn the_reserved_list_has_71_words_and_no_repeats() {
        let mut words = super::RESERVED.to_vec();
        words.sort_unstable();
        words.dedup();
        assert_eq!(words.len(), 71);
    }
}
