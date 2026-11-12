//! Review rv43 m5: today's checker accepts `b.m.m….hp = 1` with 60000
//! segments, and the Core holds that place flat. ldh-ir's `Place` nested
//! one `Box<Place>` per segment, so its derived `Drop` recursed once per
//! segment and overflowed the stack (the probe aborted its test binary).
//! A flat place is built, cloned, compared, printed and dropped by loops.

use ldh_ir::ast::*;

use crate::ast_fixture::*;

#[test]
fn rv43_an_ldh_ir_place_of_sixty_thousand_segments_drops() {
    let origin = Origin::hidden(FileId(0), Span { start: 0, end: 0 }, Hidden::Implied);
    let mut p = Place::base(Type::V2, origin, PlaceBase::Name(Name::Local(LocalSlot(4))));
    for _ in 0..60_000 {
        p = p.field(FieldIx(0), Type::V2);
    }
    assert_eq!(p.segs.len(), 60_000);
    let copy = p.clone();
    assert_eq!(copy, p);
    let shown = show_place(&p);
    assert_eq!(shown.len(), "v".len() + 60_000 * ".x".len());
    drop(copy);
    drop(p);
}
