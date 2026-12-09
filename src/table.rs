//! Editing tables by cell: Enter, Tab, Backspace, Delete and `|` inside one,
//! and adding, removing and aligning rows and columns.

use crate::edit::Edit;
use crate::md::table::{cells, segments};
use crate::md::{quote_prefix, Analysis, Table};
use crate::text::Op;

// Operation codes for `Engine::table_edit` (used by cpp/mdeditor.cpp).
pub const ENTER: u8 = 0;
pub const TAB: u8 = 1;
pub const BACKTAB: u8 = 2;
pub const BACKSPACE: u8 = 3;
pub const DELETE: u8 = 4;
pub const PIPE: u8 = 5;
pub const ROW_ABOVE: u8 = 10;
pub const ROW_BELOW: u8 = 11;
pub const COL_LEFT: u8 = 12;
pub const COL_RIGHT: u8 = 13;
pub const DELETE_ROW: u8 = 14;
pub const DELETE_COL: u8 = 15;
/// 16 left, 17 centre, 18 right; what it already is takes it back.
pub const ALIGN: u8 = 16;

fn len16(s: &str) -> usize {
    s.encode_utf16().count()
}

/// A table as lines of text, each split into its `> ` or indentation and the
/// row itself.
struct Grid {
    start: usize,
    prefix: Vec<String>,
    rows: Vec<String>,
    cols: usize,
    aligns: Vec<u8>,
}

impl Grid {
    fn new(text: &[u16], a: &Analysis, t: &Table) -> Option<Self> {
        let lines = a.lines.get(t.first as usize..(t.first + t.rows) as usize)?;
        let mut g = Grid { start: lines.first()?.start as usize, prefix: Vec::new(), rows: Vec::new(), cols: t.cols as usize, aligns: t.aligns.clone() };
        for l in lines {
            let line = String::from_utf16_lossy(text.get(l.start as usize..(l.start + l.len) as usize)?);
            let quote = quote_prefix(line.as_bytes(), l.quote);
            let from = line.len() - line[quote..].trim_start().len();
            g.prefix.push(line[..from].to_string());
            g.rows.push(line[from..].to_string());
        }
        Some(g)
    }

    /// Where row `r` starts in the text, without its prefix.
    fn row_pos(&self, r: usize) -> usize {
        let before: usize = (0..r).map(|i| len16(&self.prefix[i]) + len16(&self.rows[i]) + 1).sum();
        self.start + before + len16(&self.prefix[r])
    }

    /// Row and column of a position in the text.
    fn locate(&self, pos: usize) -> (usize, usize) {
        let r = (0..self.rows.len()).rev().find(|&r| pos + len16(&self.prefix[r]) >= self.row_pos(r)).unwrap_or(0);
        let off = pos.saturating_sub(self.row_pos(r));
        let segs = segments(&self.rows[r]);
        let c = segs.iter().position(|s| off <= len16(&self.rows[r][..s.end])).unwrap_or(segs.len().saturating_sub(1));
        (r, c)
    }

    /// Start and end of a cell's content in the text.
    fn cell(&self, r: usize, c: usize) -> (usize, usize) {
        let cells = cells(&self.rows[r]);
        let Some(cell) = cells.get(c).or(cells.last()) else { return (self.row_pos(r), self.row_pos(r)) };
        let at = |b: usize| self.row_pos(r) + len16(&self.rows[r][..b]);
        (at(cell.start), at(cell.end))
    }

    fn count(&self, r: usize) -> usize {
        segments(&self.rows[r]).len()
    }

    fn empty(&self, r: usize) -> bool {
        cells(&self.rows[r]).iter().all(|c| c.is_empty())
    }

    /// Change the list of what is between the pipes in every row.
    fn each_row(&mut self, mut f: impl FnMut(usize, &mut Vec<String>)) {
        for r in 0..self.rows.len() {
            let mut s: Vec<String> = segments(&self.rows[r]).into_iter().map(|s| self.rows[r][s].to_string()).collect();
            // `a | b` needs no space before `a`, `| a | b |` does.
            if !self.rows[r].starts_with('|') {
                if let Some(first) = s.first_mut() {
                    first.insert(0, ' ');
                }
            }
            f(r, &mut s);
            self.rows[r] = format!("|{}|", s.join("|"));
        }
    }
}

/// The table that `pos` is in.
fn table_at(a: &Analysis, pos: usize) -> Option<&Table> {
    let line = a.lines.partition_point(|l| l.start as usize <= pos).checked_sub(1)? as u32;
    a.tables.iter().find(|t| line >= t.first && line < t.first + t.rows)
}

/// The edit that turns the old lines into the new ones, line by line from the
/// end, so that only lines that change are touched.
fn diff(old: &Grid, new: &Grid, changed: std::ops::Range<usize>) -> Vec<Op> {
    let line = |g: &Grid, r: usize| g.prefix[r].clone() + &g.rows[r];
    let start = |r: usize| old.row_pos(r) - len16(&old.prefix[r]);
    let mut ops = Vec::new();
    for r in changed.rev() {
        let (a, b) = (line(old, r), line(new, r));
        if a != b {
            ops.push(Op { pos: start(r), remove: len16(&a), insert: b.encode_utf16().collect() });
        }
    }
    ops
}

pub fn edit(text: &[u16], a: &Analysis, op: u8, cursor: usize) -> Option<Edit> {
    let g = Grid::new(text, a, table_at(a, cursor)?)?;
    let (r, c) = g.locate(cursor);
    let last = g.rows.len() - 1;
    let to = |pos: usize, ops: Vec<Op>| Some(Edit { ops, cursor: pos, anchor: pos });
    let row_end = |r: usize| g.row_pos(r) + len16(&g.rows[r]);
    // A new row below row `r`, with the cursor in column `c` of it.
    let new_row = |r: usize, c: usize| {
        let prefix = &g.prefix[r];
        let row = format!("\n{prefix}|{}", "  |".repeat(g.cols));
        let at = row_end(r);
        to(at + 1 + len16(prefix) + 2 + 3 * c, vec![Op { pos: at, remove: 0, insert: row.encode_utf16().collect() }])
    };
    // Take out row `r` with the line break before it.
    let without_row = |r: usize| Op { pos: row_end(r - 1), remove: row_end(r) - row_end(r - 1), insert: Vec::new() };
    let body = r >= 2;
    match op {
        ENTER if r == 1 => if last > 1 { to(g.cell(2, 0).1, vec![]) } else { new_row(1, 0) },
        ENTER if body && r == last && g.empty(r) => {
            // Like an empty list item: this ends the table.
            let start = g.row_pos(r) - len16(&g.prefix[r]);
            let quote = if g.prefix[r].contains('>') { g.prefix[r].as_str() } else { "" };
            // A line right below would be another row.
            let insert = format!("{}\n{quote}", quote.trim_end());
            to(start + len16(&insert), vec![Op { pos: start, remove: row_end(r) - start, insert: insert.encode_utf16().collect() }])
        }
        ENTER => {
            let next = if r == 0 { 2 } else { r + 1 };
            if next <= last { to(g.cell(next, c).1, vec![]) } else { new_row(last, c) }
        }
        TAB | BACKTAB if r == 1 => to(if op == BACKTAB { g.cell(0, g.cols).1 } else if last > 1 { g.cell(2, 0).1 } else { return new_row(1, 0) }, vec![]),
        TAB if c + 1 < g.count(r) => to(g.cell(r, c + 1).1, vec![]),
        TAB if c + 1 < g.cols => {
            // The row is short of a cell.
            let trimmed = g.rows[r].trim_end();
            let closed = trimmed.ends_with('|') && !trimmed.ends_with("\\|") && trimmed.len() > 1;
            let (at, insert) = (g.row_pos(r) + len16(trimmed), if closed { "  |" } else { " |  |" });
            to(at + len16(insert) - 2, vec![Op { pos: at, remove: 0, insert: insert.encode_utf16().collect() }])
        }
        TAB => {
            let next = if r == 0 { 2 } else { r + 1 };
            if next <= last { to(g.cell(next, 0).1, vec![]) } else { new_row(last, 0) }
        }
        BACKTAB if c > 0 => to(g.cell(r, c - 1).1, vec![]),
        BACKTAB if r == 0 => to(g.cell(0, 0).0, vec![]),
        BACKTAB => to(g.cell(if r == 2 { 0 } else { r - 1 }, g.cols).1, vec![]),
        BACKSPACE if r != 1 && cursor <= g.cell(r, c).0 => {
            if body && g.empty(r) {
                return to(g.cell(if r == 2 { 0 } else { r - 1 }, g.cols).1, vec![without_row(r)]);
            }
            to(cursor, vec![])
        }
        DELETE if r != 1 && cursor >= g.cell(r, c).1 => to(cursor, vec![]),
        PIPE if r != 1 => {
            let (start, end) = g.cell(r, c);
            if cursor > 0 && text[cursor - 1] == u16::from(b'\\') {
                return None; // `\|`, typed by hand
            }
            if cursor < end && cursor > start {
                let insert = "\\|".encode_utf16().collect();
                return to(cursor + 2, vec![Op { pos: cursor, remove: 0, insert }]);
            }
            // Typing a row the way it is written also works: the first pipe
            // does nothing, the others go to the next cell.
            if start == end && c == 0 || cursor < end || c + 1 >= g.cols { to(cursor, vec![]) } else { edit(text, a, TAB, cursor) }
        }
        ROW_ABOVE | ROW_BELOW => {
            // Nothing goes above the header; "below" it is the first row.
            let after = match (op, r) {
                (_, 0 | 1) => 1,
                (ROW_ABOVE, r) => r - 1,
                (_, r) => r,
            };
            new_row(after, c)
        }
        DELETE_ROW if body => to(g.start, vec![without_row(r)]).map(|mut e| {
            let left = if r < last { r } else if r == 2 { 0 } else { r - 1 };
            // What was below moves up by the row that is gone.
            let gone = if left == r && r < last { row_end(r) - row_end(r - 1) } else { 0 };
            e.cursor = if left == r { g.cell(r + 1, c).1 - gone } else { g.cell(left, c).1 };
            e.anchor = e.cursor;
            e
        }),
        COL_LEFT | COL_RIGHT | DELETE_COL => {
            if op == DELETE_COL && g.cols == 1 {
                let start = g.row_pos(0) - len16(&g.prefix[0]);
                return to(start, vec![Op { pos: start, remove: row_end(last) - start, insert: Vec::new() }]);
            }
            let mut new = Grid { start: g.start, prefix: g.prefix.clone(), rows: g.rows.clone(), cols: g.cols, aligns: g.aligns.clone() };
            let (cols, at) = (g.cols, if op == COL_RIGHT { c + 1 } else { c });
            new.each_row(|r, s| {
                let blank = if r == 1 { " --- " } else { "     " };
                if op == DELETE_COL {
                    if at < s.len() {
                        s.remove(at);
                    }
                    if s.is_empty() {
                        s.push(blank.to_string());
                    }
                } else {
                    s.resize(s.len().max(at.min(cols)), blank.to_string());
                    s.insert(at, blank.to_string());
                }
            });
            let pos = if op == DELETE_COL { new.cell(r, at.min(cols - 2)).1 } else { new.cell(if r == 1 { 0 } else { r }, at).1 };
            to(pos, diff(&g, &new, 0..g.rows.len()))
        }
        _ if (ALIGN..ALIGN + 3).contains(&op) => {
            let want = op - ALIGN + 1;
            let want = if g.aligns.get(c) == Some(&want) { 0 } else { want };
            let mut new = Grid { start: g.start, prefix: g.prefix.clone(), rows: g.rows.clone(), cols: g.cols, aligns: g.aligns.clone() };
            let seg = segments(&g.rows[1]).get(c)?.clone();
            let cell = g.rows[1][seg.clone()].trim();
            let at = seg.start + g.rows[1][seg].find(cell)?;
            let n = cell.len().max(3);
            let marks = match want {
                1 => format!(":{}", "-".repeat(n - 1)),
                2 => format!(":{}:", "-".repeat(n - 2)),
                3 => format!("{}:", "-".repeat(n - 1)),
                _ => "-".repeat(n),
            };
            new.rows[1].replace_range(at..at + cell.len(), &marks);
            let grown = len16(&new.rows[1]) - len16(&g.rows[1]);
            to(if r > 1 { cursor + grown } else { cursor }, diff(&g, &new, 1..2))
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::md::analyze;

    /// Run `op` on a text with the cursor at `‸`; the result has it too.
    fn run(op: u8, t: &str) -> Option<String> {
        let cursor = len16(&t[..t.find('‸').unwrap()]);
        let mut text: Vec<u16> = t.replace('‸', "").encode_utf16().collect();
        let e = edit(&text, &analyze(&String::from_utf16_lossy(&text)), op, cursor)?;
        for o in e.ops {
            text.splice(o.pos..o.pos + o.remove, o.insert);
        }
        let mut s: Vec<u16> = text;
        s.splice(e.cursor..e.cursor, "‸".encode_utf16());
        Some(String::from_utf16_lossy(&s))
    }
    #[track_caller]
    fn is(op: u8, from: &str, to: &str) {
        assert_eq!(run(op, from).as_deref(), Some(to));
    }

    #[test]
    fn enter() {
        is(ENTER, "| a‸ | b |\n|---|---|\n| 1 | 2 |\n\nx", "| a | b |\n|---|---|\n| 1‸ | 2 |\n\nx");
        is(ENTER, "| a | b |\n|---|---|\n| é | 2‸ |\n\nx", "| a | b |\n|---|---|\n| é | 2 |\n|  | ‸ |\n\nx");
        is(ENTER, "| a | b |\n|---|---|‸", "| a | b |\n|---|---|\n| ‸ |  |");
        is(ENTER, "| a | b |\n|---|---|\n| 1 | 2 |\n| ‸ |  |", "| a | b |\n|---|---|\n| 1 | 2 |\n\n‸");
        is(ENTER, "> | a | b |\n> |---|---|\n> | 1‸ | 2 |", "> | a | b |\n> |---|---|\n> | 1 | 2 |\n> | ‸ |  |");
        is(ENTER, "> | a | b |\n> |---|---|\n> | ‸ |  |", "> | a | b |\n> |---|---|\n>\n> ‸");
        assert_eq!(run(ENTER, "no table‸"), None);
    }

    #[test]
    fn tab() {
        is(TAB, "| a‸ | b |\n|---|---|\n| 1 | 2 |", "| a | b‸ |\n|---|---|\n| 1 | 2 |");
        is(TAB, "| a | b‸ |\n|---|---|\n| 1 | 2 |", "| a | b |\n|---|---|\n| 1‸ | 2 |");
        is(TAB, "| a | b |\n|---|---|\n| 1 | 2‸ |", "| a | b |\n|---|---|\n| 1 | 2 |\n| ‸ |  |");
        is(TAB, "| a | b |\n|---|---|\n| 1‸ |", "| a | b |\n|---|---|\n| 1 | ‸ |");
        is(TAB, "a | b\n---|---\n1‸", "a | b\n---|---\n1 | ‸ |");
        is(BACKTAB, "| a | b |\n|---|---|\n| 1‸ | 2 |", "| a | b‸ |\n|---|---|\n| 1 | 2 |");
        is(BACKTAB, "| a‸ | b |\n|---|---|", "| ‸a | b |\n|---|---|");
    }

    #[test]
    fn erase() {
        is(BACKSPACE, "| a | ‸b |\n|---|---|", "| a | ‸b |\n|---|---|");
        assert_eq!(run(BACKSPACE, "| a | b‸ |\n|---|---|"), None);
        is(BACKSPACE, "| a | b |\n|---|---|\n| 1 | 2 |\n| ‸ |  |\nend", "| a | b |\n|---|---|\n| 1 | 2‸ |\nend");
        is(DELETE, "| a‸ | b |\n|---|---|", "| a‸ | b |\n|---|---|");
        assert_eq!(run(DELETE, "| ‸a | b |\n|---|---|"), None);
        assert_eq!(run(BACKSPACE, "| a | b |\n|---|---|‸"), None);
    }

    #[test]
    fn pipe() {
        is(PIPE, "| a | b |\n|---|---|\n| ‸ |  |", "| a | b |\n|---|---|\n| ‸ |  |");
        is(PIPE, "| a | b |\n|---|---|\n| 1‸ |  |", "| a | b |\n|---|---|\n| 1 | ‸ |");
        is(PIPE, "| a | b |\n|---|---|\n| 1 ‸ |  |", "| a | b |\n|---|---|\n| 1  | ‸ |");
        is(PIPE, "| a | b |\n|---|---|\n| 1 | 2‸ |", "| a | b |\n|---|---|\n| 1 | 2‸ |");
        is(PIPE, "| a | b |\n|---|---|\n| x‸y | 2 |", "| a | b |\n|---|---|\n| x\\|‸y | 2 |");
        assert_eq!(run(PIPE, "| a | b |\n|---|---|\n| x\\‸ | 2 |"), None);
    }

    #[test]
    fn rows_and_columns() {
        let t = "| a | b |\n|---|---|\n| 1‸ | 2 |\n| 3 | 4 |";
        is(ROW_ABOVE, t, "| a | b |\n|---|---|\n| ‸ |  |\n| 1 | 2 |\n| 3 | 4 |");
        is(ROW_BELOW, t, "| a | b |\n|---|---|\n| 1 | 2 |\n| ‸ |  |\n| 3 | 4 |");
        is(DELETE_ROW, t, "| a | b |\n|---|---|\n| 3‸ | 4 |");
        is(DELETE_ROW, "| a | b |\n|---|---|\n| 1‸ | 2 |", "| a‸ | b |\n|---|---|");
        assert_eq!(run(DELETE_ROW, "| a‸ | b |\n|---|---|"), None);
        is(COL_RIGHT, t, "| a |     | b |\n|---| --- |---|\n| 1 | ‸    | 2 |\n| 3 |     | 4 |");
        is(COL_LEFT, "a | b\n---|---\n‸1 | 2", "|     | a | b|\n| --- | ---|---|\n| ‸    | 1 | 2|");
        is(COL_RIGHT, "| a | b‸ |\n|---|---|\n| 1 |", "| a | b | ‸    |\n|---|---| --- |\n| 1 |     |     |");
        is(DELETE_COL, t, "| b |\n|---|\n| 2‸ |\n| 4 |");
        is(DELETE_COL, "x\n\n| a‸ |\n|---|\n| 1 |\n\ny", "x\n\n‸\n\ny");
    }

    #[test]
    fn alignment() {
        is(ALIGN + 1, "| a | b‸ |\n|---|---|", "| a | b‸ |\n|---|:-:|");
        is(ALIGN + 1, "| a | b‸ |\n|---|:-:|", "| a | b‸ |\n|---|---|");
        is(ALIGN + 2, "| a |\n| - |\n| 1‸ |", "| a |\n| --: |\n| 1‸ |");
        is(ALIGN, "| a‸ |\n|-----|", "| a‸ |\n|:----|");
    }
}
