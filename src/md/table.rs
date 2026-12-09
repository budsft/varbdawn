//! Taking a table row apart.

use std::ops::Range;

/// What is between the pipes of a row, with the spaces around it. Pipes at the
/// start and end are optional; `\|` is part of a cell, even in code.
pub fn segments(row: &str) -> Vec<Range<usize>> {
    let b = row.as_bytes();
    let end = row.trim_end().len();
    let mut at = row.len() - row.trim_start().len();
    if b.get(at) == Some(&b'|') {
        at += 1;
    }
    let mut out = Vec::new();
    let first = at;
    for i in first..end {
        if b[i] == b'|' && (i == 0 || b[i - 1] != b'\\') {
            out.push(at..i);
            at = i + 1;
        }
    }
    if at < end {
        out.push(at..row.len());
    }
    out
}

/// The content of each cell. An empty one is behind the first space.
pub fn cells(row: &str) -> Vec<Range<usize>> {
    segments(row)
        .into_iter()
        .map(|s| {
            let t = &row[s.clone()];
            if t.trim().is_empty() {
                let at = s.start + t.chars().next().map_or(0, char::len_utf8);
                return at..at;
            }
            let start = s.start + t.len() - t.trim_start().len();
            start..start + t.trim().len()
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::md::{analyze, style};

    #[test]
    fn rows() {
        let c = |r: &str| cells(r).into_iter().map(|c| r[c].to_string()).collect::<Vec<_>>();
        assert_eq!(c("| a | b c |"), ["a", "b c"]);
        assert_eq!(c("a | b"), ["a", "b"]);
        assert_eq!(c("|a||b|"), ["a", "", "b"]);
        assert_eq!(c("  | a \\| b | `c\\|d` |  "), ["a \\| b", "`c\\|d`"]);
        assert_eq!(c("|  |  |"), ["", ""]);
        assert_eq!(c("| a | b"), ["a", "b"]);
        assert_eq!(c("|"), [""; 0]);
        assert_eq!(cells("|   | x |")[0], 2..2);
        assert_eq!(cells("||")[0], 1..1);
    }

    #[test]
    fn found() {
        let t = "é\n\n| a | é b |\n|:-:|--:|\n| 1 |\n| x | y | z |\n\n> | q | r |\n> |---|---|\n> | s | t |\n\n- | no | list |\n  |---|---|\n";
        let a = analyze(t);
        assert_eq!(a.tables.len(), 2);
        assert_eq!((a.tables[0].first, a.tables[0].rows, a.tables[0].cols, a.tables[0].aligns.as_slice()), (2, 4, 3, &[2u8, 3][..]));
        let row = |t: usize, r: usize| {
            let r = a.table_rows[a.tables[t].row_start as usize + r];
            a.cells[r.cell_start as usize..(r.cell_start + r.cells) as usize].iter().map(|c| (c.start, c.end)).collect::<Vec<_>>()
        };
        assert_eq!(row(0, 0), [(2, 3), (6, 9)]);
        assert_eq!(row(0, 1), []);
        assert_eq!(row(0, 2), [(2, 3)]);
        assert_eq!(row(1, 2), [(4, 5), (8, 9)]);
        // The `\` of an escaped pipe is hidden.
        let a = analyze("| a\\|b | [[n\\|x]] |\n|---|---|\n");
        assert!(a.segs.iter().any(|s| s.start == 3 && s.len == 1 && s.style & style::COLLAPSE != 0));
    }
}
