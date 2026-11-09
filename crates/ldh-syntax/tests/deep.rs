//! Deep input: nesting past the parser's limits is an error, not a stack
//! overflow, and the tree it builds stays shallow enough to walk, reprint,
//! clone, compare, format and drop. Every case runs on a 2 MiB thread, a
//! quarter of a main thread's stack, in whatever profile the suite is built
//! in (the debug build is the tight one).
//!
//! The limits (src/parser/depth.rs) were set from a bisection with them
//! lifted, on a 2 MiB thread, debug build, Apple M1, 2026-11-09: the
//! deepest input of each shape that survived. The parse itself survived 830
//! nested calls `f(f(…))` (the costliest shape per nesting level), 928
//! parentheses and 1,636 levels of nested `if` expressions; of the walks
//! over a finished tree, `{:?}` died first, at a depth of about 2,080 nodes
//! (`clone` about 2,250, drop about 8,200, `descendants` and reprint about
//! 16,400). So 256 nesting levels leave the parse a margin of 3x, and a
//! tree depth of 512 leaves the walks one of 4x. Reproduce with the limits
//! raised and a test that parses one shape at a depth from the environment.

use ldh_diag::{Code, Diagnostic};
use ldh_syntax::{Parse, SyntaxElement, SyntaxNode, check};

const STACK: usize = 2 << 20;
/// How long a chain the tests write: the review's case.
const N: usize = 100_000;
/// How deep the nesting tests go: past where the parse overflowed a 2 MiB
/// thread without the limit (under 1,000) and an 8 MiB one (8,000).
const NEST: usize = 10_000;

/// The deepest any tree may be (src/cst.rs: MAX_DEPTH).
const DEEPEST: usize = 512;

fn on_small_stack(f: impl FnOnce() + Send + 'static) {
    std::thread::Builder::new()
        .stack_size(STACK)
        .spawn(f)
        .expect("a thread")
        .join()
        .expect("no panic");
}

fn too_deep(e: &Diagnostic) -> bool {
    e.code == Code::NestingTooDeep
}

fn text(d: &Diagnostic) -> String {
    format!("{}: {}", d.code.name(), d.message)
}

/// The tree's depth in nodes, found without recursing.
fn depth(root: &SyntaxNode) -> usize {
    let mut deepest = 0;
    let mut stack = vec![(root, 1)];
    while let Some((node, d)) = stack.pop() {
        deepest = deepest.max(d);
        for child in &node.children {
            if let SyntaxElement::Node(n) = child {
                stack.push((n, d + 1));
            }
        }
    }
    deepest
}

/// Everything a consumer might do with a tree, each of which recurses.
fn exercise(src: &str) -> Parse {
    let result = check("t.ldh", src);
    assert_eq!(result.reprint(), src);
    assert!(depth(result.root()) <= DEEPEST, "{}", depth(result.root()));
    let _ = result.root().descendants().len();
    let copy = result.clone();
    assert_eq!(copy.root(), result.root());
    let _ = format!("{:?}", copy.root()).len();
    drop(copy);
    result
}

/// `src` nests past the limit: the one error says so.
fn assert_too_deep(src: String) {
    on_small_stack(move || {
        let result = exercise(&src);
        let errors = result.errors();
        assert!(!errors.is_empty(), "accepted");
        assert!(too_deep(&errors[0]), "{:?}", text(&errors[0]));
        assert_eq!(
            errors.len(),
            1,
            "{:?}",
            errors.iter().map(text).collect::<Vec<_>>()
        );
    });
}

#[test]
fn deep_parentheses_are_an_error() {
    assert_too_deep(format!(
        "let x = {}1{}\n",
        "(".repeat(NEST),
        ")".repeat(NEST)
    ));
    assert_too_deep(format!("let x = {}1\n", "(".repeat(NEST)));
}

#[test]
fn deep_lists_calls_and_indexes_are_an_error() {
    assert_too_deep(format!(
        "let x = {}1{}\n",
        "[".repeat(NEST),
        "]".repeat(NEST)
    ));
    assert_too_deep(format!(
        "let x = {}1{}\n",
        "f(".repeat(NEST),
        ")".repeat(NEST)
    ));
    assert_too_deep(format!(
        "let x = {}1{}\n",
        "a[".repeat(NEST),
        "]".repeat(NEST)
    ));
}

#[test]
fn deep_unary_operators_are_an_error() {
    assert_too_deep(format!("let x = {}1\n", "-".repeat(NEST)));
    assert_too_deep(format!("let x = {}1\n", "!".repeat(NEST)));
    assert_too_deep(format!("let x = {}1\n", "~".repeat(NEST)));
}

#[test]
fn deep_conditionals_are_an_error() {
    let open = "if a { ".repeat(NEST);
    let close = " } else { 2 }".repeat(NEST);
    assert_too_deep(format!("let x = {open}1{close}\n"));
    assert_too_deep(format!(
        "let x = if a {{ 1 }}{}\n",
        " else if a { 1 }".repeat(NEST) + " else { 2 }"
    ));
}

#[test]
fn deep_blocks_are_an_error() {
    let src = format!(
        "proc f() {{\n{}{}}}\n",
        "if x {\n".repeat(NEST),
        "}\n".repeat(NEST)
    );
    assert_too_deep(src);
    let src = format!(
        "proc f() {{\n{}{}}}\n",
        "loop {\n".repeat(NEST),
        "}\n".repeat(NEST)
    );
    assert_too_deep(src);
}

#[test]
fn deep_types_and_patterns_are_an_error() {
    let src = format!("var r: {}u8{}\n", "ring<".repeat(NEST), ", 2>".repeat(NEST));
    assert_too_deep(src);
    let src = format!(
        "proc f() {{\n  match x {{\n    {}_{} => 1\n  }}\n}}\n",
        "(".repeat(NEST),
        ")".repeat(NEST)
    );
    assert_too_deep(src);
}

/// A long left-associative chain builds a tree as deep as it is long.
#[test]
fn long_chains_are_an_error() {
    assert_too_deep(format!("let x = {}1\n", "1 + ".repeat(N)));
    assert_too_deep(format!("let x = {}1\n", "a || ".repeat(N)));
    assert_too_deep(format!("let x = a{}\n", ".b".repeat(N)));
    assert_too_deep(format!("let x = a{}\n", "[0]".repeat(N)));
    assert_too_deep(format!("let x = f{}\n", "()".repeat(N)));
    assert_too_deep(format!("var r: u8{}\n", "[2]".repeat(N)));
}

/// Chains nested in the first operand of chains: each chain is short, but
/// the tree is as deep as all of them together.
#[test]
fn chains_nested_in_chains_are_an_error() {
    let tail = format!("{})", " + 1".repeat(300));
    let src = format!("let x = {}1{}\n", "(".repeat(200), tail.repeat(200));
    assert_too_deep(src);
}

/// Real programs are nowhere near the limit.
#[test]
fn ordinary_nesting_parses() {
    on_small_stack(|| {
        for src in [
            format!("let x = {}1{}\n", "(".repeat(40), ")".repeat(40)),
            format!("let x = {}1\n", "1 + ".repeat(200)),
            format!(
                "proc f() {{\n{}{}}}\n",
                "if x {\n".repeat(30),
                "}\n".repeat(30)
            ),
        ] {
            let result = exercise(&src);
            assert!(
                result.errors().is_empty(),
                "{:?}",
                text(&result.errors()[0])
            );
        }
    });
}

/// After the error, the rest of the file is parsed.
#[test]
fn parsing_goes_on_after_deep_input() {
    on_small_stack(|| {
        let src = format!(
            "let x = {}1{}\nlet y = = 2\n",
            "(".repeat(NEST),
            ")".repeat(NEST)
        );
        let result = check("t.ldh", &src);
        let lines: Vec<u32> = result.errors().iter().map(|e| e.primary.line).collect();
        assert_eq!(lines, [1, 2]);
    });
}
