//! What keeps a record from comparing with `==` (03 ▸ Records: a record
//! compares when every field is comparable; rulings ▸ Eighty-eighth round
//! 16): the first field, in declaration order and depth first, that holds
//! a union (D-UNION-EQUALITY), itself or as an array's or a ring's
//! elements, the first that holds a text so (D-TEXT-EQUALITY; rulings ▸
//! Ninety-second round 3), and the first that holds a ring
//! (D-TYPE-MISMATCH, a pair with no row), through nested records and array
//! elements alike. An actor reference is never followed.
//!
//! Each record's answer is found once per elaboration and kept, every
//! record a search reaches included, so N comparisons over a graph of N
//! records cost N, not N² (review rv103 F2). The search is a worklist, not
//! a recursion, so a chain of records as deep as a program may write
//! cannot exhaust the stack (review rv101 F1); a record met again while it
//! is being searched (one that holds itself, which its declaration
//! refuses) adds nothing.

use std::collections::{HashMap, HashSet};

use super::Elab;
use crate::symbols::Symbols;
use crate::ty::Ty;

/// Which barrier to equality.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Barrier {
    Union,
    Text,
    Ring,
}

/// One record's first field holding a barrier: the field's index, the
/// record whose answer continues the path (None: the field itself holds
/// it), and what it holds (the union's name, `text`, or the ring's type).
#[derive(Clone)]
struct Link {
    field: usize,
    next: Option<String>,
    what: String,
}

/// One record's answers.
#[derive(Clone, Default)]
pub(crate) struct Found {
    union: Option<Link>,
    text: Option<Link>,
    ring: Option<Link>,
}

/// Each record's answers, by name (record names are program-wide).
pub(crate) type Memo = HashMap<String, Found>;

/// `t`'s elements, through every array and ring around them, and whether
/// a ring is among those.
fn elements(mut t: &Ty) -> (&Ty, bool) {
    let mut ring = false;
    while let Ty::Array(inner, _) | Ty::Ring(inner, _) = t {
        ring |= matches!(t, Ty::Ring(..));
        t = inner;
    }
    (t, ring)
}

/// Fills `memo` for record `name` and every record it reaches.
fn fill(syms: &Symbols<'_>, memo: &mut Memo, name: &str) {
    if memo.contains_key(name) {
        return;
    }
    let fields = |r: &str| syms.records.get(r).map_or(&[][..], Vec::as_slice);
    let mut open: HashSet<String> = HashSet::from([name.to_owned()]);
    // Each record being searched, with its next field to visit.
    let mut stack: Vec<(String, usize)> = vec![(name.to_owned(), 0)];
    while let Some((record, i)) = stack.last().cloned() {
        if let Some(f) = fields(&record).get(i) {
            stack.last_mut().expect("a record being searched").1 += 1;
            if let (Ty::Record(r), _) = elements(&f.ty)
                && !memo.contains_key(r)
                && open.insert(r.clone())
            {
                stack.push((r.clone(), 0));
            }
            continue;
        }
        stack.pop();
        let mut found = Found::default();
        for (i, f) in fields(&record).iter().enumerate() {
            let (inner, ring) = elements(&f.ty);
            let direct = |what: String| Link {
                field: i,
                next: None,
                what,
            };
            let via = |r: &str, l: &Option<Link>| {
                l.as_ref().map(|l| Link {
                    field: i,
                    next: Some(r.to_owned()),
                    what: l.what.clone(),
                })
            };
            let sub = match inner {
                Ty::Record(r) => memo.get(r.as_str()).cloned(),
                _ => None,
            };
            if found.union.is_none() {
                found.union = match (inner, &sub) {
                    (Ty::Union(u), _) => Some(direct(u.clone())),
                    (Ty::Record(r), Some(s)) => via(r, &s.union),
                    _ => None,
                };
            }
            if found.text.is_none() {
                found.text = match (inner, &sub) {
                    (Ty::Text, _) => Some(direct("text".to_owned())),
                    (Ty::Record(r), Some(s)) => via(r, &s.text),
                    _ => None,
                };
            }
            if found.ring.is_none() {
                found.ring = match (inner, &sub) {
                    _ if ring => Some(direct(f.ty.to_string())),
                    (Ty::Record(r), Some(s)) => via(r, &s.ring),
                    _ => None,
                };
            }
        }
        memo.insert(record, found);
    }
}

impl Elab<'_, '_> {
    /// The path (`a.q`) of the first field of record `name` that holds
    /// `barrier`, and what it holds.
    pub(super) fn barrier(&mut self, name: &str, barrier: Barrier) -> Option<(String, String)> {
        let syms = self.decls.syms;
        fill(syms, &mut self.compare_memo, name);
        let pick = |f: &Found| match barrier {
            Barrier::Union => f.union.clone(),
            Barrier::Text => f.text.clone(),
            Barrier::Ring => f.ring.clone(),
        };
        let mut link = pick(self.compare_memo.get(name)?)?;
        let mut record = name.to_owned();
        let mut path = Vec::new();
        loop {
            let field = syms.records.get(record.as_str())?.get(link.field)?;
            path.push(field.name);
            let Some(next) = link.next.clone() else {
                return Some((path.join("."), link.what));
            };
            link = pick(self.compare_memo.get(next.as_str())?)?;
            record = next;
        }
    }

    /// The first barrier to equality inside a value of type `t`: of its
    /// elements, through its arrays (a ring around them is one itself),
    /// and the record they are; a union before a text, and a text before a
    /// ring.
    pub(super) fn barrier_within(&mut self, t: &Ty) -> Option<Within> {
        let (inner, ring) = elements(t);
        match inner {
            Ty::Union(u) => Some(Within::Elements(u.clone())),
            Ty::Text => Some(Within::Texts),
            Ty::Record(r) => {
                if let Some((path, union)) = self.barrier(r, Barrier::Union) {
                    return Some(Within::Union {
                        record: r.clone(),
                        path,
                        union,
                    });
                }
                if let Some((path, _)) = self.barrier(r, Barrier::Text) {
                    return Some(Within::TextField {
                        record: r.clone(),
                        path,
                    });
                }
                if ring {
                    return Some(Within::Ring);
                }
                let (path, _) = self.barrier(r, Barrier::Ring)?;
                Some(Within::RingField { path })
            }
            _ if ring => Some(Within::Ring),
            _ => None,
        }
    }
}

/// Where a value holds a barrier to equality.
pub(super) enum Within {
    /// The value, or its arrays' and rings' elements, are of union `0`.
    Elements(String),
    /// Record `record`, the value or its elements, holds union `union` in
    /// the field at `path` (`i.m`).
    Union {
        record: String,
        path: String,
        union: String,
    },
    /// The value, or its arrays' and rings' elements, are texts.
    Texts,
    /// Record `record`, the value or its elements, holds a text in the
    /// field at `path`.
    TextField { record: String, path: String },
    /// The value is a ring, or its arrays' elements are rings.
    Ring,
    /// The record the value or its elements are holds a ring in the field
    /// at `path`.
    RingField { path: String },
}
