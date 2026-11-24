//! Review rv211's probes of 79c1f08d (textvar.asm's VtRun fast path).
//! Each runs `ldh test --on both` on a game folder holding a font, so a
//! screen after each tick must match the interpreter's.

use std::path::{Path, PathBuf};
use std::process::Command;

use crate::rv102_probes::gbcli;

/// `a` to `h` 1 to 8 px wide, `1`, `2` 1 and 2 px, `H`, `I`, a 3 px space,
/// and ▼; `extra` glyph blocks follow.
pub(crate) fn font(extra: &str) -> String {
    let mut s = String::from("name: talk\n");
    for i in 0..8u8 {
        let w = usize::from(i) + 1;
        s.push_str(&format!("\n'{}':\n", char::from(b'a' + i)));
        for r in 0..8u8 {
            let bits = (0x9D ^ r.wrapping_mul(37) ^ i.wrapping_mul(11)) | 0x80;
            let row: String = (0..w)
                .map(|x| {
                    if x + 1 == w || bits & (0x80 >> x) != 0 {
                        '@'
                    } else {
                        '.'
                    }
                })
                .collect();
            s.push_str(&format!("    {row}\n"));
        }
    }
    let mut block = |key: &str, row: &str| {
        s.push_str(&format!("\n{key}:\n"));
        for _ in 0..8 {
            s.push_str(&format!("    {row}\n"));
        }
    };
    block("u+0020", "...");
    block("'H'", "@...@.");
    block("'I'", "@.");
    block("'1'", "@");
    block("'2'", "@@");
    block("'\u{25BC}'", ".@@@@@@.");
    s.push_str(extra);
    s
}

pub(crate) fn folder(name: &str, font: &str, source: &str) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join("rv211")
        .join(name);
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("assets/fonts")).unwrap();
    std::fs::create_dir_all(dir.join(".gbcli")).unwrap();
    std::fs::write(dir.join("assets/fonts/talk.yaff"), font).unwrap();
    std::fs::write(dir.join("f.ldh"), source).unwrap();
    dir
}

fn ldh(name: &str, font: &str, source: &str, args: &[&str]) -> Option<(Option<i32>, String)> {
    let bin = gbcli()?;
    let dir = folder(name, font, source);
    let o = Command::new(env!("CARGO_BIN_EXE_ldh"))
        .args(args)
        .current_dir(&dir)
        .env("LDH_GBCLI", &bin)
        .output()
        .unwrap();
    let out = format!(
        "{}{}",
        String::from_utf8_lossy(&o.stdout),
        String::from_utf8_lossy(&o.stderr)
    );
    Some((o.status.code(), out))
}

pub(crate) fn agrees(name: &str, font: &str, source: &str) {
    let Some((code, out)) = ldh(
        name,
        font,
        source,
        &["test", "f.ldh", "--on", "both", "--json"],
    ) else {
        eprintln!("skipped: no gbcli (set LDH_GBCLI)");
        return;
    };
    assert_eq!(code, Some(0), "{out}");
    let v: serde_json::Value =
        serde_json::from_str(out.trim()).unwrap_or_else(|e| panic!("{e}: {out}"));
    let tests = v["result"]["tests"].as_array().unwrap();
    assert!(!tests.is_empty(), "{v}");
    for t in tests {
        assert_eq!(t["status"], "pass", "{v}");
        assert_eq!(t["rom"]["status"], "pass", "{v}");
    }
}

pub(crate) fn game(body: &str, test: &str) -> String {
    format!(
        "game F {{ target: dmg, edition: 1 }}
font talk variable from \"assets/fonts/talk.yaff\"
var done: u8 = 0
{body}
start S
test T \"rv211\" {{
{test}}}
"
    )
}

pub(crate) fn screens(tag: &str, n: u32) -> String {
    (0..n)
        .map(|i| format!("  tick 1\n  screen \"{tag}{i}.png\"\n"))
        .collect()
}

struct Rng(u64);
impl Rng {
    fn next(&mut self, n: usize) -> usize {
        self.0 = self
            .0
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        ((self.0 >> 33) as usize) % n
    }
}

fn text(r: &mut Rng, alphabet: &[char], len: usize) -> String {
    (0..len).map(|_| alphabet[r.next(alphabet.len())]).collect()
}

/// Says of random letters at `speed`, each screen compared tick by tick.
fn says(name: &str, font_extra: &str, texts: &[String], speed: &str, rows: u32, ticks: u32) {
    let body_says: String = texts
        .iter()
        .map(|t| format!("  await say \"{t}\"{speed}\n"))
        .collect();
    let body = format!(
        "scene S {{
  messages rows {rows} at row {} font talk
{body_says}  done = 1
  loop {{ yield }}
}}",
        18 - rows
    );
    let mut test = String::new();
    for i in 0..texts.len() {
        test.push_str(&screens(&format!("s{i}t"), ticks));
        for k in 0..4 {
            test.push_str("  press a\n  tick 1\n  tick 1\n");
            test.push_str(&screens(&format!("s{i}p{k}"), 2));
        }
    }
    agrees(name, &font(font_extra), &game(&body, &test));
}

const ALPHA: &[char] = &[
    'a', 'b', 'c', 'd', 'e', 'f', 'g', 'h', '1', '2', ' ', 'H', 'I', '1', '1', '2', 'a', 'a',
];

#[test]
fn rv211_random_texts_at_max_agree() {
    let mut r = Rng(7);
    let texts: Vec<String> = (0..10)
        .map(|_| {
            let n = 30 + r.next(70);
            text(&mut r, ALPHA, n)
        })
        .collect();
    says("rand_max", "", &texts, " speed max", 2, 5);
}

#[test]
fn rv211_random_texts_at_max_three_rows_and_narrow_agree() {
    let mut r = Rng(99);
    let narrow = ['1', '2', '1', ' ', '1', 'a', '1', '1', 'b', '1'];
    let texts: Vec<String> = (0..8)
        .map(|_| {
            let n = 60 + r.next(68);
            text(&mut r, &narrow, n)
        })
        .collect();
    says("rand_narrow", "", &texts, " speed max", 3, 6);
}

#[test]
fn rv211_random_texts_at_speed_2_agree() {
    let mut r = Rng(3);
    let texts: Vec<String> = (0..4)
        .map(|_| {
            let n = 20 + r.next(40);
            text(&mut r, ALPHA, n)
        })
        .collect();
    says("rand_2", "", &texts, " speed 2", 2, 40);
}

/// A scene say and an actor's say at max in one box: VtOwn redraws.
#[test]
fn rv211_two_says_interleaving_at_max_agree() {
    two_says_interleaving(&[(0, " speed max")]);
}

/// The same at speeds 1 and 2: the slow path takes the rest of the time
/// (each variant builds its own ROM, about 1.4 s).
#[test]
#[ignore = "pre-release: about 3 s; rv211_two_says_interleaving_at_max_agree stays warm at max, and rv209_a_picked_say_in_an_actor_beside_a_scene_say_agrees covers an actor's say beside a scene's at speed 1 and max"]
fn prerelease_rv211_two_says_interleaving_at_speeds_1_and_2_agree() {
    two_says_interleaving(&[(1, " speed 1"), (2, " speed 2")]);
}

fn two_says_interleaving(speeds: &[(usize, &str)]) {
    let mut r = Rng(11);
    let a = text(&mut r, ALPHA, 70);
    let b = text(&mut r, ALPHA, 70);
    for &(i, speed) in speeds {
        let body = format!(
            "actor Talker 8x8 {{
  await say \"{a}\"{speed}
  loop {{ yield }}
}}
scene S {{
  messages rows 2 at row 16 font talk
  spawn Talker(pos: (0, 0))
  await say \"{b}\"{speed}
  done = 1
  loop {{ yield }}
}}"
        );
        let test = screens("a", 40) + "  press a\n  tick 1\n" + &screens("b", 30);
        agrees(&format!("inter{i}"), &font(""), &game(&body, &test));
    }
}
