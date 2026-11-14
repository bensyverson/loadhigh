//! What a position expects (design part 12 ▸ Typing, Revision 1; ▸
//! Positions), and how its messages name it. The [`Site`] chooses only
//! wording, never a rule (rulings ▸ Fifty-fourth round 1).

use ldh_ir::ast::{Span, Type};

/// A position's expectation.
#[derive(Clone, Debug)]
pub(crate) enum Want {
    /// A place of this type: a binding, an assignment, an argument, a
    /// field, a `return`, a cell, an `emit`'s value.
    Exactly(Type, Site),
    /// A condition: no implicit truthiness (rulings ▸ Fifty-fourth round
    /// 5).
    Bool(Site),
    /// An integer of any width and sign, an `Index` or `Row` counting as
    /// its integer (`repeat n`, `while … max N`, an index).
    Integer(Site),
    /// An unsigned integer of any width (`wait n`, question 342).
    Unsigned(Site),
    /// No expectation: an operand, a hole, a statement call.
    Nothing,
}

/// How a position's diagnostics name it.
#[derive(Clone, Debug)]
pub(crate) struct Site {
    /// D-TYPE-MISMATCH's `{place}`: `local hp`, `argument k of take`.
    pub place: String,
    /// D-LITERAL-RANGE's `{place}`: `hp`, `argument k of take`.
    pub range: String,
    /// D-NARROWING's `{what}` and `{field}`.
    pub what: String,
    pub field: String,
    /// Where D-NARROWING is reported: the statement, else the value.
    pub stmt: Option<Span>,
    /// D-OPTIONAL-RESULT's `{use}`: `stored in hp`, `passed to take`.
    pub misuse: String,
    /// An `emit`'s value: its refusals are D-EMIT-MISMATCH.
    /// Boxed: a `Want` holding this `Site` lives in every frame of the
    /// elaborator's recursion, so its size is the stack's budget.
    pub emit: Option<Box<EmitSite>>,
    /// A `wait`'s count, whose range refusals name a count of ticks
    /// (wait_counts.rs; 08's D-LITERAL-RANGE row).
    pub ticks: bool,
    /// An operand of an arithmetic operator or an argument of `min`, `max`
    /// or `clamp` ([`Site::operand`]), beside whose `px` partner a literal
    /// out of range names a value `px` holds (fit_literal.rs).
    pub operand: bool,
}

/// Value `n` (from 1) of an `emit` of `event`, whose declaration stands
/// at `at` (`:4`, or `b.ldh:4` in another file).
#[derive(Clone, Debug)]
pub(crate) struct EmitSite {
    pub event: String,
    pub n: usize,
    pub at: String,
}

impl Site {
    fn new(place: String, range: String, what: &str, field: String, misuse: String) -> Site {
        Site {
            place,
            range,
            what: what.to_owned(),
            field,
            stmt: None,
            misuse,
            emit: None,
            ticks: false,
            operand: false,
        }
    }

    /// A place named `name`, a `what` (`local`, `var`, `let`, `field`,
    /// `parameter`), written by statement `stmt`.
    pub fn named(what: &str, name: &str, stmt: Span) -> Site {
        Site {
            stmt: Some(stmt),
            ..Site::new(
                format!("{what} {name}"),
                name.to_owned(),
                what,
                name.to_owned(),
                format!("stored in {name}"),
            )
        }
    }

    /// Parameter `param` of `callee`; a wide value is D-NARROWING here as
    /// anywhere (rulings ▸ Fifty-fourth round 6).
    pub fn argument(param: &str, callee: &str) -> Site {
        let place = format!("argument {param} of {callee}");
        Site::new(
            place.clone(),
            place,
            "argument",
            format!("{param} of {callee}"),
            format!("passed to {callee}"),
        )
    }

    /// The value of a `return` from `callable`.
    pub fn returned(callable: &str) -> Site {
        let place = format!("return of {callable}");
        Site::new(
            place.clone(),
            place,
            "return of",
            callable.to_owned(),
            "returned".to_owned(),
        )
    }

    /// The condition of `of` (`if`, `while`, `guard`).
    pub fn condition(of: &str) -> Site {
        let place = format!("condition of {of}");
        Site::new(
            place.clone(),
            place.clone(),
            "condition of",
            of.to_owned(),
            "used as a condition".to_owned(),
        )
    }

    /// The count of `stmt`, a `wait` statement as written (`wait n`).
    pub fn wait(stmt: &str) -> Site {
        Site {
            ticks: true,
            range: stmt.to_owned(),
            ..Site::count("wait")
        }
    }

    /// The count of `of` (`repeat`, `wait`).
    pub fn count(of: &str) -> Site {
        let place = format!("count of {of}");
        Site::new(
            place.clone(),
            place.clone(),
            "count of",
            of.to_owned(),
            "used as a count".to_owned(),
        )
    }

    /// A value of an `if` expression met with its other value (`then` or
    /// `else`).
    pub fn arm(which: &str) -> Site {
        let place = format!("{which} value of if");
        Site::new(
            place.clone(),
            place.clone(),
            "value of",
            "if".to_owned(),
            "a value of an if".to_owned(),
        )
    }

    /// An operand of operator `op` (`an operand of +`), its misuse as a
    /// chain's optional value said as `misuse` (`added`).
    pub fn operand(op: &str, misuse: &str) -> Site {
        let place = format!("an operand of {op}");
        Site {
            operand: true,
            ..Site::new(
                format!("operand of {op}"),
                place,
                "operand of",
                op.to_owned(),
                misuse.to_owned(),
            )
        }
    }

    /// A side of a comparison with `other` (its text).
    pub fn compared(other: &str, misuse: &str) -> Site {
        let place = format!("a comparison with {other}");
        Site::new(
            place.clone(),
            place,
            "operand of",
            "a comparison".to_owned(),
            misuse.to_owned(),
        )
    }

    /// A bound of a range.
    pub fn bound() -> Site {
        let place = "bound of a range".to_owned();
        Site::new(
            place.clone(),
            place,
            "bound of",
            "a range".to_owned(),
            "used as a range bound".to_owned(),
        )
    }

    /// The count of shift `op`.
    pub fn shift_count(op: &str) -> Site {
        let place = format!("count of {op}");
        Site::new(
            place.clone(),
            place,
            "count of",
            op.to_owned(),
            "shifted".to_owned(),
        )
    }

    /// An index of `base` (its text), an integer place (typed_index.rs).
    pub fn index(base: &str) -> Site {
        let place = format!("an index of {base}");
        Site::new(
            place.clone(),
            place,
            "index of",
            base.to_owned(),
            "used as an index".to_owned(),
        )
    }

    /// The default of `a ?? d`, `lhs` being `a`'s text (optional_chain.rs
    /// ▸ coalesce: "the default of").
    pub fn default_of(lhs: &str, stmt: Span) -> Site {
        Site::named("the default of", lhs, stmt)
    }

    /// Element `i` (from 0) of an array literal (chain_misuse.rs ▸
    /// list_items).
    pub fn element(i: usize, at: Span) -> Site {
        let mut site = Site::named("array", &format!("element {i}"), at);
        site.misuse = "put in a list".to_owned();
        site
    }

    /// Component `axis` of tuple `text` (tuples.rs ▸ tuple_expecting).
    pub fn component(axis: &str, text: &str, at: Span) -> Site {
        Site::named("component", &format!("{axis} of {text}"), at)
    }

    /// A cell of column `column` of table `table` (table.rs ▸ typed_cell:
    /// "column hp of foes").
    pub fn cell(column: &str, table: &str, at: Span) -> Site {
        let place = format!("column {column} of {table}");
        Site {
            stmt: Some(at),
            ..Site::new(
                place.clone(),
                place.clone(),
                "column",
                format!("{column} of {table}"),
                format!("stored in {place}"),
            )
        }
    }

    /// The target of a cast of a literal, `e as T` (03:21), named by the
    /// cast's text.
    pub fn cast(text: &str) -> Site {
        let place = text.to_owned();
        Site::new(
            place.clone(),
            place,
            "cast",
            text.to_owned(),
            "cast".to_owned(),
        )
    }

    /// Value `n` (from 1) of an `emit` of `event`, declared at `at`.
    pub fn emit(event: &str, n: usize, at: String) -> Site {
        let place = format!("value {n} of emit {event}");
        Site {
            emit: Some(Box::new(EmitSite {
                event: event.to_owned(),
                n,
                at,
            })),
            ..Site::new(
                place.clone(),
                place,
                "value of",
                format!("emit {event}"),
                format!("passed to {event}"),
            )
        }
    }
}
