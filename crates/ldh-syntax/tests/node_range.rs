//! A node's first and last significant tokens, which the builder records as
//! it closes the node (leaf kVqLwJ), are the ones a scan of its tokens
//! finds, on every node: in clean trees, in trees with recovered errors, and
//! in trees whose deepest nodes the builder dissolved.

use ldh_syntax::{SyntaxNode, TokenKind, check};

fn scanned(n: &SyntaxNode) -> (Option<usize>, Option<usize>) {
    let significant: Vec<_> = n
        .tokens()
        .into_iter()
        .filter(|t| !t.kind.is_trivia() && t.kind != TokenKind::Semi)
        .collect();
    (
        significant.first().map(|t| t.start),
        significant.last().map(|t| t.start),
    )
}

#[test]
fn recorded_ends_match_a_scan_on_every_node() {
    let deep = format!("let X = {}1\n", "1 + ".repeat(3_000));
    let sources = [
        "game G { target: dmg, edition: 1 }\n// c\nscene Play {\n  wait press a // c\n  goto Play\n}\n",
        "proc f() {\n  let y = a if b else c if d else e\n  x = b ? a : c\n}\n",
        "proc f( {\n  x = = 1\n}\nvar\n",
        &deep,
        "",
        "// only a comment\n",
    ];
    let mut nodes = 0;
    for src in sources {
        let p = check("t.ldh", src);
        for n in p.root().descendants() {
            nodes += 1;
            let got = (
                n.first_token().map(|t| t.start),
                n.last_token().map(|t| t.start),
            );
            assert_eq!(got, scanned(n), "{:?} in {src:?}", n.kind);
        }
    }
    assert!(nodes > 1_000, "{nodes} nodes");
}
