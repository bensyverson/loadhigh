//! Tree walks that iterate rather than recurse, so a body nested as deep as
//! the parser allows costs no call stack.

use ldh_syntax::NodeKind;
use ldh_syntax::ast::Node;

/// `n` and its descendants, in source order. With `enter` false for a
/// node, the node is kept but its descendants are not.
pub(crate) fn preorder<'a>(n: Node<'a>, enter: impl Fn(Node<'a>) -> bool) -> Vec<Node<'a>> {
    let mut out = Vec::new();
    let mut stack = vec![n];
    while let Some(n) = stack.pop() {
        out.push(n);
        if enter(n) {
            let at = stack.len();
            stack.extend(n.children());
            stack[at..].reverse();
        }
    }
    out
}

/// `n` and its descendants with their depth below `n`, in source order.
pub(crate) fn preorder_depth(n: Node<'_>) -> Vec<(Node<'_>, usize)> {
    let mut out = Vec::new();
    let mut stack = vec![(n, 0)];
    while let Some((n, d)) = stack.pop() {
        out.push((n, d));
        let at = stack.len();
        stack.extend(n.children().map(|c| (c, d + 1)));
        stack[at..].reverse();
    }
    out
}

/// Where `n`'s significant text starts, found down its first children
/// only, so it costs the node's depth, where `range` costs its subtree.
pub(crate) fn start(n: Node<'_>) -> Option<usize> {
    use ldh_syntax::ast::Element;
    // Elements still to read, innermost first; a node with no tokens of
    // its own yields to its next sibling.
    let mut stack: Vec<Element<'_>> = vec![Element::Node(n)];
    while let Some(e) = stack.pop() {
        match e {
            Element::Token(t) => return Some(t.start),
            Element::Node(c) => {
                let at = stack.len();
                stack.extend(c.elements());
                stack[at..].reverse();
            }
        }
    }
    None
}

/// A node's identity, for a map keyed by node without reading its range
/// (which costs the node's whole subtree).
pub(crate) fn id(n: Node<'_>) -> NodeId {
    NodeId(std::ptr::from_ref(n.node) as usize)
}

/// A node's identity: its address in the tree, which outlives every map
/// keyed by it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) struct NodeId(usize);

/// `n`'s descendants (not `n`), in source order.
pub(crate) fn descendants(n: Node<'_>) -> Vec<Node<'_>> {
    let mut all = preorder(n, |_| true);
    all.remove(0);
    all
}

/// `n`'s descendants outside its blocks, in source order.
pub(crate) fn outside_blocks(n: Node<'_>) -> Vec<Node<'_>> {
    let mut all = preorder(n, |c| c.kind() != NodeKind::Block);
    all.remove(0);
    all.retain(|c| c.kind() != NodeKind::Block);
    all
}
