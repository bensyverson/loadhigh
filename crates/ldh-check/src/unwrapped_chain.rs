//! The type of a chain read through a name `if let` unwrapped under its
//! own name, for D-OPTIONAL-UNCHECKED (optional_judge.rs, optional_escapes.rs):
//! today's typing leaves every link past that name Unknown, so the links'
//! own types are read here. Split from optional_judge.rs.

use ldh_syntax::ast::Expr;

use crate::optional_judge::{member_of_named, optional_ref};
use crate::program::{NodeKey, Resolution};
use crate::ty::Ty;

/// What [`unwrapped_chain`] reads: the recorded types and resolutions,
/// the symbols, and which links read through the chain's root.
pub(crate) type ChainFacts<'f, 's> = (
    &'f std::collections::HashMap<NodeKey, Ty>,
    &'f std::collections::HashMap<NodeKey, Resolution>,
    &'f crate::symbols::Symbols<'s>,
    Links<'f>,
);

/// Which links of a chain the recorded types leave Unknown because they
/// read through a narrowed name at its root.
#[derive(Clone, Copy)]
pub(crate) enum Links<'f> {
    /// The walk's own typing (check.rs), which types every other link: a
    /// link it left untyped is one.
    Untyped,
    /// The elaborator's side tables, which mark each
    /// ([`crate::CheckedProgram::narrowed_links`]): an Unknown link not
    /// marked is poison under an error already reported, such as the
    /// links over a chain past the depth limit (D-NESTING-TOO-DEEP), and
    /// stops the walk, so a long chain is not walked to its root at each
    /// link.
    Marked(&'f std::collections::HashSet<NodeKey>),
}

/// The optional reference type of chain `e`, and the name at its root,
/// where the chain reads one or more fields or elements through a local or
/// parameter of an optional reference type, each link before the last a
/// plain reference or a plain array, and the last an optional reference:
/// `b.mate`, `f.u.mate`, `(f).u.mate`, `(f.u).mate`, `f.us[0].mate`,
/// `f.ms[0]` (reviews rv66b F1, rv67a F1 and F2, rv68b F2). Today's typing
/// types that name as the optional even where `if let` unwraps it, so it
/// leaves every link past it Unknown (project/gotchas.md); the links' own
/// types are read here, through parentheses at any link. A link that is
/// itself an optional reference draws its own report, so the chain past it
/// is not one; a chain (`f?.u`) is not either.
///
/// A link that does not read through the root ([`Links`]) is no such
/// chain, so a plain chain is answered at its first link, and the links
/// are read only once the root is known to be such a name (review rv68b,
/// Low: each link of a plain chain walked the whole chain).
pub(crate) fn unwrapped_chain<'a>(
    (types, resolutions, symbols, links): ChainFacts<'_, '_>,
    file: usize,
    e: Expr<'a>,
) -> Option<(Ty, &'a str)> {
    let through = |x: Expr<'_>| {
        let key = NodeKey::of(file, x.syntax());
        match links {
            Links::Untyped => !types.get(&key).is_some_and(Ty::is_known),
            Links::Marked(marked) => marked.contains(&key),
        }
    };
    let mut cur = e;
    let root = loop {
        cur = match cur {
            Expr::Paren(p) => p.inner()?,
            Expr::Field(_) | Expr::Index(_) if !through(cur) => return None,
            Expr::Field(f) => f.base()?,
            Expr::Index(i) => i.base()?,
            Expr::Name(n) => break n,
            _ => return None,
        };
    };
    let key = NodeKey::of(file, root.0);
    if !matches!(
        resolutions.get(&key),
        Some(Resolution::Local | Resolution::Param)
    ) {
        return None;
    }
    let mut of = crate::optional_chain::present(&optional_ref(types.get(&key))?).clone();
    let links = chain_links(e)?;
    let (last, before) = links.split_last()?;
    for link in before {
        of = link_ty(symbols, &of, *link)?;
    }
    let t = link_ty(symbols, &of, *last)?;
    Some((optional_ref(Some(&t))?, root.name()?.text))
}

/// One link of a chain: a field read, by name, or an element read.
#[derive(Clone, Copy)]
enum Link<'a> {
    Field(&'a str),
    Element,
}

/// The links of chain `e` from its root out, through parentheses.
fn chain_links<'a>(e: Expr<'a>) -> Option<Vec<Link<'a>>> {
    let mut links = Vec::new();
    let mut cur = e;
    loop {
        cur = match cur {
            Expr::Paren(p) => p.inner()?,
            Expr::Field(f) => {
                links.push(Link::Field(f.name()?.text));
                f.base()?
            }
            Expr::Index(i) => {
                links.push(Link::Element);
                i.base()?
            }
            _ => break,
        };
    }
    links.reverse();
    Some(links)
}

/// The type link `link` reads from a value of type `of`, a plain reference
/// or a plain array; None from anything else.
fn link_ty(symbols: &crate::symbols::Symbols<'_>, of: &Ty, link: Link<'_>) -> Option<Ty> {
    match (link, of) {
        (Link::Field(f), Ty::Kind(k) | Ty::Protocol(k)) => Some(member_of_named(symbols, k, f)),
        (Link::Element, Ty::Array(t, Some(_))) => Some((**t).clone()),
        _ => None,
    }
}
