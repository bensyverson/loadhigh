//! Rulings ▸ Eighty-first round 1 and 4: an event's payload is declared by
//! a top-level `event` item, `event struck(dmg: u8, at: v2)`, never inferred
//! from its `emit`s. An `emit` is checked against the declaration as a
//! call is (count, types, literals fitted), a handler's binders take the
//! declared types, an `emit` or a binding handler of an undeclared event
//! that carries values is D-UNKNOWN-NAME, and a payload-free event may
//! stay undeclared.

use ldh_ir::ast::Printer;

const HEAD: &str = "game G { target: dmg, edition: 1 }\nsprite dot 8x8 (d)\nvar w: u8 = 0\nvar hw: u16 = 0\nvar big: u16 = 300\nvar yes: bool = true\n";

fn check_files(files: &[(&str, &str)]) -> (Vec<String>, String) {
    let parses: Vec<_> = files
        .iter()
        .map(|(name, src)| ldh_syntax::check(name, src))
        .collect();
    for p in &parses {
        assert!(p.errors().is_empty(), "{:?}", p.errors());
    }
    let checked = ldh_check::check(&parses);
    let diags = checked
        .diagnostics
        .iter()
        .filter(|d| d.code.name().starts_with("D-"))
        .map(|d| {
            let src = files
                .iter()
                .find(|(n, _)| *n == d.primary.file)
                .map_or("", |(_, s)| s);
            let at = src.get(d.primary.start..d.primary.end).unwrap_or("?");
            let remedy = d.remedy.as_deref().unwrap_or("");
            format!("{} [{at}] {} | {remedy}", d.code.name(), d.message)
        })
        .collect();
    let typed = Printer::new(&checked.typed).program();
    (diags, typed)
}

/// The error diagnostics of `HEAD` + `src`, as `CODE [span] message |
/// remedy`, and its typed AST printed.
fn check(src: &str) -> (Vec<String>, String) {
    let src = format!("{HEAD}{src}\n");
    check_files(&[("t.ldh", &src)])
}

#[track_caller]
fn clean(src: &str) -> String {
    let (diags, typed) = check(src);
    assert!(diags.is_empty(), "{diags:#?}\n{src}");
    typed
}

#[track_caller]
fn refused(src: &str) -> Vec<String> {
    let (diags, _) = check(src);
    assert!(!diags.is_empty(), "accepted:\n{src}");
    diags
}

/// A scene holding `body` and a final `loop { yield }`.
fn scene(body: &str) -> String {
    format!("scene S {{\n{body}\n  loop {{ yield }}\n}}\nstart S")
}

// ---- accepted ---------------------------------------------------------------

#[test]
fn a_declared_event_types_its_emits_and_its_handlers() {
    let src = format!(
        "event Scored(points: u8, at: v2)\n{}",
        scene("  on Scored(p, a) { w = p }\n  emit Scored(10, (4, 5))")
    );
    let typed = clean(&src);
    assert!(typed.contains("event Scored(u8, v2)"), "{typed}");
}

#[test]
fn a_binder_takes_the_declared_type_not_the_emitted_one() {
    // `w` is a `u8` emitted where a `u16` is declared, widened as a call
    // widens it; the binder is the declared `u16`, so storing it into a
    // `u8` narrows.
    let src = format!(
        "event Big(v: u16)\n{}",
        scene("  on Big(v) { w = v }\n  emit Big(w)")
    );
    let diags = refused(&src);
    assert_eq!(diags.len(), 1, "{diags:#?}");
    assert!(diags[0].starts_with("D-NARROWING"), "{diags:#?}");
    clean(&format!(
        "event Big(v: u16)\n{}",
        scene("  on Big(v) { hw = v }\n  emit Big(w)")
    ));
}

#[test]
fn a_handler_may_bind_fewer_values_than_declared() {
    let typed = clean(&format!(
        "event Two(a: u8, b: u16)\n{}",
        scene("  on Two(a) { w = a }\n  on Two { w = 0 }\n  emit Two(1, 2)")
    ));
    assert!(typed.contains("event Two(u8, u16)"), "{typed}");
}

#[test]
fn a_payload_free_event_may_stay_undeclared_or_be_declared() {
    clean(&scene("  on go { w = 1 }\n  emit go"));
    let typed = clean(&format!(
        "event ready\n{}",
        scene("  on ready { w = 1 }\n  emit ready")
    ));
    assert!(typed.contains("event ready"), "{typed}");
    // Declared with no payload, it carries none.
    let diags = refused(&format!("event ready\n{}", scene("  emit ready(1)")));
    assert_eq!(
        diags,
        [
            "D-EMIT-MISMATCH [ready] emit ready passes 1 value; event ready declares no values at :7 | pass what event ready declares, in its order: ready()"
        ],
    );
}

#[test]
fn an_event_declared_in_another_file_is_seen() {
    let a = format!(
        "{HEAD}{}\n",
        scene("  on Hurt(n) { w = n }\n  emit Hurt(3)")
    );
    let (diags, typed) = check_files(&[("a.ldh", &a), ("b.ldh", "event Hurt(n: u16)\n")]);
    assert_eq!(
        diags,
        [
            "D-NARROWING [w = n] assigning u16 (n) to u8 var w loses bits | write as u8 (interpreter-checked) or as! u8 (wraps); clamp first if it may be out of range: min(n, 255) as u8"
        ],
    );
    assert!(typed.contains("event Hurt(u16)"), "{typed}");
}

// ---- refused: undeclared ----------------------------------------------------

#[test]
fn an_emit_with_values_of_an_undeclared_event_is_refused() {
    let diags = refused(&scene("  on Hit(h) { w = h }\n  emit Hit(3)"));
    assert!(
        diags.contains(&"D-UNKNOWN-NAME [Hit] Hit is not declared | declare it at the top level with a type per value: event Hit(…)".to_owned()),
        "{diags:#?}"
    );
}

#[test]
fn a_handler_binding_values_of_an_undeclared_event_is_refused() {
    let diags = refused(&scene("  on Hit(h) { w = h }"));
    assert_eq!(
        diags,
        [
            "D-UNKNOWN-NAME [Hit] Hit is not declared | declare it at the top level with a type per value: event Hit(…)"
        ],
    );
}

#[test]
fn an_undeclared_event_names_the_nearest_declared_one() {
    let diags = refused(&format!(
        "event Scored(p: u8)\n{}",
        scene("  emit Scord(1)")
    ));
    assert_eq!(diags.len(), 1, "{diags:#?}");
    assert!(
        diags[0].starts_with("D-UNKNOWN-NAME [Scord] Scord is not declared; nearest: Scored"),
        "{diags:#?}"
    );
}

// ---- refused: against the declaration ---------------------------------------

#[test]
fn an_emit_of_another_count_is_refused() {
    let diags = refused(&format!("event E(a: u8)\n{}", scene("  emit E(1, 2)")));
    assert_eq!(
        diags,
        [
            "D-EMIT-MISMATCH [E] emit E passes 2 values; event E declares 1 value at :7 | pass what event E declares, in its order: E(a: u8)"
        ],
    );
    let diags = refused(&format!("event E(a: u8)\n{}", scene("  emit E")));
    assert_eq!(
        diags,
        [
            "D-EMIT-MISMATCH [E] emit E passes no values; event E declares 1 value at :7 | pass what event E declares, in its order: E(a: u8)"
        ],
    );
}

#[test]
fn an_emit_of_another_type_is_refused() {
    let diags = refused(&format!("event E(a: bool)\n{}", scene("  emit E(w)")));
    assert_eq!(
        diags,
        [
            "D-EMIT-MISMATCH [w] emit E passes u8 as value 1; event E declares bool at :7 | pass what event E declares, in its order: E(a: bool)"
        ],
    );
}

#[test]
fn an_emit_narrows_and_fits_literals_as_a_call_does() {
    let diags = refused(&format!("event E(a: u8)\n{}", scene("  emit E(big)")));
    assert!(diags[0].starts_with("D-NARROWING"), "{diags:#?}");
    let diags = refused(&format!("event E(a: u8)\n{}", scene("  emit E(300)")));
    assert!(diags[0].starts_with("D-LITERAL-RANGE"), "{diags:#?}");
}

#[test]
fn a_handler_binding_more_values_than_declared_is_refused() {
    let diags = refused(&format!(
        "event E(a: u8)\n{}",
        scene("  on E(a, b) { w = a }\n  emit E(1)")
    ));
    assert_eq!(
        diags,
        [
            "D-ARG-COUNT [b] on E binds 2 values; event E declares 1 value at :7 | bind at most the values event E declares"
        ],
    );
}

#[test]
fn an_implicit_member_takes_its_declared_type_as_at_a_call() {
    let typed = clean(&format!(
        "enum Mood {{ calm, mad }}\nevent Felt(m: Mood, d: Dir)\n{}",
        scene(
            "  on Felt(m, d) { yes = m == .mad }\n  emit Felt(.mad, .left)\n  emit Felt(d: .up, m: .calm)"
        )
    ));
    assert!(typed.contains("event Felt(Mood, Dir)"), "{typed}");
}

#[test]
fn an_emits_labels_bind_as_a_calls_do() {
    let typed = clean(&format!(
        "event E(a: u8, b: bool)\n{}",
        scene("  on E(n, y) { w = n }\n  emit E(b: true, a: 2)\n  emit E(1, b: false)")
    ));
    assert!(typed.contains("event E(u8, bool)"), "{typed}");
    let diags = refused(&format!("event E(v: u8)\n{}", scene("  emit E(zz: 3)")));
    assert_eq!(diags.len(), 1, "{diags:#?}");
    assert!(diags[0].starts_with("D-UNKNOWN-NAME [zz]"), "{diags:#?}");
    let diags = refused(&format!(
        "event E(a: u8, b: u8)\n{}",
        scene("  emit E(a: 1, a: 2)")
    ));
    assert!(diags[0].starts_with("D-ARG-TWICE [a]"), "{diags:#?}");
}

// ---- refused: the declaration -----------------------------------------------

#[test]
fn an_event_declared_twice_is_refused() {
    let diags = refused("event E(a: u8)\nevent E(b: u16)");
    assert_eq!(diags.len(), 1, "{diags:#?}");
    assert!(
        diags[0].starts_with("D-MEMBER-TWICE [E] E is named twice in the program"),
        "{diags:#?}"
    );
}

#[test]
fn an_event_named_like_another_item_is_refused() {
    let diags = refused("proc go() { }\nevent go");
    assert_eq!(diags.len(), 1, "{diags:#?}");
    assert!(diags[0].starts_with("D-MEMBER-TWICE [go]"), "{diags:#?}");
}

#[test]
fn a_payload_value_named_twice_is_refused() {
    let diags = refused("event E(a: u8, a: u16)");
    assert_eq!(diags.len(), 1, "{diags:#?}");
    assert!(
        diags[0].starts_with("D-MEMBER-TWICE [a] a is named twice in event E"),
        "{diags:#?}"
    );
}

#[test]
fn a_payload_type_naming_nothing_is_refused() {
    let diags = refused("event E(a: Nope)");
    assert_eq!(diags.len(), 1, "{diags:#?}");
    assert!(
        diags[0].starts_with("D-UNKNOWN-NAME [Nope] Nope is not declared"),
        "{diags:#?}"
    );
}

#[test]
fn a_pool_in_a_payload_is_refused() {
    let diags = refused("actor Rock 8x8 sprite dot {}\npool rocks: Rock[2]\nevent E(p: pool Rock)");
    assert_eq!(diags.len(), 1, "{diags:#?}");
    assert!(diags[0].starts_with("D-POOL-TYPE-PLACE"), "{diags:#?}");
}

#[test]
fn an_event_is_no_value() {
    let diags = refused(&format!("event go\n{}", scene("  w = go")));
    assert_eq!(diags.len(), 1, "{diags:#?}");
    assert!(
        diags[0]
            .starts_with("D-TYPE-AS-VALUE [go] go is the event go, which emit sends, not a value"),
        "{diags:#?}"
    );
}

/// Review rv80 F3: an `emit` or a handler of a name declared as no event
/// says what the name is, not that it is undeclared, whose remedy
/// (declaring `event w(…)`) would be D-MEMBER-TWICE.
#[test]
fn an_event_named_like_another_item_says_what_the_item_is() {
    let remedy =
        "name an event, or declare one at the top level under a name of its own: event NAME(…)";
    for (src, msg) in [
        (
            scene("  emit w(3)"),
            "D-UNKNOWN-NAME [w] w is the var w, not an event",
        ),
        (
            format!("record P {{ x: u8 }}\n{}", scene("  emit P(3)")),
            "D-UNKNOWN-NAME [P] P is the record P, not an event",
        ),
        (
            scene("  on w(x) { }"),
            "D-UNKNOWN-NAME [w] w is the var w, not an event",
        ),
    ] {
        assert_eq!(refused(&src), [format!("{msg} | {remedy}")], "{src}");
    }
}
