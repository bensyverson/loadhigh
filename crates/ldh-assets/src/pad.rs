//! A sheet's frames padded with clear rows (rulings ▸ Eighty-ninth round
//! 3, question 565 (a)), on the canonical pixel text gbcli's `pixels` op
//! writes for the sheet (gbcli project/2026-11-08-pixel-text-design.md):
//! the sheet read as pixel text, each `rows` block moved down to its
//! frame's padded place, and the gap under each frame row painted clear.
//! Text, not pixels, so ldh-assets needs no PNG decoder: gbcli reads the
//! PNG and reads the padded text back, both forms its own.

use std::collections::BTreeSet;

use crate::plan::Pad;

/// The first line of pixel text.
const FORMAT_LINE: &str = "format gbcli-pixels 1";

/// `text`, canonical pixel text in rows of a sheet of `pad`'s frames, with
/// each frame padded to `pad.padded` high; why not, when the text is not
/// a layout of rows this can move.
pub fn pad_text(text: &str, pad: Pad) -> Result<String, String> {
    if pad.width == 0 || pad.height == 0 || pad.padded < pad.height {
        return Err(format!(
            "{}x{} frames cannot be padded to {} high",
            pad.width, pad.height, pad.padded
        ));
    }
    let mut header: Vec<String> = Vec::new();
    let mut legend: BTreeSet<char> = BTreeSet::new();
    let mut clear = None;
    let mut size = None;
    let mut blocks: Vec<(u32, u32, Vec<&str>)> = Vec::new();
    let mut open = false;
    for line in text.lines() {
        let words = words(line);
        let Some(&first) = words.first() else {
            // A blank line ends a block; a comment-only line is skipped,
            // even inside one.
            if line.trim().is_empty() {
                open = false;
            }
            continue;
        };
        if open && words.len() == 1 && !is_directive(first) {
            if let Some(b) = blocks.last_mut() {
                b.2.push(first);
            }
            continue;
        }
        open = false;
        match first {
            "rows" => {
                let at = |i: usize| match words.get(i) {
                    None => Ok(0),
                    Some(w) => w
                        .parse::<u32>()
                        .map_err(|_| format!("`{line}`: no position")),
                };
                blocks.push((at(1)?, at(2)?, Vec::new()));
                open = true;
            }
            "size" => {
                let n = |i: usize| words.get(i).and_then(|w| w.parse::<u32>().ok());
                let (Some(w), Some(h)) = (n(1), n(2)) else {
                    return Err(format!("`{line}`: no size"));
                };
                size = Some((w, h));
                header.push(format!("size {w} {}", h / pad.height * pad.padded));
            }
            "color" => {
                let symbol = words
                    .get(1)
                    .and_then(|w| w.chars().next())
                    .ok_or_else(|| format!("`{line}`: no character"))?;
                legend.insert(symbol);
                if words.get(2) == Some(&"clear") {
                    clear = Some(symbol);
                }
                header.push(line.to_owned());
            }
            "format" => header.push(line.to_owned()),
            other => {
                return Err(format!(
                    "`{other}` is not a layout of rows the padding moves"
                ));
            }
        }
    }
    let Some((width, height)) = size else {
        return Err("no `size` line".into());
    };
    if header.first().map(String::as_str) != Some(FORMAT_LINE) {
        return Err(format!("not `{FORMAT_LINE}`"));
    }
    if !height.is_multiple_of(pad.height) || !width.is_multiple_of(pad.width) {
        return Err(format!(
            "a {width}x{height} sheet is not whole {}x{} frames",
            pad.width, pad.height
        ));
    }
    let clear = match clear {
        Some(c) => c,
        None => {
            // Pixel text's legend characters: printable ASCII but `#`.
            let c = ('!'..='~')
                .find(|c| *c != '#' && !legend.contains(c))
                .ok_or("the legend uses every character")?;
            header.push(format!("color {c} clear"));
            c
        }
    };
    let mut out = String::new();
    for h in &header {
        out.push_str(h);
        out.push('\n');
    }
    for (x, y, rows) in &blocks {
        // gbcli lays rows out by the frame size in the file's name, which
        // need not be the declaration's, so a block is split where it
        // crosses one of the declared frame rows.
        let mut part = 0;
        while part < rows.len() {
            let at = y + part as u32;
            let (band, within) = (at / pad.height, at % pad.height);
            let take = ((pad.height - within) as usize).min(rows.len() - part);
            out.push_str(&format!("\nrows {x} {}\n", band * pad.padded + within));
            for r in &rows[part..part + take] {
                out.push_str(r);
                out.push('\n');
            }
            part += take;
        }
    }
    let gap: String = std::iter::repeat_n(clear, width as usize).collect();
    for band in 0..height / pad.height {
        out.push_str(&format!("\nrows 0 {}\n", band * pad.padded + pad.height));
        for _ in pad.height..pad.padded {
            out.push_str(&gap);
            out.push('\n');
        }
    }
    Ok(out)
}

/// A line's words before its comment: `#` alone, followed by a space or
/// a tab or ending the line, starts one (`#aaaaaa` is a color).
fn words(line: &str) -> Vec<&str> {
    line.split_whitespace().take_while(|w| *w != "#").collect()
}

fn is_directive(word: &str) -> bool {
    matches!(
        word,
        "format" | "size" | "color" | "fill" | "rows" | "tile" | "map"
    )
}
