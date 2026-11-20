//! How a fixed-point value shows in a text hole (03 ▸ Templates ▸ Formats;
//! rulings ▸ Hundred-ninth round 2, question 789): bare, the shortest
//! decimal that reads back to the same value; with `.N`, N decimals
//! rounded half away from zero. One source for both executors.

/// The most decimals `.N` shows: a value with eight fraction bits is a
/// whole number of 256ths, and 256 divides 10^8, so its decimal expansion
/// ends by the eighth place and a ninth would always be 0.
pub const MAX_DECIMALS: u32 = 8;

/// The fewest decimals a bare hole needs: within half a thousandth of a
/// value is within 0.128 of a 256th, so three places always read back.
const SHORTEST_MAX: u32 = 3;

/// Raw `raw` (in 256ths, `fx` or `px`) as the shortest decimal that reads
/// back to it: the fewest places d, 0 to 3, whose nearest decimal (ties
/// away from zero) reads back to `raw` by the literal rule (nearest 256th,
/// ties away from zero; 04 ▸ 6), with no trailing zero, no `.` when d is
/// 0, and `-` before a negative value. `1/256` shows `0.004`, `26/256`
/// `0.1`, `384/256` `1.5`, `768/256` `3`.
pub fn fixed_shortest(raw: i64) -> String {
    let d = shortest_places(raw);
    fixed_places(raw, d)
}

/// The places [`fixed_shortest`] shows raw `raw` with: the fewest, 0 to
/// 3, whose nearest decimal reads back. It depends on the fraction's
/// byte alone (the ROM's table, ldh-gb textfixed.asm ▸ FixShortest), and
/// the decimal it picks never carries into the whole part.
pub fn shortest_places(raw: i64) -> u32 {
    let m = i128::from(raw).abs();
    (0..SHORTEST_MAX)
        .find(|&d| reads_back(nearest(m, d), d) == m)
        .unwrap_or(SHORTEST_MAX)
}

/// Raw `raw` (in 256ths) with exactly `places` decimals, rounded half away
/// from zero, the carry going into the whole part (`511/256` at two places
/// is `2.00`); `-` before a negative value that does not show as zero.
pub fn fixed_places(raw: i64, places: u32) -> String {
    let m = i128::from(raw).abs();
    signed(raw < 0, nearest(m, places), places)
}

/// The decimal of `places` places nearest to magnitude `m` (in 256ths), in
/// units of 10^-places, ties away from zero.
fn nearest(m: i128, places: u32) -> i128 {
    round_div(m * 10i128.pow(places), 256)
}

/// What `q` units of 10^-places read back as, in 256ths, by the literal
/// rule: nearest, ties away from zero (none arise for places ≤ 8).
fn reads_back(q: i128, places: u32) -> i128 {
    round_div(q * 256, 10i128.pow(places))
}

/// `n / d` for n ≥ 0 and d > 0, rounded half away from zero.
fn round_div(n: i128, d: i128) -> i128 {
    (2 * n + d) / (2 * d)
}

/// `q` units of 10^-places written out: its whole part, then `.` and
/// `places` digits when `places` is not 0; `-` first when `negative` and
/// `q` is not 0.
fn signed(negative: bool, q: i128, places: u32) -> String {
    let scale = 10i128.pow(places);
    let mut out = String::new();
    if negative && q != 0 {
        out.push('-');
    }
    out.push_str(&(q / scale).to_string());
    if places > 0 {
        let frac = q % scale;
        out.push('.');
        out.push_str(&format!("{frac:0width$}", width = places as usize));
    }
    out
}
