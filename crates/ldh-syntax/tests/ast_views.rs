//! The typed views of statements, expressions, types, patterns and
//! declarations over the CST (ast::expr, ast::stmt, ast::decl).

use ldh_syntax::ast::{
    BinOp, CastKind, Expr, ItemKind, LitKind, PatternShape, PlaceSeg, Stmt, TypeShape, UnOp,
};
use ldh_syntax::parse;

fn first_fn_body_stmts(src: &str) -> Vec<String> {
    let p = parse("t.ldh", src);
    assert!(p.errors().is_empty(), "{:?}", p.errors());
    let file = p.file();
    let item = file.items().find(|i| i.kind == ItemKind::Fn).unwrap();
    let callable = item.callable().unwrap();
    callable
        .body()
        .unwrap()
        .stmts()
        .map(|s| format!("{:?}", s.kind()))
        .collect()
}

#[test]
fn a_callable_reads_its_name_params_return_type_and_body() {
    let p = parse(
        "t.ldh",
        "proc step(inout b: Body, n: u8 = 1) -> u8 {\n  return n\n}\n",
    );
    let file = p.file();
    let item = file.items().next().unwrap();
    let c = item.callable().unwrap();
    assert_eq!(c.name().unwrap().text, "step");
    let params: Vec<_> = c.params().collect();
    assert_eq!(params.len(), 2);
    assert!(params[0].is_inout());
    assert_eq!(params[0].name().unwrap().text, "b");
    assert!(!params[1].is_inout());
    assert!(params[1].default().is_some());
    assert!(matches!(
        c.ret().unwrap().shape(),
        TypeShape::Named {
            optional: false,
            ..
        }
    ));
    assert_eq!(c.body().unwrap().stmts().count(), 1);
}

#[test]
fn statements_have_kinds() {
    let kinds = first_fn_body_stmts(
        "fn f(a: u8) -> u8 {\n  let x = 1\n  var y: u8 = 2\n  y += x\n  if a == 0 { return 1 }\n  match a { _ => { return 2 } }\n  return 0\n}\n",
    );
    assert_eq!(kinds, ["Let", "Var", "Assign", "If", "Match", "Return"]);
}

#[test]
fn expressions_read_their_operators_and_operands() {
    let p = parse("t.ldh", "let A: i16 = -(1 + 2) * 3 as i16\n");
    let file = p.file();
    let item = file.items().next().unwrap();
    let decl = item.binding().unwrap();
    assert_eq!(decl.name().unwrap().text, "A");
    let Some(Expr::Binary(mul)) = decl.init() else {
        panic!("a binary")
    };
    assert_eq!(mul.op(), Some(BinOp::Mul));
    let Some(Expr::Unary(neg)) = mul.lhs() else {
        panic!("unary")
    };
    assert_eq!(neg.op(), Some(UnOp::Neg));
    let Some(Expr::Cast(cast)) = mul.rhs() else {
        panic!("cast")
    };
    assert_eq!(cast.kind(), CastKind::Checked);
    assert!(matches!(cast.operand(), Some(Expr::Literal(l)) if l.kind() == LitKind::Int));
}

#[test]
fn field_index_and_call_expressions_chain() {
    let p = parse("t.ldh", "let A: u8 = foes[2].stats.hp + f(1, x: 2)\n");
    let file = p.file();
    let decl = file.items().next().unwrap().binding().unwrap();
    let Some(Expr::Binary(add)) = decl.init() else {
        panic!()
    };
    let Some(Expr::Field(hp)) = add.lhs() else {
        panic!()
    };
    assert_eq!(hp.name().unwrap().text, "hp");
    let Some(Expr::Field(stats)) = hp.base() else {
        panic!()
    };
    assert!(matches!(stats.base(), Some(Expr::Index(_))));
    let Some(Expr::Call(call)) = add.rhs() else {
        panic!()
    };
    let args: Vec<_> = call.args().collect();
    assert_eq!(args.len(), 2);
    assert!(args[0].label().is_none());
    assert_eq!(args[1].label().unwrap().text, "x");
}

#[test]
fn patterns_have_shapes() {
    let p = parse(
        "t.ldh",
        "fn f(a: Action) -> u8 {\n  match a {\n    Heal(t) => { return 1 }\n    Action.Run => { return 2 }\n    _ => { return 3 }\n  }\n  return 0\n}\n",
    );
    let file = p.file();
    let c = file.items().next().unwrap().callable().unwrap();
    let stmt = c.body().unwrap().stmts().next().unwrap();
    let Stmt::Match(m) = stmt else { panic!() };
    let shapes: Vec<_> = m.arms().map(|a| a.pattern().unwrap().shape()).collect();
    match &shapes[0] {
        PatternShape::Path { path, subs } => {
            assert_eq!(path.len(), 1);
            assert_eq!(subs.as_ref().unwrap().len(), 1);
        }
        _ => panic!(),
    }
    assert!(matches!(&shapes[1], PatternShape::Path { path, subs: None } if path.len() == 2));
    assert!(matches!(shapes[2], PatternShape::Wildcard));
}

#[test]
fn a_place_reads_its_base_and_segments() {
    let p = parse("t.ldh", "proc f() {\n  foes[i].hp -= 1\n}\n");
    let file = p.file();
    let c = file.items().next().unwrap().callable().unwrap();
    let Stmt::Assign(a) = c.body().unwrap().stmts().next().unwrap() else {
        panic!()
    };
    let place = a.place().unwrap();
    assert_eq!(place.base().unwrap().text, "foes");
    let segs = place.segments();
    assert!(matches!(segs[0], PlaceSeg::Index(_)));
    assert!(matches!(segs[1], PlaceSeg::Field(n) if n.text == "hp"));
    assert!(a.is_compound());
}

#[test]
fn types_have_shapes() {
    let p = parse(
        "t.ldh",
        "var a: u8[4] = x\nvar b: Hero? = none\nvar c: ring<Move, 8> = x\nvar d: map = x\n",
    );
    let file = p.file();
    let shapes: Vec<_> = file
        .items()
        .map(|i| i.binding().unwrap().ty().unwrap().shape())
        .collect();
    assert!(matches!(&shapes[0], TypeShape::Array { len: Some(4), .. }));
    assert!(matches!(
        &shapes[1],
        TypeShape::Named { optional: true, .. }
    ));
    assert!(matches!(&shapes[2], TypeShape::Ring { len: Some(8), .. }));
    assert!(matches!(&shapes[3], TypeShape::Keyword(n) if n.text == "map"));
}

#[test]
fn unions_records_and_actors_read_their_members() {
    let p = parse(
        "t.ldh",
        "union Action { Fight(who: u8, target: u8), Run }\nrecord S { hp: u8 = 1 }\nactor Hero: Pushable 16x16 {\n  hp: u8 = 3\n  every frame { hp += 1 }\n}\n",
    );
    let file = p.file();
    let items: Vec<_> = file.items().collect();
    let variants = items[0].variants();
    assert_eq!(variants.len(), 2);
    assert_eq!(variants[0].name().unwrap().text, "Fight");
    assert_eq!(variants[0].fields().count(), 2);
    assert_eq!(variants[1].fields().count(), 0);
    assert_eq!(items[1].record_fields().count(), 1);
    assert_eq!(items[2].conforms().len(), 1);
    let fields = items[2].fields();
    assert_eq!(fields[0].name().unwrap().text, "hp");
    assert!(fields[0].default().is_some());
}

#[test]
fn a_parse_knows_its_file_and_makes_spans() {
    let p = parse("t.ldh", "var a: u8 = 1\nvar b: u8 = 2\n");
    let span = p.span(18, 19);
    assert_eq!((span.file.as_str(), span.line, span.col), ("t.ldh", 2, 5));
    assert_eq!(p.file_name(), "t.ldh");
}
