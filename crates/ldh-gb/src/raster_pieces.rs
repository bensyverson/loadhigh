//! A scene's raster schedule as pieces (raster.rs): its stretches merged
//! with its window's splits (rulings ▸ Hundred-nineteenth round 1), and the
//! arming each piece's entry and handler share.

use ldh_ir::lir::{Scene, Source, Stretch};

use crate::hud::Split;

/// The screen's lines (dmg).
pub(crate) const LINES: u8 = 144;

/// One stretch of a scene's merged schedule: the stretch, the line of the
/// shown page each axis of one value reads it at ([x, y, show]), and the
/// HUD split its entry also makes.
#[derive(Clone, Debug)]
pub(crate) struct Piece {
    pub(crate) st: Stretch,
    pub(crate) from: [u8; 3],
    pub(crate) split: Option<Split>,
}

/// One schedule of scene `scene`: its pieces, the prefix of its entries'
/// labels, and whether the scene's bands write LCDC (a `show` band
/// anywhere in it, in either of its schedules).
pub(crate) struct Sched<'a> {
    pub(crate) tag: &'static str,
    pub(crate) scene: &'a Scene,
    pub(crate) pieces: Vec<Piece>,
    pub(crate) show: bool,
}

/// The label of the entry for piece `j` (j ≥ 1) of schedule `tag`.
pub(crate) fn entry(tag: &str, si: usize, j: usize) -> String {
    format!("{tag}{si}_{j}")
}

/// The handler a piece's lines' HBlanks jump to, for a piece by line.
fn handler(si: usize, j: usize, st: &Stretch) -> Option<String> {
    if st.show == Source::Lines {
        // Written for its piece (raster_show.rs ▸ handler), since what it
        // writes to LCDC depends on the piece.
        return Some(format!("RasterLineS{si}_{j}"));
    }
    match (st.x == Source::Lines, st.y == Source::Lines) {
        (true, true) => Some("RasterLineXY".to_owned()),
        (true, false) => Some("RasterLineX".to_owned()),
        (false, true) => Some("RasterLineY".to_owned()),
        (false, false) => None,
    }
}

/// What arms piece `j`'s lines and the entry after it: the handler the
/// next STAT interrupt runs, whether the piece is by line (its HBlank
/// source on), the entry after its lines, and the next entry's line
/// (None: no entry follows, LYC past the screen).
pub(crate) fn arming(sc: &Sched<'_>, si: usize, j: usize) -> (String, bool, String, Option<u8>) {
    let st = &sc.pieces[j].st;
    let next = sc.pieces.get(j + 1);
    let after = next.map_or("RasterNone".to_owned(), |_| entry(sc.tag, si, j + 1));
    let (jump, lines) = match handler(si, j, st) {
        Some(h) => (h, true),
        None => (after.clone(), false),
    };
    (jump, lines, after, next.map(|n| n.st.first - 1))
}

/// Scene `s`'s stretches merged with its window's splits: each split at
/// line L (written in L's HBlank, for line L + 1) becomes an entry at L,
/// so the stretch holding line L + 1 is cut there. A cut piece of a
/// stretch by line keeps its axis by line when two lines or more are
/// left, else becomes one value read at its line (the fill wrote every
/// line); an axis of one value keeps reading the line its stretch began
/// at, the only one the fill wrote. A split at line 143 (a top HUD of 18
/// rows) gets an entry of its own, past the last stretch.
pub(crate) fn merged(s: &Scene, stretches: &[Stretch]) -> Vec<Piece> {
    let mut out: Vec<Piece> = stretches
        .iter()
        .map(|st| Piece {
            st: *st,
            from: [st.first; 3],
            split: None,
        })
        .collect();
    if s.window_rows == 0 {
        return out;
    }
    for split in crate::hud::splits(s).1 {
        let cut = split.line + 1;
        if cut >= LINES {
            out.push(Piece {
                st: Stretch {
                    first: LINES,
                    end: LINES,
                    x: Source::Camera,
                    y: Source::Camera,
                    show: Source::Camera,
                },
                from: [LINES; 3],
                split: Some(split),
            });
            continue;
        }
        let Some(i) = out.iter().position(|x| x.st.first <= cut && cut < x.st.end) else {
            continue;
        };
        if out[i].st.first == cut {
            out[i].split = Some(split);
            continue;
        }
        let old = out[i].clone();
        let side = |first: u8, end: u8, src: Source, from: u8| match src {
            Source::Lines if end - first < 2 => (Source::Fixed, first),
            Source::Lines => (Source::Lines, first),
            other => (other, from),
        };
        let piece = |first: u8, end: u8, split: Option<Split>| {
            let (x, fx) = side(first, end, old.st.x, old.from[0]);
            let (y, fy) = side(first, end, old.st.y, old.from[1]);
            let (show, fs) = side(first, end, old.st.show, old.from[2]);
            Piece {
                st: Stretch {
                    first,
                    end,
                    x,
                    y,
                    show,
                },
                from: [fx, fy, fs],
                split,
            }
        };
        out[i] = piece(old.st.first, cut, old.split);
        out.insert(i + 1, piece(cut, old.st.end, Some(split)));
    }
    out
}

/// A scene's stretches with every `show` band's lines taken as shown: the
/// schedule a frame runs when its fill found every line shown (raster.rs ▸
/// data), which costs a scene nothing but its other bands and splits.
pub(crate) fn idle(stretches: &[Stretch]) -> Vec<Stretch> {
    let quiet = |st: &Stretch| [st.x, st.y, st.show].iter().all(|s| *s == Source::Camera);
    let mut out: Vec<Stretch> = Vec::new();
    for st in stretches {
        let st = Stretch {
            show: Source::Camera,
            ..*st
        };
        match out.last_mut() {
            Some(prev) if quiet(prev) && quiet(&st) => prev.end = st.end,
            _ => out.push(st),
        }
    }
    out
}
