use ldh_tables::*;

#[test]
fn xorshift_steps_by_7_9_8() {
    // 1 ^ (1 << 7) = 129; 129 ^ (129 >> 9) = 129; 129 ^ (129 << 8) = 33153.
    assert_eq!(xorshift16(1), 33153);
    assert_eq!(xorshift16(0), 0);
}

#[test]
fn a_zero_seed_is_refused() {
    // Rulings ▸ Twenty-eighth round 7: state 0 never leaves 0.
    assert_eq!(RandStream::new(0), Err(ZeroSeed));
    assert_eq!(RandStream::new(7).map(RandStream::state), Ok(7));
}

#[test]
fn rand_reduces_the_next_state_into_the_range() {
    let mut s = RandStream::DEFAULT;
    assert_eq!(s.rand(0, 1), 1);
    assert_eq!(s.state(), 33153);
    let mut s = RandStream::DEFAULT;
    assert_eq!(s.rand(10, 10), 10);
}

#[test]
fn the_full_range_takes_the_whole_step() {
    let mut s = RandStream::DEFAULT;
    let want = (i32::from(i16::MIN) + 33153) as i16;
    assert_eq!(s.rand(i16::MIN, i16::MAX), want);
}
