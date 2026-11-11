//! Probes from the independent review rv20 of 28db475 (review rv19's fixes,
//! the Forty-fifth round's array rulings) and 2ff435d (the Forty-sixth
//! round: D-NO-RESULT, built-in `Dir` and `TileProps`, wrong-kind asset
//! names, palette colors, `.len`, literal-only locals typed at every use,
//! binders, tuple operands, `anim`). Each asserts the behavior the design
//! states; the ignored ones are red today, each with its reason.

use ldh_diag::{Code, Diagnostic};

fn checked(src: &str) -> Vec<Diagnostic> {
    let p = ldh_syntax::check("t.ldh", src);
    assert!(p.errors().is_empty(), "{src}\n{:?}", p.errors());
    ldh_check::check(&[p]).diagnostics
}

fn show(ds: &[Diagnostic]) -> Vec<String> {
    ds.iter()
        .map(|d| format!("{}: {} :{}", d.code.name(), d.message, d.primary.line))
        .collect()
}

/// Each diagnostic as `CODE: message :line`.
fn all(src: &str) -> Vec<String> {
    show(&checked(src))
}

fn clean(src: &str) {
    assert_eq!(all(src), Vec::<String>::new(), "{src}");
}

const DECLS: &str = "var n: u8 = 0
var w: u16 = 0
var s: i8 = 0
var h: i16 = 0
var xp: px = 0
var f: fx = 0
var g: bool = false
var small: u8[4]
";

fn with(body: &str) -> String {
    format!("{DECLS}{body}")
}

// ---- a literal-only local promoted by a typed assignment (question 201) ------

/// 03 ▸ Inference: a typed value promotes a literal-only local "as a
/// literal does", to the smallest type holding it and the literals
/// (question 201's Applied paragraph). The literals of `var d = 0` are `0`
/// alone, so `d = s` with `s: i8` makes `d` an `i8`, and `s = d` loses no
/// bits. `promote_by_assignment` joins the range of the local's current
/// *type* (`u8`, 0 to 255) instead of its literals, which gives `i16`.
#[test]
#[ignore = "red: promote_by_assignment joins the u8 type's range, not the literals', so an i8 makes it i16"]
fn an_i8_assigned_to_a_zero_local_makes_it_an_i8() {
    clean(&with("proc q() {\n  var d = 0\n  d = s\n  s = d\n}\n"));
}

/// The same promotion seen through 04 §6: an `i8` with `fx` is `fx`, and
/// `sign` is an `i8`, so `d * 0.5` is clean; an `i16` with `fx` is
/// D-MIXED-WIDTH, which is what the wrong join yields today.
#[test]
#[ignore = "red: promote_by_assignment makes d an i16, so d * 0.5 is a false D-MIXED-WIDTH"]
fn a_sign_kept_in_a_zero_local_multiplies_with_fx() {
    clean(&with(
        "proc q() {\n  var d = 0\n  d = sign(f)\n  f = d * 0.5\n}\n",
    ));
}

/// Pins where the join is right today: a wider signed value (`i16`) holds
/// the `u8` range anyway, and a `u16` the literals.
#[test]
fn wider_typed_assignments_promote_as_ruled() {
    clean(&with(
        "proc q() {\n  var d = 0\n  d = h\n  h = d\n  var e = 0\n  e = w\n  w = e\n  var k = -1\n  k = s\n  s = k\n}\n",
    ));
}

/// 03 ▸ Inference (Revision 49): a literal-only local is its type at every
/// use, and the exceptions recorded are `&x` (question 210) and the uses
/// before the first typed assignment (question 211). `k = k + 1` is no
/// exception: `k + 1` on a `u8` is a `u8`, so `k` stays a `u8`. Built, the
/// assignment's value reads `k` while `k` is still untyped (it has a
/// non-literal write), so the value is untyped, nothing promotes, and `k`
/// stays untyped for the rest of the item: the commonest counter is never
/// typed, which no question records.
#[test]
#[ignore = "red: k = k + 1 reads k untyped, so no typed assignment is ever seen and k stays untyped"]
fn a_counter_incremented_by_itself_is_typed() {
    let got = all(&with(
        "proc q() {\n  var k = 0\n  k = k + 1\n  let b: bool = k\n}\n",
    ));
    assert_eq!(
        got,
        vec!["D-TYPE-MISMATCH: expected bool in local b, found u8 (k) :12"]
    );
}

/// Idiomatic uses of literal-only locals and range binders, each of which
/// 04 §6 types without a diagnostic: counts, holes, `rand`, `match`, an
/// index, `min`/`max`/`clamp`, a `u16` field, `px` and `fx` arithmetic
/// with an `i8` or a fixed-point local, a direction flipped to `-1`.
#[test]
fn idiomatic_literal_locals_check_clean() {
    clean(&with(
        "task t() {
  var c = 0
  var big = 300
  wait c
  wait big
  repeat c { yield }
  text \"N {c} {big:05}\" at (c, 0) on fixed
  let r = rand(0, c)
  n = small[r]
  match c {
    0 => { n = 1 }
    _ => { }
  }
  n = min(c, n)
  w = max(c, w)
  n = clamp(c, 0, 10)
  small[c] = c
  if c == 0 && big > w { n = 0 }
  w = c * 2
  w = big + c
  w = c
  xp = xp + c
}
actor A 8x8 {
  vx: fx = 0
  every frame {
    var speed = 0.5
    pos.x += speed
    vx = speed
    var dir = 1
    if pos.x > 100 { dir = -1 }
    pos.x += speed * dir
    pos.x += dir
    var k = 0
    pos += (k, 0)
    for i in 0..10 {
      n = small[i % 4]
      xp = xp + i
      w = i
    }
    for i in -2..2 {
      s = i
    }
  }
}
",
    ));
}

/// Two locals of one name in sibling `race`, `par` and `match`-arm blocks
/// are two locals (literal_scan.rs): one's `300` does not promote the
/// other.
#[test]
fn sibling_locals_in_race_par_and_arms_are_apart() {
    clean(&with(
        "task t() {
  wait 1
  race {
    var x = 0
    x = 300
    w = x
  } with {
    var x = 0
    n = x
  }
  par {
    var y = 0
    y = 1000
    w = y
  } with {
    var y = 0
    n = y
  }
  match n {
    0 => {
      var z = 0
      z = 700
      w = z
    }
    _ => {
      var z = 0
      n = z
    }
  }
}
",
    ));
}

/// A literal-only local is a `u8` beside `fx` (question 201: `x * 0.5` is
/// D-MIXED-WIDTH), so `f - step` is refused, as 04 §6 says. Its remedy
/// writes the integer operand first whatever side it stood on
/// (binary.rs ▸ mixed), `(step as fx) - f`, which negates the result;
/// following it changes the program. Before this round a literal local
/// beside `fx` was untyped, so few programs reached this remedy; now every
/// `let step = 1` does. The remedy keeps the operands' order.
#[test]
#[ignore = "red: binary.rs mixed writes the integer operand first, so f - step's remedy is (step as fx) - f"]
fn a_mixed_width_remedy_keeps_the_operands_order() {
    let ds = checked(&with(
        "proc q() {\n  let step = 1\n  f = f - step\n  f = f / n\n}\n",
    ));
    let remedies: Vec<_> = ds
        .iter()
        .map(|d| d.remedy.clone().unwrap_or_default())
        .collect();
    assert_eq!(remedies.len(), 2, "{:#?}", show(&ds));
    assert!(
        remedies[0].starts_with("f - (step as fx) "),
        "{remedies:#?}"
    );
    assert!(remedies[1].starts_with("f / (n as fx) "), "{remedies:#?}");
}

// ---- D-NO-RESULT and D-PROC-IN-EXPRESSION (question 180) ---------------------

/// 08 records both codes for a no-result proc inside an expression. The
/// second's fix hoists the call to `let p2 = p()`, which is D-NO-RESULT
/// itself (a `let`'s initializer), and its remedy says a proc may stand as
/// "a whole right-hand side", which a no-result proc may not: the fix
/// trades one error for another. A no-result call has nothing to hoist, so
/// D-PROC-IN-EXPRESSION beside D-NO-RESULT should carry no fix.
#[test]
#[ignore = "red: the hoisting fix of D-PROC-IN-EXPRESSION writes let p2 = p(), itself D-NO-RESULT"]
fn a_no_result_proc_in_an_expression_offers_no_hoisting_fix() {
    let src = with(
        "proc p() {\n  n = 1\n}\nproc take(x: u8) {\n  n = x\n}\nproc q() {\n  take(p())\n}\n",
    );
    let ds = checked(&src);
    let codes: Vec<_> = ds.iter().map(|d| d.code).collect();
    assert!(codes.contains(&Code::NoResult), "{:#?}", show(&ds));
    for d in &ds {
        assert!(d.fixes.is_empty(), "{}: {:?}", d.code.name(), d.fixes);
    }
}

/// Statement positions stay silent: a call statement, a whole-arm call, a
/// built-in with no result, an awaited task as a statement and inside a
/// `race` branch (a pin).
#[test]
fn no_result_calls_as_statements_are_silent() {
    clean(&with(
        "proc p() {\n  n = 1\n}\ntask t() {\n  wait 1\n}\ntask q() {\n  p()\n  center(\"HI\", 3)\n  match n {\n    0 => p()\n    _ => center(\"X\", 2)\n  }\n  await t()\n  race {\n    await t()\n  } with {\n    wait 3\n  }\n}\n",
    ));
}

// ---- tuple operands (question 204) ---------------------------------------------

/// 08 ▸ D-TYPE-MISMATCH (Revision 44): where no `as` turns the found type
/// into the expected one, the remedy names the expected type and offers no
/// conversion. No `as` makes a three-component tuple a `v2`; the local's
/// place says so (`write a value of v2, …`), the operand's place still
/// sends the author to `as`.
#[test]
#[ignore = "red: a tuple operand's mismatch keeps the generic remedy, convert it (as)"]
fn a_three_component_tuple_operand_offers_no_conversion() {
    let ds = checked(&with("proc t(q: v2) {\n  let r = q + (1, 2, 3)\n}\n"));
    assert_eq!(ds.len(), 1, "{:#?}", show(&ds));
    assert_eq!(ds[0].code, Code::TypeMismatch);
    assert_eq!(
        ds[0].remedy.as_deref(),
        Some("write a value of v2, or change the declaration")
    );
}

// ---- a name declared twice --------------------------------------------------------

/// The refused second `p`'s own body is still read by the effects pass
/// (a true D-PROC-WAITS at its own `wait`), but a caller of `p` means the
/// first and is not told it reaches a wait (a pin).
#[test]
fn a_callers_effects_follow_the_first_declaration() {
    let got = all(&with(
        "proc p() {\n  n = 1\n}\nproc p() {\n  wait 1\n}\nproc q() {\n  p()\n}\n",
    ));
    assert_eq!(got.len(), 2, "{got:#?}");
    assert!(got[0].starts_with("D-MEMBER-TWICE: p is named twice"));
    assert!(got[1].starts_with("D-PROC-WAITS: proc p reaches wait"));
}

// ---- palettes, sounds, lengths -------------------------------------------------

/// A color is case-sensitive (`White` is no gray, nearest `white`), and
/// both hex lengths are colors (a pin).
#[test]
fn palette_colors_are_exact_names_or_hex() {
    let got = all("palette a (White, #123, #112233, black)\nlet black: u8 = 0\n");
    assert_eq!(
        got,
        vec!["D-UNKNOWN-NAME: White is not declared; nearest: white :1"]
    );
}

/// Question 192's Applied paragraph: "a name the program declares is no
/// color either". Refusing it is the ruling; saying `p is not declared` of
/// a palette declared the line before is false, the reason question 191
/// (and 08 ▸ Revision 40) kept declared names out of D-UNKNOWN-NAME's
/// wording. Which code and wording fit is the user's call; this asserts
/// only that the message does not deny the declaration.
#[test]
#[ignore = "red (wording a question for the user): palette_colors.rs says a declared name is not declared"]
fn a_declared_name_as_a_color_is_not_called_undeclared() {
    let got = all(
        "palette p (white, lightgray, darkgray, black)\npalette q (white, p, darkgray, black)\n",
    );
    assert_eq!(got.len(), 1, "{got:#?}");
    assert!(!got[0].contains("p is not declared"), "{got:#?}");
}

/// A sound held by a parameter, a local or a field plays clean (a pin of
/// question 191's "a local or field of a known type other than the sound").
#[test]
fn sounds_held_in_values_play_clean() {
    clean(
        "sfx blip boom\nsong tune from \"a.uge\"\nactor A 8x8 {\n  snd: sfx = blip\n  every frame {\n    play snd\n    let k: sfx = boom\n    play k\n  }\n}\nproc pl(x: sfx, t: song) {\n  play x\n  music t\n}\n",
    );
}

/// `len` on a field's array, a text array, a table and a frame list is
/// clean as a `u8` (a pin).
#[test]
fn len_reads_on_every_array_of_known_length() {
    clean(
        "var n: u8 = 0\nrecord Foe { hp: u8, path: u8[6] }\nvar foes: Foe[4]\nlet NAMES: text[3] = [\"a\", \"b\", \"c\"]\nrecord Kind { hp: u8 }\ntable kinds: Kind (hp) {\n  SLIME: 1\n  BAT: 2\n}\nsprite hero 8x8 (stand, walk1, jump)\nproc q() {\n  n = foes[0].path.len\n  n = NAMES.len\n  n = kinds.len\n  n = hero.frames.len\n  for i in 0..hero.frames.len {\n    n = i\n  }\n}\n",
    );
}

// ---- damaged input -------------------------------------------------------------

/// The Forty-sixth round's constructs, whole: every prefix of this, and
/// every copy with one line removed, is checked without a panic.
const NEW_CONSTRUCTS: &str = "palette pal (white, #123, lightgrey, black)
sfx blip boom from \"a.sfx\"
song tune from \"a.uge\"
sprite hero 8x8 (stand, walk1) {
  walk: [stand, walk1] every 8
}
record Foe { hp: u8, path: u8[6] }
var foes: Foe[300]
var grid: u8[2][3][4]
var n: u8 = 0
var s: i8 = 0
proc p() {
  n = 1
}
proc take(x: u8) {
  n = x
}
actor Hero 8x8 sprite hero {
  every frame {
    anim walk
    self.anim = none
    play blip
    music tune
    var d = 0
    d = s
    var k = 0
    k = k + 1
    take(p())
    let y = p()
    n = foes.len as u8
    n = hero.frames[1] as u8
    pos += (1, 2, 3)
    let (a, b) = (1, 2)
    for (i, f) in foes {
      n = f.hp
    }
    n = grid[1][2][3]
  }
}
";

fn check_damaged(src: &str) {
    let p = ldh_syntax::check("t.ldh", src);
    let _ = ldh_check::check(&[p]);
}

#[test]
fn every_prefix_of_the_new_constructs_checks_without_a_panic() {
    for (i, _) in NEW_CONSTRUCTS.char_indices() {
        check_damaged(&NEW_CONSTRUCTS[..i]);
    }
}

#[test]
fn every_copy_with_a_line_removed_checks_without_a_panic() {
    let lines: Vec<&str> = NEW_CONSTRUCTS.lines().collect();
    for skip in 0..lines.len() {
        let src: String = lines
            .iter()
            .enumerate()
            .filter(|(i, _)| *i != skip)
            .map(|(_, l)| format!("{l}\n"))
            .collect();
        check_damaged(&src);
    }
}
