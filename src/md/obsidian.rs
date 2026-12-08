//! Obsidian syntax that pulldown-cmark doesn't parse: callouts, `%%comments%%`,
//! `==highlights==`, `#tags` and bare URLs.

use super::{flag, kind, style, LineState, Span};
use std::ops::Range;

/// Callout types in the order of the colour table on the C++ side. Index 0 is
/// unused (not a callout). Aliases map to the same index, like Obsidian; the
/// first name of an index is also the name of its icon (assets/icons/callouts).
pub const CALLOUT_TYPES: &[(&str, u8)] = &[
    ("note", 1),
    ("abstract", 2),
    ("summary", 2),
    ("tldr", 2),
    ("info", 3),
    ("todo", 4),
    ("tip", 5),
    ("hint", 5),
    ("important", 5),
    ("success", 6),
    ("check", 6),
    ("done", 6),
    ("question", 7),
    ("help", 7),
    ("faq", 7),
    ("warning", 8),
    ("caution", 8),
    ("attention", 8),
    ("failure", 9),
    ("fail", 9),
    ("missing", 9),
    ("danger", 10),
    ("error", 10),
    ("bug", 11),
    ("example", 12),
    ("quote", 13),
    ("cite", 13),
];

pub fn callout_index(name: &str) -> u8 {
    let lower = name.to_ascii_lowercase();
    CALLOUT_TYPES.iter().find(|(n, _)| *n == lower).map(|&(_, i)| i).unwrap_or(1)
}

/// The title of a callout that has none of its own: `tldr` → `Tldr`.
pub fn callout_title(name: &str) -> String {
    let name = name.to_lowercase().replace('-', " ");
    let mut c = name.chars();
    c.next().map(|first| first.to_uppercase().chain(c).collect()).unwrap_or_default()
}

/// What the first line of a callout consists of (byte offsets).
pub struct CalloutHead {
    /// `[!` … `]`, without those.
    pub name: Range<usize>,
    pub title: usize,
}

pub fn callout_head(line: &str) -> Option<CalloutHead> {
    let rest = line.trim_start().strip_prefix('>')?.trim_start().strip_prefix("[!")?;
    let start = line.len() - rest.len();
    let name = start..start + rest.find(']')?;
    if name.is_empty() || !line[name.clone()].chars().all(|c| c.is_alphanumeric() || c == '-' || c == '_') {
        return None;
    }
    // Behind `]` and a fold sign.
    let mut title = name.end + 1;
    if matches!(line.as_bytes().get(title), Some(b'+' | b'-')) {
        title += 1;
    }
    title += line[title..].bytes().take_while(|&b| b == b' ').count();
    Some(CalloutHead { name, title })
}

pub(super) fn callouts(
    text: &str,
    line_bytes: &[usize],
    line_end: &dyn Fn(usize) -> usize,
    ls: &mut [LineState],
    spans: &mut Vec<Span>,
) {
    let n = ls.len();
    let mut l = 0;
    while l < n {
        if ls[l].quote == 0 || (l > 0 && ls[l - 1].quote > 0) {
            l += 1;
            continue;
        }
        let lr = line_bytes[l]..line_end(l);
        let line = &text[lr.clone()];
        let Some(head) = callout_head(line) else {
            l += 1;
            continue;
        };
        let idx = callout_index(&line[head.name]);
        let title_start = head.title;
        spans.push(Span { start: lr.start, end: lr.start + title_start, style: style::MARKER | style::COLLAPSE, reveal: lr.clone() });
        if title_start < line.len() {
            spans.push(Span { start: lr.start + title_start, end: lr.end, style: style::CALLOUT_TITLE, reveal: lr.clone() });
        }
        ls[l].flags |= flag::CALLOUT_HEAD;
        let mut k = l;
        while k < n && ls[k].quote > 0 {
            ls[k].flags |= flag::CALLOUT;
            ls[k].level = idx;
            k += 1;
        }
        l = k;
    }
}

/// Merge possibly overlapping ranges into a sorted, disjoint list.
fn merge(mut v: Vec<Range<usize>>) -> Vec<Range<usize>> {
    v.sort_by_key(|r| r.start);
    let mut out: Vec<Range<usize>> = Vec::with_capacity(v.len());
    for r in v {
        match out.last_mut() {
            Some(last) if r.start <= last.end => last.end = last.end.max(r.end),
            _ => out.push(r),
        }
    }
    out
}

fn inside(ranges: &[Range<usize>], pos: usize) -> bool {
    let i = ranges.partition_point(|r| r.start <= pos);
    i > 0 && pos < ranges[i - 1].end
}

fn skip_kind(k: u8) -> bool {
    matches!(k, kind::CODE | kind::FENCE | kind::FM | kind::FM_FENCE | kind::HTML | kind::MATH | kind::MATH_FENCE)
}

pub(super) fn inline(
    text: &str,
    line_bytes: &[usize],
    line_end: &dyn Fn(usize) -> usize,
    ls: &mut [LineState],
    excluded: &[Range<usize>],
    spans: &mut Vec<Span>,
    links: &mut Vec<(Range<usize>, String, bool, bool)>,
) {
    let bytes = text.as_bytes();
    let mut excl = merge(excluded.to_vec());

    // %% comments %% (may span lines; not inside code).
    let mut comments: Vec<Range<usize>> = Vec::new();
    let mut i = 0;
    let mut open: Option<usize> = None;
    while let Some(off) = text[i..].find("%%") {
        let p = i + off;
        i = p + 2;
        if inside(&excl, p) {
            continue;
        }
        match open.take() {
            None => open = Some(p),
            Some(s) => comments.push(s..p + 2),
        }
    }
    if let Some(s) = open {
        // Unclosed comment runs to the end, like Obsidian.
        comments.push(s..text.len());
    }
    for c in &comments {
        spans.push(Span { start: c.start, end: c.end, style: style::COMMENT, reveal: c.clone() });
        let (l0, l1) = (line_bytes.partition_point(|&b| b <= c.start) - 1, line_bytes.partition_point(|&b| b < c.end).saturating_sub(1));
        for (l, st) in ls.iter_mut().enumerate().take(l1 + 1).skip(l0) {
            if line_bytes[l] >= c.start && line_end(l) <= c.end {
                st.flags |= flag::COMMENT;
            }
        }
    }
    excl.extend(comments.iter().cloned());
    let excl = merge(excl);
    let mut link_ranges: Vec<Range<usize>> = links.iter().map(|l| l.0.clone()).collect();
    link_ranges.sort_by_key(|r| r.start);
    let link_ranges = merge(link_ranges);

    for l in 0..ls.len() {
        if skip_kind(ls[l].kind) || ls[l].kind == kind::BLANK {
            continue;
        }
        let (lb, le) = (line_bytes[l], line_end(l));
        let mut p = lb;
        let mut hl_open: Option<usize> = None;
        while p < le {
            let b = bytes[p];
            if b >= 0x80 || inside(&excl, p) {
                p += 1;
                continue;
            }
            match b {
                b'\\' => p += 2,
                b'=' if bytes.get(p + 1) == Some(&b'=') => {
                    match hl_open.take() {
                        None => hl_open = Some(p),
                        Some(s) if p > s + 2 => {
                            let r = s..p + 2;
                            spans.push(Span { start: r.start, end: r.end, style: style::HIGHLIGHT, reveal: r.clone() });
                            spans.push(Span { start: s, end: s + 2, style: style::MARKER | style::COLLAPSE, reveal: r.clone() });
                            spans.push(Span { start: p, end: p + 2, style: style::MARKER | style::COLLAPSE, reveal: r.clone() });
                        }
                        Some(_) => hl_open = Some(p),
                    }
                    p += 2;
                }
                b'#' if (p == lb || bytes[p - 1].is_ascii_whitespace()) && !inside(&link_ranges, p) => {
                    let end = p + 1 + text[p + 1..le]
                        .char_indices()
                        .find(|&(_, c)| !(c.is_alphanumeric() || c == '_' || c == '-' || c == '/'))
                        .map(|(i, _)| i)
                        .unwrap_or(le - p - 1);
                    let body = &text[p + 1..end];
                    if !body.is_empty() && !body.chars().all(|c| c.is_ascii_digit()) {
                        spans.push(Span { start: p, end, style: style::TAG, reveal: p..end });
                    }
                    p = end.max(p + 1);
                }
                b'h' if (p == lb || matches!(bytes[p - 1], b' ' | b'\t' | b'(')) && (text[p..le].starts_with("https://") || text[p..le].starts_with("http://")) && !inside(&link_ranges, p) => {
                    let mut end = p + text[p..le].find(|c: char| c.is_whitespace() || c == '<' || c == '>').unwrap_or(le - p);
                    while end > p && matches!(bytes[end - 1], b'.' | b',' | b';' | b':' | b'!' | b'?' | b')' | b'\'' | b'"' | b'*' | b'_') {
                        end -= 1;
                    }
                    spans.push(Span { start: p, end, style: style::LINK, reveal: p..end });
                    links.push((p..end, text[p..end].to_string(), false, false));
                    p = end.max(p + 1);
                }
                _ => p += 1,
            }
        }
    }
}
