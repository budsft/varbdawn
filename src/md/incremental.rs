//! Analysing only the part of a note that a change touched.
//!
//! A note falls apart into runs of blocks: a new run starts after a blank
//! line, with a line that isn't indented and that no fenced code, HTML block
//! or `%%` comment is still open over. A change only re-parses the runs it
//! touches. What they need from the rest of the note comes along: footnotes
//! and link definitions elsewhere (as stand-ins that define them), and the
//! footnotes referred to before and after (for their numbers). When the change
//! could alter anything outside, the whole note is analysed again.

use super::{analyze, analyze_in, flag, kind, list, Analysis, Context};
use crate::text::Dirty;
use std::collections::BTreeSet;

/// Re-parsing more than this share of the note is no faster than all of it.
const MOST: usize = 3;

/// Lines that were analysed again: `from..to` of the new text, where there
/// were `to - delta` before. `None`: all of them.
pub type Changed = Option<(usize, usize, isize)>;

/// The analysis of `text`, given that of the text before the change `d`.
pub fn reanalyze(old: Analysis, text: &[u16], d: Dirty) -> (Analysis, Changed) {
    match region(&old, text, d) {
        Some((a, changed)) => (a, Some(changed)),
        None => (analyze(&String::from_utf16_lossy(text)), None),
    }
}

/// Whether line `l` of `a` starts a run; `first` is its first character.
fn fresh(a: &Analysis, l: usize, first: Option<u16>) -> bool {
    if l == 0 || l >= a.lines.len() {
        return true;
    }
    let (prev, line) = (&a.lines[l - 1], &a.lines[l]);
    prev.kind == kind::BLANK
        && prev.flags & flag::COMMENT == 0
        && line.kind != kind::BLANK
        && !matches!(line.kind, kind::CODE | kind::HTML | kind::MATH | kind::MATH_FENCE | kind::FM | kind::FM_FENCE)
        && line.list != list::CONT
        && line.flags & flag::COMMENT == 0
        && first.is_some_and(|c| c != u16::from(b' ') && c != u16::from(b'\t'))
}

fn region(old: &Analysis, text: &[u16], d: Dirty) -> Option<(Analysis, (usize, usize, isize))> {
    if d.all || old.lines.is_empty() {
        return None;
    }
    let old_len = usize::try_from(text.len() as isize - d.delta).ok()?;
    let old_end = usize::try_from(d.end as isize - d.delta).ok()?.min(old_len);
    let line_at = |pos: usize| old.lines.partition_point(|l| l.start as usize <= pos).saturating_sub(1);
    // The lines the change was in, before it.
    let (first, last) = (line_at(d.start), line_at(old_end));
    let added_lines = text.get(d.start..d.end)?.iter().filter(|&&c| c == u16::from(b'\n')).count();
    let dl = added_lines as isize - (last - first) as isize;
    // First character of an old line that the change didn't touch.
    let first_char = |l: usize| -> Option<u16> {
        let li = old.lines.get(l)?;
        let at = if l > last { (li.start as isize + d.delta) as usize } else { li.start as usize };
        (li.len > 0).then(|| text.get(at).copied()).flatten()
    };
    let mut r0 = first.saturating_sub(1);
    while !fresh(old, r0, first_char(r0)) {
        r0 -= 1;
    }
    let mut b = last + 2;
    while !fresh(old, b, first_char(b)) {
        b += 1;
    }
    let nlines = old.lines.len();
    loop {
        b = b.min(nlines);
        if (b - r0) * MOST > nlines && nlines > 200 {
            return None;
        }
        if let Some(a) = parse(old, text, d, r0, b, dl) {
            return Some((a, (r0, (b as isize + dl) as usize, dl)));
        }
        if b >= nlines {
            return None; // nothing left to take in
        }
        // Something is still open at its end: take the next run as well.
        b += 1;
        while !fresh(old, b, first_char(b)) {
            b += 1;
        }
    }
}

/// The labels in the order they first come up, which is that of the numbers.
fn unique<'a>(labels: impl Iterator<Item = &'a String>) -> Vec<&'a String> {
    let mut out: Vec<&String> = Vec::new();
    for l in labels {
        if !out.contains(&l) {
            out.push(l);
        }
    }
    out
}

/// Re-parse old lines `r0..b`, which are `r0..b + dl` now, and splice them in;
/// `None` if that isn't enough.
fn parse(old: &Analysis, text: &[u16], d: Dirty, r0: usize, b: usize, dl: isize) -> Option<Analysis> {
    let nlines = old.lines.len();
    let to_eof = b >= nlines;
    let (old_rs, old_re) = (old.lines[r0].start as usize, if to_eof { usize::try_from(text.len() as isize - d.delta).ok()? } else { old.lines[b].start as usize });
    let (rs, re) = (old_rs, (old_re as isize + d.delta) as usize);
    let region_lines = usize::try_from((b - r0) as isize + dl).ok()?;
    let inside = |pos: u32| (old_rs..old_re).contains(&(pos as usize)) || (to_eof && pos as usize == old_re);
    let in_lines = |l: u32| (r0..b).contains(&(l as usize));

    // Footnotes and link definitions outside, and the order of references.
    let mut stubs = String::new();
    let (mut before, mut after) = (Vec::new(), Vec::new());
    let mut defined = BTreeSet::new();
    for f in &old.footnotes {
        if inside(f.start) {
            continue;
        }
        match f.def {
            Some(_) => {
                if defined.insert(&f.label) {
                    stubs += &format!("[^{}]: x\n\n", f.label);
                }
            }
            None if (f.start as usize) < old_rs => before.push(f.label.clone()),
            None => after.push(f.label.clone()),
        }
    }
    for (line, label) in &old.refdefs {
        if !in_lines(*line) && defined.insert(label) {
            stubs += &format!("[{label}]: x\n\n");
        }
    }
    // Front matter only comes first, so stand-ins can't go before it.
    let mut src = String::from_utf16_lossy(text.get(rs..re)?);
    let prefix = if r0 == 0 {
        if !stubs.is_empty() {
            src += "\n\n";
            src += &stubs;
        }
        String::new()
    } else {
        stubs
    };
    let (p, p16) = (prefix.matches('\n').count(), prefix.encode_utf16().count() as u32);
    src.insert_str(0, &prefix);
    let a = analyze_in(&src, &Context { inside: r0 > 0, before: &before, after: &after });
    // A text ending in a line break has an empty line behind it.
    if a.lines.len() < p + region_lines {
        return None;
    }
    if !to_eof {
        let end = &a.lines[p + region_lines - 1];
        if end.kind != kind::BLANK || end.flags & flag::COMMENT != 0 {
            return None;
        }
    }

    // What was in the region and what is now.
    let (lines, n16) = (p..p + region_lines, re - rs);
    let mine = |pos: u32| pos >= p16 && ((pos - p16) as usize) < n16 || (to_eof && (pos - p16.min(pos)) as usize == n16 && pos >= p16);
    let old_defs: BTreeSet<_> = old.footnotes.iter().filter(|f| f.def.is_some() && inside(f.start)).map(|f| &f.label).collect();
    let new_defs: BTreeSet<_> = a.footnotes.iter().filter(|f| f.def.is_some() && mine(f.start)).map(|f| &f.label).collect();
    let old_refdefs: BTreeSet<_> = old.refdefs.iter().filter(|r| in_lines(r.0)).map(|r| &r.1).collect();
    let new_refdefs: BTreeSet<_> = a.refdefs.iter().filter(|r| lines.contains(&(r.0 as usize))).map(|r| &r.1).collect();
    if old_defs != new_defs || old_refdefs != new_refdefs {
        return None; // what refers to them elsewhere changes
    }
    let refs_here = a.footnotes.iter().filter(|f| f.def.is_none() && mine(f.start)).map(|f| &f.label);
    let new_order = unique(before.iter().chain(refs_here).chain(after.iter()));
    let old_order = unique(old.footnotes.iter().filter(|f| f.def.is_none()).map(|f| &f.label));
    if new_order != old_order {
        // Footnotes elsewhere may get other numbers.
        let at = |order: &[&String], l: &String| order.iter().position(|x| *x == l);
        if old.footnotes.iter().any(|f| !inside(f.start) && at(&old_order, &f.label) != at(&new_order, &f.label)) {
            return None;
        }
    }

    // Splice.
    let shift16 = |pos: u32| pos - p16 + rs as u32;
    let moved = |pos: u32| (pos as isize + d.delta) as u32;
    let dline = |l: u32| (l as isize + dl) as u32;
    let mut out = Analysis::default();
    let seg_from = a.lines[p].seg_start as usize;
    let seg_to = a.lines.get(p + region_lines).map_or(a.segs.len(), |l| l.seg_start as usize);
    let old_seg_from = old.lines[r0].seg_start as usize;
    let old_seg_to = old.lines.get(b).map_or(old.segs.len(), |l| l.seg_start as usize);
    let dseg = (seg_to - seg_from) as isize - (old_seg_to - old_seg_from) as isize;

    out.lines.extend_from_slice(&old.lines[..r0]);
    out.lines.extend(a.lines[lines.clone()].iter().map(|l| super::LineInfo { start: shift16(l.start), seg_start: (l.seg_start as usize - seg_from + old_seg_from) as u32, ..*l }));
    out.lines.extend(old.lines[b..].iter().map(|l| super::LineInfo { start: moved(l.start), seg_start: (l.seg_start as isize + dseg) as u32, ..*l }));
    out.segs.extend_from_slice(&old.segs[..old_seg_from]);
    out.segs.extend_from_slice(&a.segs[seg_from..seg_to]);
    out.segs.extend_from_slice(&old.segs[old_seg_to..]);
    out.counts.extend_from_slice(&old.counts[..r0]);
    out.counts.extend_from_slice(&a.counts[lines.clone()]);
    out.counts.extend_from_slice(&old.counts[b..]);
    out.words = out.counts.iter().map(|c| c.0).sum();
    out.chars = out.counts.iter().map(|c| c.1).sum();

    let here = |l: u32| lines.contains(&(l as usize));
    let to_line = |l: u32| (l as usize - p + r0) as u32;
    let old_before = |l: u32| (l as usize) < r0;
    let old_after = |l: u32| (l as usize) >= b;
    out.headings.extend(old.headings.iter().filter(|h| old_before(h.line)).cloned());
    out.headings.extend(a.headings.iter().filter(|h| here(h.line)).map(|h| super::Heading { line: to_line(h.line), ..h.clone() }));
    out.headings.extend(old.headings.iter().filter(|h| old_after(h.line)).map(|h| super::Heading { line: dline(h.line), ..h.clone() }));
    out.refdefs.extend(old.refdefs.iter().filter(|r| old_before(r.0)).cloned());
    out.refdefs.extend(a.refdefs.iter().filter(|r| here(r.0)).map(|r| (to_line(r.0), r.1.clone())));
    out.refdefs.extend(old.refdefs.iter().filter(|r| old_after(r.0)).map(|r| (dline(r.0), r.1.clone())));
    out.embeds.extend(old.embeds.iter().filter(|e| old_before(e.line)).cloned());
    out.embeds.extend(a.embeds.iter().filter(|e| here(e.line)).map(|e| super::Embed { line: to_line(e.line), ..e.clone() }));
    out.embeds.extend(old.embeds.iter().filter(|e| old_after(e.line)).map(|e| super::Embed { line: dline(e.line), ..e.clone() }));

    let old_pos_before = |pos: u32| (pos as usize) < old_rs;
    let old_pos_after = |pos: u32| (pos as usize) >= old_re && !to_eof;
    out.links.extend(old.links.iter().filter(|l| old_pos_before(l.start)).cloned());
    out.links.extend(a.links.iter().filter(|l| mine(l.start)).map(|l| super::LinkRef { start: shift16(l.start), end: shift16(l.end), ..l.clone() }));
    out.links.extend(old.links.iter().filter(|l| old_pos_after(l.start)).map(|l| super::LinkRef { start: moved(l.start), end: moved(l.end), ..l.clone() }));
    out.footnotes.extend(old.footnotes.iter().filter(|f| old_pos_before(f.start)).cloned());
    out.footnotes.extend(a.footnotes.iter().filter(|f| mine(f.start)).map(|f| super::Footnote {
        start: shift16(f.start),
        end: shift16(f.end),
        def: f.def.clone().map(|(t, at)| (t, shift16(at))),
        ..f.clone()
    }));
    out.footnotes.extend(old.footnotes.iter().filter(|f| old_pos_after(f.start)).map(|f| super::Footnote {
        start: moved(f.start),
        end: moved(f.end),
        def: f.def.clone().map(|(t, at)| (t, moved(at))),
        ..f.clone()
    }));

    // Tables, with their rows and cells.
    out.tables.extend(old.tables.iter().filter(|t| old_before(t.first)).cloned());
    let rows_before = out.tables.last().map_or(0, |t| (t.row_start + t.rows) as usize);
    out.table_rows.extend_from_slice(&old.table_rows[..rows_before]);
    let cells_before = out.table_rows.last().map_or(0, |r| (r.cell_start + r.cells) as usize);
    out.cells.extend_from_slice(&old.cells[..cells_before]);
    for t in a.tables.iter().filter(|t| here(t.first)) {
        let rows = &a.table_rows[t.row_start as usize..(t.row_start + t.rows) as usize];
        let row_start = out.table_rows.len() as u32;
        for r in rows {
            let cell_start = out.cells.len() as u32;
            out.cells.extend_from_slice(&a.cells[r.cell_start as usize..(r.cell_start + r.cells) as usize]);
            out.table_rows.push(super::TableRow { cell_start, ..*r });
        }
        out.tables.push(super::Table { first: to_line(t.first), row_start, ..t.clone() });
    }
    let after_tables: Vec<_> = old.tables.iter().filter(|t| old_after(t.first)).collect();
    if let Some(t0) = after_tables.first() {
        let (row_from, cell_from) = (t0.row_start as usize, old.table_rows[t0.row_start as usize].cell_start as usize);
        let (drow, dcell) = (out.table_rows.len() as isize - row_from as isize, out.cells.len() as isize - cell_from as isize);
        for t in &after_tables {
            out.tables.push(super::Table { first: dline(t.first), row_start: (t.row_start as isize + drow) as u32, ..(*t).clone() });
        }
        out.table_rows.extend(old.table_rows[row_from..].iter().map(|r| super::TableRow { cell_start: (r.cell_start as isize + dcell) as u32, ..*r }));
        out.cells.extend_from_slice(&old.cells[cell_from..]);
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::text::TextModel;

    const PIECES: &[&str] = &[
        "# Heading\n", "text with **bold** and [[link|alias]]\n", "\n", "\n", "\n", "- item\n", "  - nested\n", "1. one\n", "    indented\n",
        "```js\n", "```\n", "let x = 1;\n", "> quote\n", "> [!tip] Callout\n", "%%\n", "%% hidden %%\n", "<!--\n", "-->\n", "<div>\n",
        "$$\n", "x^2\n", "| a | b |\n", "|---|---|\n", "| 1 | 2 |\n", "see[^1] and[^n]\n", "[^1]: one\n", "[^n]: en\n", "[^z]: zed\n",
        "a [ref][r] link\n", "[r]: https://x.org\n", "---\n", "title: x\n", "![[pic.png]]\n", "#tag and https://x.org\n", "é 😀 中文\n", "  \n",
        "Setext\n", "===\n", "* [ ] task\n", "\t- tab\n", "[^1]\n",
    ];

    fn doc(seed: &mut u64, n: usize) -> String {
        (0..n).map(|_| PIECES[next(seed) % PIECES.len()]).collect()
    }
    fn next(seed: &mut u64) -> usize {
        *seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        (*seed >> 33) as usize
    }

    /// Random edits, each checked against analysing everything.
    #[test]
    fn same_as_everything() {
        let (mut seed, mut regions) = (7u64, 0);
        for round in 0..400 {
            let start = doc(&mut seed, 10 + round % 60);
            let mut m = TextModel::default();
            m.reset(start.encode_utf16().collect());
            m.take_dirty();
            let mut a = analyze(&start);
            for _ in 0..8 {
                // One to three changes between analyses, like fast typing.
                for _ in 0..1 + next(&mut seed) % 3 {
                    let len = m.text().len();
                    let pos = if len == 0 { 0 } else { next(&mut seed) % (len + 1) };
                    let remove = if pos == len { 0 } else { (next(&mut seed) % 12).min(len - pos) };
                    let insert: Vec<u16> = match next(&mut seed) % 4 {
                        0 => PIECES[next(&mut seed) % PIECES.len()].encode_utf16().collect(),
                        1 => "x".encode_utf16().collect(),
                        2 => "\n".encode_utf16().collect(),
                        _ => Vec::new(),
                    };
                    // Not inside a character made of two units.
                    let t = m.text();
                    if (pos > 0 && pos < t.len() && (0xDC00..0xE000).contains(&t[pos])) || (pos + remove < t.len() && (0xDC00..0xE000).contains(&t[pos + remove])) {
                        continue;
                    }
                    m.apply_change(pos, remove, &insert, true, 0);
                }
                let Some(d) = m.take_dirty() else { continue };
                let text = String::from_utf16_lossy(m.text());
                regions += usize::from(region(&a, m.text(), d).is_some());
                a = reanalyze(a, m.text(), d).0;
                let want = analyze(&text);
                if a != want {
                    let lines: Vec<_> = text.split('\n').collect();
                    let bad = (0..want.lines.len()).find(|&i| a.lines.get(i) != Some(&want.lines[i]));
                    let i = bad.unwrap_or(0);
                    panic!("differs after {d:?} at line {bad:?} ({:?})\nnow  {:?}\nwant {:?}\nlines {} vs {}, links {:?} vs {:?}\n{text:?}", lines.get(i), a.lines.get(i), want.lines.get(i), a.lines.len(), want.lines.len(), a.footnotes.len(), want.footnotes.len());
                }
            }
        }
        // Most edits mustn't need everything.
        assert!(regions > 1600, "only {regions} edits were done in place");
    }

    #[test]
    fn long_note() {
        let chunk = "# Heading\n\nSome **bold** and *italic* text with a [[link]] and `code`.\n- item one\n- [ ] task\n> quote\n\n```\ncode block\n```\n\nA footnote[^1].\n\n";
        let text = chunk.repeat(1_000_000 / chunk.len()) + "[^1]: the note\n";
        let mut m = TextModel::default();
        m.reset(text.encode_utf16().collect());
        m.take_dirty();
        let mut a = analyze(&text);
        let mid = m.text().len() / 2;
        let t = std::time::Instant::now();
        for i in 0..100 {
            m.apply_change(mid + i, 0, &[u16::from(b'x')], true, 0);
            let d = m.take_dirty().unwrap();
            a = reanalyze(a, m.text(), d).0;
        }
        let ms = t.elapsed().as_secs_f64() * 1000.0 / 100.0;
        eprintln!("1 MB, one key: {ms:.2} ms");
        assert_eq!(a, analyze(&String::from_utf16_lossy(m.text())));
    }
}
