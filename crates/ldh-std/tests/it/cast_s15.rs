//! The music app's `CAST` (05-kernel-sequencer.md ▸ What it looks like in a
//! program) is spike S15's cast as Ben ruled it by ear (rulings ▸
//! Eighty-fourth round 7), in the kernel's units: each of the fourteen
//! surviving `Inst`s here is read from the part and compared with the
//! creature's line in `fixtures/roms/s15/cast.asm`, so a mistranscription
//! fails. Breadcat's is exempt: Ben moved it to the drums on 2026-11-28 with
//! a kit S15 never heard (05 Revision 1945), so only its six-drum shape is
//! checked here. A kit stores six drums (Revision 1969); its first three are
//! S15's, and its last three are what Revision 1965 held from them, so the
//! band sounds as it did.
//!
//! The units differ in three places: S15's octave is `low` (pulse from C4,
//! 36; the wave from C2, 12); a wave creature's three levels and stage ticks
//! are its envelope's level, way and pace, compared through the levels
//! `std.sequencer` steps through (`settle`); and a slide's sweep is NR10's
//! fields.

const PART: &str = include_str!("../../../../project/design/05-kernel-sequencer.md");
const ASM: &str = include_str!("../../../../fixtures/roms/s15/cast.asm");

#[derive(Debug, Clone, PartialEq)]
enum Value {
    Num(i64),
    Member(String),
    Call(String, Vec<(Option<String>, Value)>),
    List(Vec<Value>),
}

/// A creature in the kernel's terms, every field filled in with `Inst`'s
/// defaults where the part leaves it out.
#[derive(Debug, PartialEq)]
struct Inst {
    level: i64,
    down: bool,
    pace: i64,
    length: i64,
    wobble: i64,
    low: i64,
    slide: (i64, bool, i64),
    land: i64,
    kit: Option<Vec<(i64, i64, i64)>>,
}

fn default_inst() -> Inst {
    Inst {
        level: 15,
        down: true,
        pace: 0,
        length: 0,
        wobble: 0,
        low: 36,
        slide: (0, false, 0),
        land: 0,
        kit: None,
    }
}

struct Parser<'a> {
    s: &'a [u8],
    at: usize,
}

impl Parser<'_> {
    fn skip(&mut self) {
        while self.at < self.s.len() {
            if self.s[self.at].is_ascii_whitespace() {
                self.at += 1;
            } else if self.s[self.at..].starts_with(b"//") {
                while self.at < self.s.len() && self.s[self.at] != b'\n' {
                    self.at += 1;
                }
            } else {
                break;
            }
        }
    }

    fn eat(&mut self, c: u8) -> bool {
        self.skip();
        if self.s.get(self.at) == Some(&c) {
            self.at += 1;
            true
        } else {
            false
        }
    }

    fn word(&mut self) -> String {
        self.skip();
        let start = self.at;
        while self.at < self.s.len()
            && (self.s[self.at].is_ascii_alphanumeric() || b"_.".contains(&self.s[self.at]))
        {
            self.at += 1;
        }
        String::from_utf8(self.s[start..self.at].to_vec()).expect("ascii")
    }

    fn value(&mut self) -> Value {
        if self.eat(b'[') {
            let mut items = Vec::new();
            while !self.eat(b']') {
                items.push(self.value());
                self.eat(b',');
            }
            return Value::List(items);
        }
        let w = self.word();
        if let Some(member) = w.strip_prefix('.') {
            return Value::Member(member.to_string());
        }
        if let Ok(n) = w.parse() {
            return Value::Num(n);
        }
        assert!(self.eat(b'('), "a call after {w:?}");
        let mut args = Vec::new();
        while !self.eat(b')') {
            let save = self.at;
            let name = self.word();
            let arg = if self.eat(b':') {
                (Some(name), self.value())
            } else {
                self.at = save;
                (None, self.value())
            };
            args.push(arg);
            self.eat(b',');
        }
        Value::Call(w, args)
    }
}

fn num(v: &Value) -> i64 {
    match v {
        Value::Num(n) => *n,
        other => panic!("a number, not {other:?}"),
    }
}

fn down(v: &Value) -> bool {
    match v {
        Value::Member(m) => m == "down",
        other => panic!("a way, not {other:?}"),
    }
}

fn fields(v: &Value, ty: &str) -> Vec<(String, Value)> {
    match v {
        Value::Call(name, args) if name == ty => args
            .iter()
            .map(|(n, a)| (n.clone().expect("a named field"), a.clone()))
            .collect(),
        other => panic!("a {ty}, not {other:?}"),
    }
}

/// The part's `CAST`, read as the kernel would fill each `Inst` in, with
/// each entry's comment naming its creature.
fn part_cast() -> Vec<(String, Inst)> {
    let start = PART
        .find("let CAST: sequencer.Inst[15] = ")
        .expect("the part's CAST");
    let text = &PART[start + "let CAST: sequencer.Inst[15] = ".len()..];
    let mut p = Parser {
        s: text.as_bytes(),
        at: 0,
    };
    let Value::List(items) = p.value() else {
        panic!("CAST is a list")
    };
    let names: Vec<String> = text[..p.at]
        .lines()
        .filter(|l| l.contains("sequencer.Inst("))
        .map(|l| {
            l.split("//")
                .nth(1)
                .expect("every cast entry is named")
                .split(':')
                .next()
                .unwrap()
                .trim()
                .to_string()
        })
        .collect();
    assert_eq!(items.len(), names.len(), "a name for every entry");
    items
        .iter()
        .zip(names)
        .map(|(v, name)| (name, inst(v)))
        .collect()
}

fn inst(v: &Value) -> Inst {
    let mut i = default_inst();
    for (name, a) in fields(v, "sequencer.Inst") {
        match name.as_str() {
            "env" => {
                for (n, e) in fields(&a, "sound.Env") {
                    match n.as_str() {
                        "level" => i.level = num(&e),
                        "way" => i.down = down(&e),
                        "pace" => i.pace = num(&e),
                        other => panic!("Env has no {other}"),
                    }
                }
            }
            "length" => i.length = num(&a),
            "wobble" => i.wobble = num(&a),
            "low" => i.low = num(&a),
            "land" => i.land = num(&a),
            "slide" => {
                for (n, e) in fields(&a, "sound.Sweep") {
                    match n.as_str() {
                        "pace" => i.slide.0 = num(&e),
                        "way" => i.slide.1 = down(&e),
                        "shift" => i.slide.2 = num(&e),
                        other => panic!("Sweep has no {other}"),
                    }
                }
            }
            "kit" => {
                let Value::List(drums) = a else {
                    panic!("a kit is a list")
                };
                let kit = drums
                    .iter()
                    .map(|d| {
                        let f = fields(d, "sequencer.Drum");
                        let get = |k: &str| {
                            f.iter()
                                .find(|(n, _)| n == k)
                                .map(|(_, v)| num(v))
                                .expect("each drum's field written out")
                        };
                        (get("rate"), get("pace"), get("length"))
                    })
                    .collect();
                i.kit = Some(kit);
            }
            other => panic!("Inst has no {other}"),
        }
    }
    i
}

/// The wave volumes `std.sequencer` steps a note through, 1 full, 2 half, 3
/// a quarter, as `settle` and `wave_level` compute them.
fn wave_stages(level: i64, down: bool, pace: i64) -> [i64; 3] {
    let first = match level {
        0 => 0,
        1..=5 => 3,
        6..=11 => 2,
        _ => 1,
    };
    let at = |n: i64| {
        if pace == 0 || first == 0 {
            first
        } else if down {
            (first + n).min(3)
        } else {
            (first - n).max(1)
        }
    };
    [at(0), at(1), at(2)]
}

fn lv(name: &str) -> i64 {
    match name {
        "LV_FULL" => 1,
        "LV_HALF" => 2,
        "LV_QUARTER" => 3,
        other => panic!("no level {other}"),
    }
}

/// Each creature line of S15's cast: its macro, its arguments and its name.
fn asm_cast() -> Vec<(String, Vec<String>, String)> {
    let body = &ASM[ASM.find("Cast::").expect("the Cast label")..];
    body.lines()
        .filter_map(|l| {
            let l = l.trim();
            let (mac, rest) = l.split_once(char::is_whitespace)?;
            if !["PULSE", "WAVE", "NOISE"].contains(&mac) {
                return None;
            }
            let (args, comment) = rest.split_once(';').expect("a named creature");
            let args = args.split(',').map(|a| a.trim().to_string()).collect();
            let name = comment.split(':').next().unwrap_or("").trim().to_string();
            Some((mac.to_string(), args, name))
        })
        .collect()
}

#[test]
fn the_parts_cast_is_spike_s15s_cast_in_the_kernels_units() {
    let part = part_cast();
    let spike = asm_cast();
    assert_eq!(part.len(), 15, "fifteen creatures in the part");
    assert_eq!(spike.len(), 15, "fifteen creatures in S15");
    for (name, inst) in &part {
        let Some((mac, a, _)) = spike.iter().find(|(_, _, n)| n == name) else {
            panic!("S15 has no {name}");
        };
        // Ben moved Breadcat to the drums on 2026-11-28, with a kit S15 never
        // heard; the other fourteen are still the sounds he ruled by ear.
        if name == "Breadcat" {
            let kit = inst.kit.as_ref().expect("Breadcat now plays drums");
            assert_eq!(kit.len(), 6, "Breadcat: a six-drum kit");
            assert!(
                kit.iter().all(|(rate, _, _)| (32..=59).contains(rate)),
                "Breadcat: rates within the noise voice's 32 to 59: {kit:?}"
            );
            for (other, i) in &part {
                if other != name && i.kit.is_some() {
                    assert_ne!(
                        i.kit.as_ref(),
                        inst.kit.as_ref(),
                        "{other} shares Breadcat's kit"
                    );
                }
            }
            continue;
        }
        let n = |k: usize| -> i64 { a[k].parse().unwrap_or_else(|_| panic!("{name}: {a:?}")) };
        match mac.as_str() {
            "PULSE" => {
                let slide = match a[6].as_str() {
                    "SLIDE_NONE" => (0, false, 0),
                    way => (n(7), way == "SLIDE_DOWN", n(8)),
                };
                let want = Inst {
                    level: n(0),
                    down: a[1] == "ENV_DOWN",
                    pace: n(2),
                    length: n(3),
                    wobble: n(4),
                    low: 36 + n(5),
                    slide,
                    land: if a[6] == "SLIDE_NONE" { 0 } else { n(9) },
                    kit: None,
                };
                assert_eq!(*inst, want, "{name}");
            }
            "WAVE" => {
                let stages = [lv(&a[0]), lv(&a[1]), lv(&a[2])];
                assert_eq!(
                    wave_stages(inst.level, inst.down, inst.pace),
                    stages,
                    "{name}: the levels it steps through"
                );
                assert_eq!(inst.pace, n(3), "{name}: the stage's ticks");
                assert_eq!(
                    (inst.length, inst.wobble, inst.low),
                    (n(4), n(5), 12 + n(6)),
                    "{name}: length, wobble, low"
                );
                assert_eq!(
                    (inst.slide, inst.land, &inst.kit),
                    ((0, false, 0), 0, &None),
                    "{name}"
                );
            }
            _ => {
                let first = [(n(1), n(2), n(3)), (n(4), n(5), n(6)), (n(7), n(8), n(9))];
                let kit = inst.kit.as_ref().expect("a noise creature's kit");
                assert_eq!(inst.level, n(0), "{name}: the level");
                assert_eq!(
                    &kit[..3],
                    &first[..],
                    "{name}: the kit's first three, S15's"
                );
                // Revision 1965's held drums, now stored (Revision 1969): the open hat on the
                // closed hat's rate and pace held 24 longer, the tom on the snare's five lower and
                // 12 longer, the crash on the closed hat's rate with the fastest fade and 42 longer.
                let (_, _, hat_len) = first[2];
                let (snare_rate, snare_pace, snare_len) = first[1];
                let want = [
                    (first[2].0, first[2].1, (hat_len + 24).min(60)),
                    (
                        (snare_rate - 5).max(32),
                        snare_pace,
                        (snare_len + 12).min(34),
                    ),
                    (first[2].0, 1, (hat_len + 42).min(60)),
                ];
                assert_eq!(&kit[3..], &want[..], "{name}: the kit's held three");
            }
        }
    }
}
