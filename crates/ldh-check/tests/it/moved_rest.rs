//! The walk's last checks, moved into the elaborator, the Core resolver or
//! a post-pass (question 428 (c), leaf `n3OK3g`; design part 12 ▸ Where
//! the checks no judge owns live, Revision 87): each is no longer the
//! walk's, keeps the walk's wording and span, and stays one report beside
//! another error.

use ldh_diag::Diagnostic;

/// A refused statement put beside each case.
const OTHER: &str = "proc other() {\n  let x: u8 = true\n}\n";

fn parses(src: &str) -> [ldh_syntax::Parse; 1] {
    let parse = ldh_syntax::check("t.ldh", src);
    assert!(parse.errors().is_empty(), "{:?}", parse.errors());
    [parse]
}

fn diags(src: &str) -> Vec<Diagnostic> {
    ldh_check::check(&parses(src)).diagnostics
}

/// Each diagnostic of `code` in `src`, as the source text it spans.
fn spans(src: &str, code: &str) -> Vec<String> {
    diags(src)
        .iter()
        .filter(|d| d.code.name() == code)
        .map(|d| src[d.primary.start..d.primary.end].to_owned())
        .collect()
}

/// Each diagnostic of `code` in `src`, as its message.
fn messages(src: &str, code: &str) -> Vec<String> {
    diags(src)
        .iter()
        .filter(|d| d.code.name() == code)
        .map(|d| d.message.clone())
        .collect()
}

/// The walk alone gives no diagnostic of `code` for `src`.
fn not_the_walks(src: &str, code: &str) {
    let walk = ldh_check::core_lang::debug::walk_diagnostics(&parses(src));
    let codes: Vec<&str> = walk.iter().map(|d| d.code.name()).collect();
    assert!(!codes.contains(&code), "{src}{codes:?}");
}

// ---- D-NESTING-TOO-DEEP ---------------------------------------------------

/// 256 nested calls of a fn over a local, which the parser accepts: past
/// the checker's limit of 256 levels, with `OTHER` beside it where `other`.
fn too_deep(other: bool) -> String {
    let other = if other { OTHER } else { "" };
    let (open, close) = ("g(".repeat(256), ")".repeat(256));
    format!(
        "fn g(x: u8) -> u8 {{ return x }}\n{other}proc f() {{\n  let y: u8 = 2\n  let x: u8 = {open}y{close}\n}}\n"
    )
}

#[test]
fn an_expression_past_the_depth_limit_is_not_the_walks() {
    let src = too_deep(false);
    not_the_walks(&src, "D-NESTING-TOO-DEEP");
    assert_eq!(
        messages(&src, "D-NESTING-TOO-DEEP"),
        ["y nests deeper than 256 levels"]
    );
}

#[test]
fn an_expression_past_the_depth_limit_is_reported_once_beside_another_error() {
    let src = too_deep(true);
    assert_eq!(spans(&src, "D-NESTING-TOO-DEEP"), ["y"]);
    assert_eq!(spans(&src, "D-TYPE-MISMATCH"), ["true"]);
}

// ---- D-UNKNOWN-FRAME, and `pending` on a sprite without parts -------------

/// A sprite with an animation, and `body` as actor Hero's `every frame`
/// handler, Hero drawn with it; `OTHER` beside it where `other`.
fn in_hero(body: &str, other: bool) -> String {
    let other = if other { OTHER } else { "" };
    format!(
        "sprite hero 8x8 (stand, walk1, jump) {{\n  walk: [stand, walk1] every 8\n}}\n{other}actor Hero 8x8 sprite hero {{\n  every frame {{\n{body}\n  }}\n}}\n"
    )
}

/// Each diagnostic of `code` as `item: message [span]`.
fn reports(src: &str, code: &str) -> Vec<String> {
    diags(src)
        .iter()
        .filter(|d| d.code.name() == code)
        .map(|d| {
            format!(
                "{}: {} [{}]",
                d.item.as_deref().unwrap_or("-"),
                d.message,
                &src[d.primary.start..d.primary.end]
            )
        })
        .collect()
}

#[test]
fn an_unknown_look_is_not_the_walks_and_keeps_its_report_beside_another_error() {
    for (body, want) in [
        (
            "    frame = jmup",
            "actor Hero, handler every frame: sprite hero has no frame jmup; nearest: jump [jmup]",
        ),
        (
            "    anim wlak",
            "actor Hero, handler every frame: sprite hero has no animation wlak; nearest: walk [wlak]",
        ),
        (
            "    frame = hero.jmup",
            "actor Hero, handler every frame: sprite hero has no frame or animation jmup; nearest: jump [jmup]",
        ),
    ] {
        let src = in_hero(body, false);
        not_the_walks(&src, "D-UNKNOWN-FRAME");
        assert_eq!(reports(&src, "D-UNKNOWN-FRAME"), [want], "{body}");
        assert_eq!(
            reports(&src, "D-UNKNOWN-NAME"),
            Vec::<String>::new(),
            "{body}"
        );
        let src = in_hero(body, true);
        assert_eq!(reports(&src, "D-UNKNOWN-FRAME"), [want], "{body}");
    }
}

#[test]
fn an_unknown_frame_in_an_animation_list_is_the_sprites() {
    let src = format!(
        "{OTHER}sprite hero 8x8 (stand, walk1, jump) {{\n  walk: [walk1, jmup] every 8\n}}\n"
    );
    not_the_walks(&src, "D-UNKNOWN-FRAME");
    assert_eq!(
        reports(&src, "D-UNKNOWN-FRAME"),
        ["sprite hero: sprite hero has no frame jmup; nearest: jump [jmup]"]
    );
}

#[test]
fn pending_on_a_sprite_without_parts_is_not_the_walks() {
    for body in ["    let p = hero.pending", "    hero.pending = true"] {
        let src = in_hero(body, true);
        not_the_walks(&src, "D-UNKNOWN-NAME");
        assert_eq!(
            reports(&src, "D-UNKNOWN-NAME"),
            ["actor Hero, handler every frame: hero.pending is not declared [hero.pending]"],
            "{body}"
        );
    }
}

// ---- D-UNKNOWN-NAME for a name a form or a declaration writes as a word ----

const ASSETS: &str =
    "sfx blip from \"a.sfx\"\nsong tune from \"a.uge\"\nscene Play { }\nactor Foe 8x8 { }\n";

#[test]
fn a_word_that_names_nothing_is_not_the_walks_and_is_kept_beside_another_error() {
    for (decl, want) in [
        (
            "actor Hero 8x8 {\n  every frame {\n    play bilp\n  }\n}\n",
            "actor Hero, handler every frame: bilp is not declared; nearest: blip [bilp]",
        ),
        (
            "actor Hero 8x8 {\n  every frame {\n    music tuen\n  }\n}\n",
            "actor Hero, handler every frame: tuen is not declared; nearest: tune [tuen]",
        ),
        (
            "scene S {\n  goto Plya\n}\n",
            "scene S: Plya is not declared; nearest: Play [Plya]",
        ),
        (
            "test T \"x\" in Plya {\n  tick 1\n}\n",
            "test T: Plya is not declared; nearest: Play [Plya]",
        ),
        (
            "actor Hero 8x8 {\n  on hit Fo as c { }\n}\n",
            "actor Hero, handler on hit Fo as c: Fo is not declared; nearest: Foe [Fo]",
        ),
    ] {
        let src = format!("{ASSETS}{decl}");
        not_the_walks(&src, "D-UNKNOWN-NAME");
        assert_eq!(reports(&src, "D-UNKNOWN-NAME"), [want], "{decl}");
        let src = format!("{ASSETS}{OTHER}{decl}");
        assert_eq!(reports(&src, "D-UNKNOWN-NAME"), [want], "{decl}");
    }
}

// ---- D-UNKNOWN-NAME for a member an embedded std module lacks -------------

#[test]
fn a_member_a_std_module_lacks_is_not_the_walks_and_is_kept_beside_another_error() {
    let head = "use std.platformer\nuse std.hw.gb.reg\n";
    for (body, want) in [
        (
            "proc p() {\n  let k = platformer.NOSUCH\n}\n",
            "proc p: platformer.NOSUCH is not declared [platformer.NOSUCH]",
        ),
        (
            "proc p(inout v: vel2) {\n  platformer.nosuch(&v)\n}\n",
            "proc p: platformer.nosuch is not declared; nearest: platformer.touch [platformer.nosuch]",
        ),
        (
            "fn f() -> bool {\n  return platformer.nosuch()\n}\n",
            "fn f: platformer.nosuch is not declared; nearest: platformer.touch [platformer.nosuch]",
        ),
        (
            "proc p() {\n  reg.nosuch = 1\n}\n",
            "proc p: reg.nosuch is not declared [reg.nosuch]",
        ),
    ] {
        let src = format!("{head}{body}");
        not_the_walks(&src, "D-UNKNOWN-NAME");
        assert_eq!(reports(&src, "D-UNKNOWN-NAME"), [want], "{body}");
        let src = format!("{head}{OTHER}{body}");
        assert_eq!(reports(&src, "D-UNKNOWN-NAME"), [want], "{body}");
    }
}

#[test]
fn a_use_of_no_module_or_of_a_name_it_lacks_is_a_declarations() {
    for (src, want) in [
        (
            "use std.platformr\n",
            "-: std.platformr is not declared; nearest: std.platformer [std.platformr]",
        ),
        (
            "use std.platformer { stepp }\n",
            "-: platformer.stepp is not declared; nearest: platformer.step [stepp]",
        ),
    ] {
        not_the_walks(src, "D-UNKNOWN-NAME");
        assert_eq!(reports(src, "D-UNKNOWN-NAME"), [want], "{src}");
    }
}

#[test]
fn a_protocol_an_actor_conforms_to_that_names_nothing_is_a_declarations() {
    let decl = "protocol Pushable { x: u8 }\nactor Box: Pushabel 8x8 {\n  x: u8 = 0\n  wait 1\n}\n";
    let want = "actor Box: Pushabel is not declared; nearest: Pushable [Pushabel]";
    not_the_walks(decl, "D-UNKNOWN-NAME");
    assert_eq!(reports(decl, "D-UNKNOWN-NAME"), [want]);
    let src = format!("{OTHER}{decl}");
    assert_eq!(reports(&src, "D-UNKNOWN-NAME"), [want]);
}

// ---- D-SINGLE-KIND-UNGUARDED ----------------------------------------------

const BALL: &str = "actor Ball 8x8 {\n  vx: u8 = 0\n  wait 1\n}\n";

#[test]
fn an_unguarded_single_kind_is_not_the_walks_and_is_kept_beside_another_error() {
    for (body, want) in [
        (
            "proc p() {\n  let v = Ball.vx\n}\n",
            "proc p: Ball.vx read in proc p, which neither spawns Ball nor tests Ball.alive [Ball]",
        ),
        (
            "proc p() {\n  Ball.vx = 1\n}\n",
            "proc p: Ball.vx written in proc p, which neither spawns Ball nor tests Ball.alive [Ball.vx]",
        ),
        (
            "scene S {\n  kill Ball\n  wait 1\n}\n",
            "scene S: Ball used in scene S, which neither spawns Ball nor tests Ball.alive [Ball]",
        ),
    ] {
        let src = format!("{BALL}{body}");
        not_the_walks(&src, "D-SINGLE-KIND-UNGUARDED");
        assert_eq!(reports(&src, "D-SINGLE-KIND-UNGUARDED"), [want], "{body}");
        let src = format!("{BALL}{OTHER}{body}");
        assert_eq!(reports(&src, "D-SINGLE-KIND-UNGUARDED"), [want], "{body}");
    }
}

#[test]
fn each_guard_form_guards_only_what_it_holds_over() {
    for (body, unguarded) in [
        (
            "  if Ball.alive {\n    Ball.vx = 1\n  }\n  Ball.vx = 2\n",
            1,
        ),
        ("  if !Ball.alive {\n    return\n  }\n  Ball.vx = 1\n", 0),
        (
            "  guard Ball.alive else {\n    return\n  }\n  Ball.vx = 1\n",
            0,
        ),
        (
            "  while Ball.alive {\n    Ball.vx = 1\n    wait 1\n  }\n",
            0,
        ),
        ("  let k = Ball.alive && Ball.vx > 0 && Ball.vx < 9\n", 0),
        ("  let k = Ball.vx > 0 && Ball.alive\n", 1),
        ("  let k = if Ball.alive { Ball.vx } else { Ball.vx }\n", 1),
        ("  spawn Ball()\n  Ball.vx = 1\n", 0),
    ] {
        let src = format!("{BALL}task p() {{\n{body}}}\n");
        let got = reports(&src, "D-SINGLE-KIND-UNGUARDED");
        assert_eq!(got.len(), unguarded, "{body}{got:#?}");
    }
}

// ---- D-EXCLUSIVITY --------------------------------------------------------

#[test]
fn an_overlapping_call_is_not_the_walks_and_is_kept_beside_another_error() {
    let head = "proc swap(inout a: u8, inout b: u8) {\n  a = b\n}\nfn pick(inout a: u8, b: u8) -> u8 {\n  a = b\n  return a\n}\ntask t(inout a: u8, inout b: u8) {\n  wait 1\n}\n";
    for (body, want) in [
        (
            "proc p() {\n  var x: u8 = 0\n  swap(&x, &x)\n}\n",
            "proc p: swap(&x, &x): two inout arguments may alias [swap(&x, &x)]",
        ),
        (
            "proc p() {\n  var x: u8 = 0\n  let y = pick(&x, x)\n}\n",
            "proc p: pick(&x, x): x is written by pick, and x is passed beside it [pick(&x, x)]",
        ),
        (
            "scene S {\n  var x: u8 = 0\n  await t(&x, &x)\n}\n",
            "scene S: t(&x, &x): two inout arguments may alias [t(&x, &x)]",
        ),
    ] {
        let src = format!("{head}{body}");
        not_the_walks(&src, "D-EXCLUSIVITY");
        assert_eq!(reports(&src, "D-EXCLUSIVITY"), [want], "{body}");
        let src = format!("{head}{OTHER}{body}");
        assert_eq!(reports(&src, "D-EXCLUSIVITY"), [want], "{body}");
    }
}
