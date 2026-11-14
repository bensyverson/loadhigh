use ldh_fuzz::Rng;

#[test]
fn it_is_splitmix64() {
    // The reference generator's first outputs from seed 0.
    let mut r = Rng::new(0);
    assert_eq!(r.next_u64(), 0xe220_a839_7b1d_cdaf);
    assert_eq!(r.next_u64(), 0x6e78_9e6a_a1b9_65f4);
    assert_eq!(r.next_u64(), 0x06c4_5d18_8009_454f);
}

#[test]
fn one_seed_gives_one_sequence() {
    let a: Vec<u64> = (0..50)
        .scan(Rng::new(42), |r, _| Some(r.next_u64()))
        .collect();
    let b: Vec<u64> = (0..50)
        .scan(Rng::new(42), |r, _| Some(r.next_u64()))
        .collect();
    let c: Vec<u64> = (0..50)
        .scan(Rng::new(43), |r, _| Some(r.next_u64()))
        .collect();
    assert_eq!(a, b);
    assert_ne!(a, c);
}

#[test]
fn each_case_has_its_own_sequence() {
    let first = |case| Rng::for_case(7, case).next_u64();
    assert_eq!(first(3), first(3));
    let firsts: std::collections::HashSet<u64> = (0..100).map(first).collect();
    assert_eq!(firsts.len(), 100);
    assert_ne!(
        Rng::for_case(7, 0).next_u64(),
        Rng::for_case(8, 0).next_u64()
    );
}

#[test]
fn below_stays_in_range_and_reaches_every_value() {
    let mut r = Rng::new(1);
    let mut seen = [false; 7];
    for _ in 0..1000 {
        let n = r.below(7);
        assert!(n < 7);
        seen[n] = true;
    }
    assert!(seen.iter().all(|s| *s));
    assert_eq!(r.below(0), 0);
}

#[test]
fn chance_is_roughly_its_odds() {
    let mut r = Rng::new(2);
    let hits = (0..4000).filter(|_| r.chance(1, 4)).count();
    assert!((800..1200).contains(&hits), "{hits} of 4000");
    assert!((0..100).all(|_| r.chance(1, 1)));
    assert!((0..100).all(|_| !r.chance(0, 5)));
}

#[test]
fn pick_takes_an_element_or_none() {
    let mut r = Rng::new(3);
    let xs = ["a", "b", "c"];
    for _ in 0..20 {
        assert!(xs.contains(r.pick(&xs).unwrap()));
    }
    let empty: [u8; 0] = [];
    assert_eq!(r.pick(&empty), None);
}
