//! The spawn walk (ldh-ir spawns.rs) follows every default a place's
//! start runs (review rv171 F1): a field written with no default starts at
//! its type's defaults (04 ▸ Power-on; 03 ▸ Records), through nested
//! records, array elements and a union's first variant's payload. (A
//! construction, a bare payload variant's included, cannot leave out a
//! field with no default: D-ARG-COUNT.)

fn kinds_warned(src: &str) -> Vec<String> {
    let sources = [ldh_check::SourceFile {
        name: "t.ldh".into(),
        text: src.into(),
    }];
    let ds = ldh_check::check_sources(&sources, &ldh_check::CheckOptions::default())
        .expect("no --target")
        .diagnostics;
    let errors: Vec<_> = ds
        .iter()
        .filter(|d| d.severity == ldh_diag::Severity::Error)
        .map(|d| format!("{}: {}", d.code.name(), d.message))
        .collect();
    assert!(errors.is_empty(), "{errors:?}\n{src}");
    ds.iter()
        .filter(|d| d.code == ldh_diag::Code::KindNeverSpawned)
        .map(|d| d.message.clone())
        .collect()
}

/// `Q.b`'s default spawns a Spark.
const SPARK: &str = "actor Spark 8x8 { }
pool sparks: Spark[2]
proc make() -> u8 {
  spawn Spark() in sparks else { return 0 }
  return 1
}
record Q { b: u8 = make() }
";

fn live(rest: &str) {
    let src = format!("{SPARK}{rest}");
    assert_eq!(kinds_warned(&src), Vec::<String>::new(), "{src}");
}

#[test]
fn a_record_nested_with_no_default_reaches_its_fields_defaults() {
    live("record P { q: Q }\nactor Hero 8x8 { p: P }\nscene S { spawn Hero }\nstart S\n");
}

#[test]
fn an_array_fields_elements_start_at_their_types_defaults() {
    live("actor Hero 8x8 { qs: Q[2] }\nscene S { spawn Hero }\nstart S\n");
}

#[test]
fn a_unions_first_variants_payload_starts_at_its_types_defaults() {
    live("union U { A(q: Q), B }\nscene S {\n  u: U\n  wait 1\n}\nstart S\n");
}

/// A field of a scene's that another scene's start never runs is still
/// live where its own scene starts: the kind counts once.
#[test]
fn the_type_default_of_one_scene_of_several_is_enough() {
    live("scene T {\n  wait 1\n}\nscene S {\n  q: Q\n  goto T\n}\nstart S\n");
}

/// A kind no scene's start reaches is still warned of.
#[test]
fn a_type_no_place_starts_spawns_nothing() {
    let src = format!("{SPARK}scene S {{\n  wait 1\n}}\nstart S\n");
    assert_eq!(kinds_warned(&src).len(), 1, "{src}");
}
