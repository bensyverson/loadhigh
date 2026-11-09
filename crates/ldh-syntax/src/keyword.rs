//! The reserved words and the words that continue a line (02 ▸ Lexical rules).

/// Never identifiers (02 ▸ Lexical rules: 69 words). Every other keyword is
/// contextual: a keyword only where the grammar expects it.
pub const RESERVED: &[&str] = &[
    "actor", "as", "asm", "await", "back", "break", "const", "continue", "cut", "else", "emit",
    "enum", "every", "false", "fn", "for", "game", "goto", "hud", "if", "in", "inout", "is",
    "kill", "let", "loop", "map", "match", "menu", "messages", "music", "none", "on", "palette",
    "par", "play", "pool", "proc", "protocol", "race", "raster", "record", "repeat", "return",
    "rng", "saved", "say", "scene", "sfx", "song", "spawn", "sprite", "start", "suspend", "table",
    "task", "test", "text", "tiles", "true", "union", "until", "use", "var", "wait", "when",
    "while", "with", "yield",
];

pub fn is_reserved(word: &str) -> bool {
    RESERVED.contains(&word)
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

/// The buttons a `press`, `release`, `hold`, `wait press` or trigger names.
pub const BUTTONS: &[&str] = &["a", "b", "start", "select", "up", "down", "left", "right"];

/// The `gb` target's registers (ldh.lark's REG).
pub const REGISTERS: &[&str] = &["hl", "de", "bc", "a", "b", "c", "d", "e", "h", "l"];

#[cfg(test)]
mod tests {
    #[test]
    fn the_reserved_list_has_69_words_and_no_repeats() {
        let mut words = super::RESERVED.to_vec();
        words.sort_unstable();
        words.dedup();
        assert_eq!(words.len(), 69);
    }
}
