//! `--dry-run`'s unified diff, made from the edits themselves rather than
//! by comparing texts: each edit marks the lines it touches, lines touched
//! by edits that meet merge into one region, and regions within twice the
//! context of each other share a hunk.

use ldh_diag::Edit;

/// Lines of context around each hunk, as `diff -u` gives.
const CONTEXT: usize = 3;

/// A run of whole old lines, `first..end` (0-based), and the new text that
/// replaces them.
struct Region {
    first: usize,
    end: usize,
    new: Vec<String>,
}

/// The unified diff of file `name`, whose text was `before`, under `edits`
/// (in source order, none conflicting); empty when they change nothing.
pub(crate) fn unified(name: &str, before: &str, edits: &[&Edit]) -> String {
    let old: Vec<&str> = before.split_inclusive('\n').collect();
    let starts = line_starts(&old);
    let regions = regions(before, &starts, edits);
    if regions.is_empty() {
        return String::new();
    }
    let mut out = format!("--- {name}\n+++ {name}\n");
    // How many more lines the new text has than the old, before a region.
    let mut shift: isize = 0;
    let mut i = 0;
    while i < regions.len() {
        let mut j = i;
        while j + 1 < regions.len() && regions[j + 1].first - regions[j].end <= 2 * CONTEXT {
            j += 1;
        }
        let from = regions[i].first.saturating_sub(CONTEXT);
        let to = (regions[j].end + CONTEXT).min(old.len());
        let mut body = String::new();
        let mut new_count = 0;
        let mut at = from;
        let mut hunk_shift = 0isize;
        for r in &regions[i..=j] {
            for line in &old[at..r.first] {
                push(&mut body, ' ', line);
                new_count += 1;
            }
            for line in &old[r.first..r.end] {
                push(&mut body, '-', line);
            }
            for line in &r.new {
                push(&mut body, '+', line);
                new_count += 1;
            }
            hunk_shift += r.new.len() as isize - (r.end - r.first) as isize;
            at = r.end;
        }
        for line in &old[at..to] {
            push(&mut body, ' ', line);
            new_count += 1;
        }
        let old_count = to - from;
        let new_from = (from as isize + shift) as usize;
        out.push_str(&format!(
            "@@ -{} +{} @@\n",
            range(from, old_count),
            range(new_from, new_count)
        ));
        out.push_str(&body);
        shift += hunk_shift;
        i = j + 1;
    }
    out
}

/// A hunk's `start,count`: 1-based, and for an empty range the line
/// before it, as `diff -u` writes it.
fn range(from: usize, count: usize) -> String {
    if count == 0 {
        format!("{from},0")
    } else {
        format!("{},{count}", from + 1)
    }
}

fn push(out: &mut String, mark: char, line: &str) {
    out.push(mark);
    out.push_str(line);
    if !line.ends_with('\n') {
        out.push_str("\n\\ No newline at end of file\n");
    }
}

/// The byte offset where each line starts.
fn line_starts(lines: &[&str]) -> Vec<usize> {
    let mut at = 0;
    lines
        .iter()
        .map(|l| {
            let s = at;
            at += l.len();
            s
        })
        .collect()
}

/// The 0-based line holding byte `offset` (the last line for the end).
fn line_of(starts: &[usize], offset: usize) -> usize {
    starts.partition_point(|&s| s <= offset).saturating_sub(1)
}

/// The regions the edits touch, merged where they share or meet a line.
fn regions(before: &str, starts: &[usize], edits: &[&Edit]) -> Vec<Region> {
    let line_count = starts.len();
    // Each region's old lines, and the edits inside it.
    let mut spans: Vec<(usize, usize, Vec<&Edit>)> = Vec::new();
    for e in edits {
        let first = line_of(starts, e.span.start);
        let mut last = line_of(starts, e.span.end.saturating_sub(1).max(e.span.start));
        // An edit that takes a line's break joins it to the next line, which
        // the region must hold too.
        let takes_break = e.span.end > e.span.start
            && before.as_bytes()[e.span.end - 1] == b'\n'
            && !e.replacement.ends_with('\n');
        if takes_break && e.span.end < before.len() {
            last += 1;
        }
        let end = (last + 1).min(line_count.max(1));
        match spans.last_mut() {
            Some((_, prev_end, list)) if first < *prev_end => {
                *prev_end = (*prev_end).max(end);
                list.push(e);
            }
            _ => spans.push((first, end, vec![e])),
        }
    }
    spans
        .into_iter()
        .filter_map(|(first, end, list)| {
            let from = starts.get(first).copied().unwrap_or(before.len());
            let to = starts.get(end).copied().unwrap_or(before.len());
            let mut text = String::new();
            let mut at = from;
            for e in list {
                text.push_str(&before[at..e.span.start]);
                text.push_str(&e.replacement);
                at = e.span.end;
            }
            text.push_str(&before[at..to]);
            let new: Vec<String> = text.split_inclusive('\n').map(str::to_owned).collect();
            let old: Vec<&str> = before[from..to].split_inclusive('\n').collect();
            (new != old).then_some(Region { first, end, new })
        })
        .collect()
}
