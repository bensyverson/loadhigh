//! D-POOL-TYPE-PLACE wherever a pool is written or kept outside a
//! parameter (03 ▸ Pool parameters: "as a field, a local, a record member
//! or a result it is D-POOL-TYPE-PLACE"): an actor's, a scene's or a
//! protocol's field, a record member, a union variant's payload field, a
//! callable's result and a top-level `var` or `let`, each
//! reported once by each checker, with the same words at the same place.
//! Locals are in rv59_probes.rs.

use ldh_check::core_lang::debug::elaborated;

fn parse(src: &str) -> [ldh_syntax::Parse; 1] {
    let p = ldh_syntax::check("t.ldh", src);
    assert!(p.errors().is_empty(), "{:?}\n{src}", p.errors());
    [p]
}

/// Today's checker's diagnostics as the elaborator's probe prints its own:
/// `CODE [text] message | remedy`.
fn today(src: &str) -> Vec<String> {
    let parses = parse(src);
    ldh_check::check(&parses)
        .diagnostics
        .iter()
        .filter(|d| d.code.name().starts_with("D-"))
        .map(|d| {
            let at = src[d.primary.start..d.primary.end].trim();
            let remedy = d.remedy.as_deref().unwrap_or("");
            format!("{} [{at}] {} | {remedy}", d.code.name(), d.message)
        })
        .collect()
}

fn elab(src: &str) -> Vec<String> {
    elaborated(&parse(src)).diags
}

const HEAD: &str =
    "actor Rock 8x8 {\n  hp: u8 = 1\n}\npool rocks: Rock[2]\nprotocol Hit {\n  hp: u8\n}\n";

/// The one diagnostic each checker should give for `body` after HEAD.
fn refused_alike(body: &str, at: &str, place: &str, name: &str, kind: &str) -> Option<String> {
    let src = format!("{HEAD}{body}");
    let want = format!(
        "D-POOL-TYPE-PLACE [{at}] {place} {name}: pool {kind}: a pool can be a parameter's type only | take the pool as a parameter, proc f(into: pool {kind}), and pass it at each call"
    );
    let t = today(&src);
    let e = elab(&src);
    let ok = t == [want.clone()] && e == [want.clone()];
    (!ok).then(|| format!("{body:?}\n  want  {want}\n  today {t:?}\n  elab  {e:?}"))
}

#[test]
fn a_pool_typed_field_is_refused_alike() {
    let bad: Vec<String> = [
        (
            "actor Ship 8x8 {\n  targets: pool Rock\n}\n",
            "targets",
            "Rock",
        ),
        ("scene Main {\n  targets: pool Rock\n}\n", "targets", "Rock"),
        (
            "actor Ship 8x8 {\n  victims: pool Hit\n}\n",
            "victims",
            "Hit",
        ),
        ("scene Main {\n  any: pool Actor\n}\n", "any", "Actor"),
    ]
    .into_iter()
    .filter_map(|(body, name, kind)| refused_alike(body, name, "field", name, kind))
    .collect();
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

#[test]
fn a_pool_typed_record_member_is_refused_alike() {
    let bad: Vec<String> = [
        ("record Aim { targets: pool Rock }\n", "targets", "Rock"),
        ("record Aim { hp: u8, foes: pool Hit }\n", "foes", "Hit"),
    ]
    .into_iter()
    .filter_map(|(body, name, kind)| refused_alike(body, name, "field", name, kind))
    .collect();
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// A protocol's field and a union variant's payload field are fields too
/// (rulings ▸ Seventy-first round 1: "a parameter's type only").
#[test]
fn a_pool_typed_protocol_field_or_payload_field_is_refused_alike() {
    let bad: Vec<String> = [
        (
            "protocol Aim {\n  targets: pool Rock\n}\n",
            "targets",
            "Rock",
        ),
        (
            "protocol Aim { hp: u8, let foes: pool Hit }\n",
            "foes",
            "Hit",
        ),
        ("union Act { Run, Aim(at: pool Rock) }\n", "at", "Rock"),
        (
            "union Act { Hit(n: u8, foes: pool Hit), Run }\n",
            "foes",
            "Hit",
        ),
    ]
    .into_iter()
    .filter_map(|(body, name, kind)| refused_alike(body, name, "field", name, kind))
    .collect();
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

#[test]
fn a_pool_typed_result_is_refused_alike() {
    let bad: Vec<String> = [
        ("proc f() -> pool Rock {\n}\n", "f", "Rock"),
        (
            "fn g(into: pool Hit) -> pool Hit {\n  return into\n}\n",
            "g",
            "Hit",
        ),
    ]
    .into_iter()
    .filter_map(|(body, name, kind)| {
        refused_alike(body, &format!("pool {kind}"), "return of", name, kind)
    })
    .collect();
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

#[test]
fn a_pool_typed_top_level_binding_is_refused_alike() {
    let bad: Vec<String> = [
        ("var g: pool Rock\n", "var", "g"),
        ("var q: pool Rock = rocks\n", "var", "q"),
        ("let r = rocks\n", "let", "r"),
    ]
    .into_iter()
    .filter_map(|(body, place, name)| refused_alike(body, name, place, name, "Rock"))
    .collect();
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// A written pool whose path names no kind or protocol is still a pool
/// out of place: the one diagnostic, in both.
#[test]
fn a_field_of_a_pool_of_no_declaration_is_refused_alike() {
    let r = refused_alike(
        "actor Ship 8x8 {\n  t: pool Nope\n}\n",
        "t",
        "field",
        "t",
        "Nope",
    );
    assert!(r.is_none(), "{}", r.unwrap_or_default());
}

/// Controls: a pool parameter, and fields that hold a member, stay clean.
#[test]
fn a_pool_parameter_and_member_fields_stay_clean() {
    let src = format!(
        "{HEAD}actor Ship 8x8 {{\n  target: Rock? = none\n  all: Rock?[2]\n}}\nrecord Aim {{ foe: Hit? }}\nprotocol Seek {{\n  foe: Rock?\n}}\nunion Act {{ Run, At(foe: Hit?) }}\nfn first(into: pool Rock) -> Rock? {{\n  for b in into {{\n    return b\n  }}\n  return none\n}}\n"
    );
    assert!(today(&src).is_empty(), "{:?}", today(&src));
    assert!(elab(&src).is_empty(), "{:?}", elab(&src));
}
