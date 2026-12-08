//! Obsidian-style editing helpers: list/quote continuation on Enter, list
//! indent with Tab, marker removal on Backspace, bracket auto-pairing,
//! wrapping a selection in `**`/`*`/`==`…, links and task toggles.
//!
//! Everything works on the editor text (UTF-16) and returns the edits to
//! apply; the caller records them as one undo group.

use crate::md::obsidian::{callout_head, callout_title};
use crate::text::Op;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Edit {
    pub ops: Vec<Op>,
    pub cursor: usize,
    pub anchor: usize,
}

#[derive(Clone, Copy, Debug)]
pub struct Prefs {
    pub smart_lists: bool,
    pub pair_brackets: bool,
    pub pair_markdown: bool,
    pub indent_tabs: bool,
    pub tab_size: usize,
}

impl Default for Prefs {
    fn default() -> Self {
        Self { smart_lists: true, pair_brackets: true, pair_markdown: true, indent_tabs: true, tab_size: 4 }
    }
}

const NL: u16 = b'\n' as u16;

fn s(v: &[u16]) -> String {
    String::from_utf16_lossy(v)
}

fn u(s: &str) -> Vec<u16> {
    s.encode_utf16().collect()
}

fn line_bounds(text: &[u16], pos: usize) -> (usize, usize) {
    let start = text[..pos].iter().rposition(|&c| c == NL).map(|i| i + 1).unwrap_or(0);
    let end = text[pos..].iter().position(|&c| c == NL).map(|i| pos + i).unwrap_or(text.len());
    (start, end)
}

/// The structural prefix of a line: indentation, `> ` quote markers, list
/// marker and task box.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
struct Prefix {
    indent: String,
    quote: String,
    /// `-`, `*`, `+`, or the number of an ordered item.
    bullet: Option<String>,
    /// `.` or `)` for ordered items.
    delim: char,
    task: Option<bool>,
    /// Length (UTF-16) of the whole prefix including the space after it.
    len: usize,
}

fn parse_prefix(line: &str) -> Prefix {
    let mut p = Prefix::default();
    let b = line.as_bytes();
    let mut i = 0;
    // Quote markers may come before indentation (`> - item`) or after.
    loop {
        let sp = b[i..].iter().take_while(|&&c| c == b' ').count();
        if sp <= 3 && b.get(i + sp) == Some(&b'>') {
            i += sp + 1;
            if b.get(i) == Some(&b' ') {
                i += 1;
            }
            p.quote = line[..i].to_string();
        } else {
            break;
        }
    }
    let ind = b[i..].iter().take_while(|&&c| c == b' ' || c == b'\t').count();
    p.indent = line[i..i + ind].to_string();
    i += ind;
    let rest = &line[i..];
    let rb = rest.as_bytes();
    let mut m = 0;
    if matches!(rb.first(), Some(b'-' | b'*' | b'+')) && matches!(rb.get(1), Some(b' ' | b'\t') | None) {
        p.bullet = Some(rest[..1].to_string());
        m = 1;
    } else {
        let digits = rb.iter().take_while(|c| c.is_ascii_digit()).count();
        if (1..=9).contains(&digits) && matches!(rb.get(digits), Some(b'.' | b')')) && matches!(rb.get(digits + 1), Some(b' ' | b'\t') | None) {
            p.bullet = Some(rest[..digits].to_string());
            p.delim = rb[digits] as char;
            m = digits + 1;
        }
    }
    if p.bullet.is_some() {
        if rb.get(m).is_some() {
            m += 1; // the space
        }
        let r2 = &rest[m..];
        if r2.len() >= 3 && r2.as_bytes()[0] == b'[' && r2.as_bytes()[2] == b']' && matches!(r2.as_bytes().get(3), Some(b' ') | None) {
            p.task = Some(r2.as_bytes()[1] != b' ');
            m += 3 + usize::from(r2.as_bytes().get(3).is_some());
        }
        i += m;
    } else {
        // Indentation alone isn't a structural prefix.
        i -= ind;
        p.indent.clear();
    }
    p.len = line[..i].encode_utf16().count();
    p
}

fn next_marker(p: &Prefix) -> String {
    let mut out = String::new();
    out.push_str(&p.quote);
    out.push_str(&p.indent);
    if let Some(b) = &p.bullet {
        if p.delim == '\0' {
            out.push_str(b);
        } else {
            let n: u64 = b.parse().unwrap_or(0);
            out.push_str(&format!("{}{}", n + 1, p.delim));
        }
        out.push(' ');
        if p.task.is_some() {
            out.push_str("[ ] ");
        }
    }
    out
}

fn replace(pos: usize, remove: usize, insert: &str) -> Op {
    Op { pos, remove, insert: u(insert) }
}

/// The fence (``` or ~~~, at least three) a line opens or closes, and the
/// line's prefix before it (indentation / `> `).
fn fence_of(line: &str) -> Option<(String, String)> {
    let mut i = 0;
    let b = line.as_bytes();
    while i < b.len() && (b[i] == b' ' || b[i] == b'\t' || b[i] == b'>') {
        i += 1;
    }
    let c = *b.get(i)?;
    if c != b'`' && c != b'~' {
        return None;
    }
    let n = b[i..].iter().take_while(|&&x| x == c).count();
    (n >= 3).then(|| (line[..i].to_string(), line[i..i + n].to_string()))
}

/// Number of fence lines in `text[from..to]` (whole lines).
fn fences_in(text: &[u16], from: usize, to: usize) -> usize {
    if from >= to {
        return 0;
    }
    s(&text[from..to]).lines().filter(|l| fence_of(l).is_some()).count()
}

/// Enter at the end of an opening fence that has no closing fence below:
/// add the closing fence and put the cursor on the empty line between.
fn enter_fence(text: &[u16], cursor: usize, ls: usize, le: usize, line: &str) -> Option<Edit> {
    let (prefix, fence) = fence_of(line)?;
    if cursor != le || fences_in(text, 0, ls) % 2 == 1 {
        return None; // not at the end, or this line closes a block
    }
    if fences_in(text, (le + 1).min(text.len()), text.len()) > 0 {
        return None; // already closed further down
    }
    let ins = format!("\n{prefix}\n{prefix}{fence}");
    let c = cursor + 1 + prefix.encode_utf16().count();
    Some(Edit { ops: vec![replace(cursor, 0, &ins)], cursor: c, anchor: c })
}

/// Smart Enter. `None` means "insert a plain newline".
pub fn enter(text: &[u16], cursor: usize, anchor: usize, prefs: &Prefs) -> Option<Edit> {
    if cursor != anchor {
        return None;
    }
    let (ls, le) = line_bounds(text, cursor);
    let line = s(&text[ls..le]);
    if prefs.pair_markdown {
        if let Some(e) = enter_fence(text, cursor, ls, le, &line) {
            return Some(e);
        }
    }
    if !prefs.smart_lists {
        return None;
    }
    let p = parse_prefix(&line);
    if p.bullet.is_none() && p.quote.is_empty() {
        return None;
    }
    let col = cursor - ls;
    if col < p.len {
        // Cursor inside the marker: plain newline.
        return None;
    }
    let content_empty = s(&text[(ls + p.len).min(le)..le]).trim().is_empty();
    if content_empty {
        // Empty item: outdent one level, or end the list / quote.
        if p.bullet.is_some() && !p.indent.is_empty() {
            let unit = if p.indent.starts_with('\t') { 1 } else { prefs.tab_size.min(p.indent.len()) };
            let at = ls + p.quote.encode_utf16().count();
            return Some(Edit { ops: vec![replace(at, unit, "")], cursor: cursor - unit, anchor: cursor - unit });
        }
        // A list inside a quote keeps the quote; a bare quote line loses one
        // level of `>`.
        let keep = if p.bullet.is_some() { p.quote.clone() } else { strip_one_quote(&p.quote) };
        let n = keep.encode_utf16().count();
        return Some(Edit { ops: vec![replace(ls, le - ls, &keep)], cursor: ls + n, anchor: ls + n });
    }
    let ins = format!("\n{}", next_marker(&p));
    let n = ins.encode_utf16().count();
    Some(Edit { ops: vec![replace(cursor, 0, &ins)], cursor: cursor + n, anchor: cursor + n })
}

fn strip_one_quote(q: &str) -> String {
    let t = q.trim_end();
    match t.rfind('>') {
        Some(i) => t[..i].to_string(),
        None => String::new(),
    }
}

/// Tab / Shift+Tab on list items (or a multi-line selection). `None` for a
/// plain tab character.
pub fn indent(text: &[u16], cursor: usize, anchor: usize, outdent: bool, prefs: &Prefs) -> Option<Edit> {
    let (a, b) = (cursor.min(anchor), cursor.max(anchor));
    let (ls, _) = line_bounds(text, a);
    let (_, le) = line_bounds(text, b);
    let multi = text[a..b].contains(&NL);
    let first = parse_prefix(&s(&text[ls..line_bounds(text, a).1]));
    if !multi && first.bullet.is_none() && !outdent {
        if prefs.indent_tabs {
            return None;
        }
        let n = prefs.tab_size - (cursor - ls) % prefs.tab_size;
        let sp = " ".repeat(n);
        return Some(Edit { ops: vec![replace(a, b - a, &sp)], cursor: a + n, anchor: a + n });
    }
    let unit = if prefs.indent_tabs { "\t".to_string() } else { " ".repeat(prefs.tab_size) };
    let mut ops = Vec::new();
    let mut delta_cursor: isize = 0;
    let mut delta_anchor: isize = 0;
    let mut shift: isize = 0;
    let mut pos = ls;
    while pos <= le {
        let (l0, l1) = line_bounds(text, pos);
        let line = s(&text[l0..l1]);
        let q = parse_prefix(&line).quote.encode_utf16().count();
        let at = (l0 as isize + shift) as usize + q;
        let d: isize = if outdent {
            let lead = &line[line.char_indices().nth(q).map(|(i, _)| i).unwrap_or(line.len())..];
            let n = if lead.starts_with('\t') { 1 } else { lead.bytes().take(prefs.tab_size).take_while(|&c| c == b' ').count() };
            if n > 0 {
                ops.push(Op { pos: at, remove: n, insert: vec![] });
            }
            -(n as isize)
        } else {
            ops.push(replace(at, 0, &unit));
            unit.len() as isize
        };
        if l0 + q <= cursor {
            delta_cursor += d.max(-((cursor - l0 - q) as isize));
        }
        if l0 + q <= anchor {
            delta_anchor += d.max(-((anchor - l0 - q) as isize));
        }
        shift += d;
        if l1 >= text.len() {
            break;
        }
        pos = l1 + 1;
        if pos > le {
            break;
        }
    }
    if ops.is_empty() {
        return Some(Edit { ops, cursor, anchor });
    }
    Some(Edit { ops, cursor: (cursor as isize + delta_cursor) as usize, anchor: (anchor as isize + delta_anchor) as usize })
}

const PAIRS: &[(u16, u16)] = &[(b'(' as u16, b')' as u16), (b'[' as u16, b']' as u16), (b'{' as u16, b'}' as u16)];
const WRAP_MD: &[u16] = &[b'*' as u16, b'_' as u16, b'~' as u16, b'=' as u16, b'`' as u16, b'$' as u16];

/// Backspace: remove both halves of an empty bracket pair.
pub fn backspace(text: &[u16], cursor: usize, anchor: usize, prefs: &Prefs) -> Option<Edit> {
    if cursor != anchor || cursor == 0 {
        return None;
    }
    // List markers are deleted one character at a time, like Obsidian:
    // `- |` → `-|` (shown as a plain dash again) → `|`.
    if prefs.pair_brackets && cursor < text.len() {
        let (prev, next) = (text[cursor - 1], text[cursor]);
        if PAIRS.iter().any(|&(o, c)| o == prev && c == next) {
            return Some(Edit { ops: vec![Op { pos: cursor - 1, remove: 2, insert: vec![] }], cursor: cursor - 1, anchor: cursor - 1 });
        }
    }
    None
}

/// A typed character: wrap the selection, auto-pair brackets, or step over
/// an auto-inserted closing bracket. `None` means "insert normally".
pub fn type_char(text: &[u16], cursor: usize, anchor: usize, ch: u16, prefs: &Prefs) -> Option<Edit> {
    let (a, b) = (cursor.min(anchor), cursor.max(anchor));
    let pair = PAIRS.iter().find(|&&(o, _)| o == ch).copied();
    if a != b {
        let close = match pair {
            Some((_, c)) if prefs.pair_brackets => c,
            None if prefs.pair_markdown && WRAP_MD.contains(&ch) => ch,
            _ => return None,
        };
        let ops = vec![Op { pos: a, remove: 0, insert: vec![ch] }, Op { pos: b + 1, remove: 0, insert: vec![close] }];
        return Some(Edit { ops, cursor: if cursor == b { b + 1 } else { a + 1 }, anchor: if anchor == b { b + 1 } else { a + 1 } });
    }
    // Third backtick / tilde at the start of a line opens a code block: add
    // the closing fence below (unless this closes an open block).
    if prefs.pair_markdown && (ch == b'`' as u16 || ch == b'~' as u16) {
        let (ls, le) = line_bounds(text, cursor);
        let before = s(&text[ls..cursor]);
        let marker = if ch == b'`' as u16 { "``" } else { "~~" };
        let prefix = before.trim_end_matches(marker);
        if cursor == le && before.ends_with(marker) && prefix.chars().all(|c| c == ' ' || c == '\t' || c == '>')
            && !prefix.ends_with(ch as u8 as char) && fences_in(text, 0, ls) % 2 == 0
        {
            let f = format!("{marker}{}", ch as u8 as char);
            let ins = format!("{}\n{prefix}{f}", ch as u8 as char);
            return Some(Edit { ops: vec![Op { pos: cursor, remove: 0, insert: u(&ins) }], cursor: cursor + 1, anchor: cursor + 1 });
        }
    }
    if !prefs.pair_brackets {
        return None;
    }
    let next = text.get(cursor).copied();
    if PAIRS.iter().any(|&(_, c)| c == ch) && next == Some(ch) {
        return Some(Edit { ops: vec![], cursor: cursor + 1, anchor: cursor + 1 });
    }
    if let Some((o, c)) = pair {
        let ok_next = next.is_none_or(|n| n == NL || n == b' ' as u16 || n == b'\t' as u16 || matches!(n, 0x29 | 0x5D | 0x7D | 0x2C | 0x2E | 0x3A | 0x3B));
        if ok_next {
            return Some(Edit { ops: vec![Op { pos: cursor, remove: 0, insert: vec![o, c] }], cursor: cursor + 1, anchor: cursor + 1 });
        }
    }
    None
}

fn is_word(c: u16) -> bool {
    char::from_u32(c as u32).is_some_and(|c| c.is_alphanumeric() || c == '_' || c == '\'')
}

/// Ctrl+B / Ctrl+I / strikethrough / highlight / inline code: wrap the
/// selection (or the word at the cursor) in `marker`, or unwrap it.
pub fn toggle_wrap(text: &[u16], cursor: usize, anchor: usize, marker: &str) -> Edit {
    let m = u(marker);
    let n = m.len();
    let (mut a, mut b) = (cursor.min(anchor), cursor.max(anchor));
    if a == b {
        // Expand to the word around the cursor.
        while a > 0 && is_word(text[a - 1]) {
            a -= 1;
        }
        while b < text.len() && is_word(text[b]) {
            b += 1;
        }
    }
    // `*`, `**` and `***` share a character: `**word**` is bold, not italic.
    let star = b'*' as u16;
    let stars_match = |run: usize| match n {
        1 => run % 2 == 1,
        _ => run >= n,
    };
    let is_stars = m.iter().all(|&c| c == star);
    let before = text[..a].iter().rev().take_while(|&&c| c == star).count();
    let after = text[b..].iter().take_while(|&&c| c == star).count();
    // Already wrapped (markers just outside the selection)?
    if a >= n && b + n <= text.len() && text[a - n..a] == m[..] && text[b..b + n] == m[..] && (!is_stars || stars_match(before.min(after))) {
        let ops = vec![Op { pos: b, remove: n, insert: vec![] }, Op { pos: a - n, remove: n, insert: vec![] }];
        let (c, an) = if cursor == anchor { (cursor - n, cursor - n) } else { (cursor - n, anchor - n) };
        return Edit { ops, cursor: c, anchor: an };
    }
    // Selection includes the markers?
    let lead = text[a..b].iter().take_while(|&&c| c == star).count();
    let trail = text[a..b].iter().rev().take_while(|&&c| c == star).count();
    if b - a >= 2 * n && text[a..a + n] == m[..] && text[b - n..b] == m[..] && (!is_stars || stars_match(lead.min(trail))) {
        let ops = vec![Op { pos: b - n, remove: n, insert: vec![] }, Op { pos: a, remove: n, insert: vec![] }];
        return Edit { ops, cursor: b - 2 * n, anchor: a };
    }
    let ops = vec![Op { pos: b, remove: 0, insert: m.clone() }, Op { pos: a, remove: 0, insert: m.clone() }];
    if cursor == anchor {
        let c = cursor + n;
        Edit { ops, cursor: c, anchor: c }
    } else {
        Edit { ops, cursor: if cursor > anchor { b + n } else { a + n }, anchor: if cursor > anchor { a + n } else { b + n } }
    }
}

pub fn looks_like_url(t: &str) -> bool {
    let t = t.trim();
    (t.starts_with("https://") || t.starts_with("http://") || t.starts_with("mailto:") || t.starts_with("file://")) && !t.contains(char::is_whitespace)
}

/// Ctrl+K: `[selection]()` with the cursor in the parentheses, or
/// `[](url)` when the selection is a URL.
pub fn insert_link(text: &[u16], cursor: usize, anchor: usize) -> Edit {
    let (a, b) = (cursor.min(anchor), cursor.max(anchor));
    let sel = s(&text[a..b]);
    if looks_like_url(&sel) {
        let ins = format!("[]({sel})");
        return Edit { ops: vec![replace(a, b - a, &ins)], cursor: a + 1, anchor: a + 1 };
    }
    let ins = format!("[{sel}]()");
    let c = a + ins.encode_utf16().count() - 1;
    let c = if sel.is_empty() { a + 1 } else { c };
    Edit { ops: vec![replace(a, b - a, &ins)], cursor: c, anchor: c }
}

/// Paste: normalise line endings; a URL pasted over a selection becomes a
/// markdown link.
pub fn paste(text: &[u16], cursor: usize, anchor: usize, clip: &str) -> Edit {
    let (a, b) = (cursor.min(anchor), cursor.max(anchor));
    let clip = clip.replace("\r\n", "\n").replace('\r', "\n").replace(['\u{2028}', '\u{2029}'], "\n");
    let sel = s(&text[a..b]);
    let ins = if !sel.is_empty() && !sel.contains('\n') && !looks_like_url(&sel) && looks_like_url(&clip) {
        format!("[{sel}]({})", clip.trim())
    } else {
        clip
    };
    let c = a + ins.encode_utf16().count();
    Edit { ops: vec![replace(a, b - a, &ins)], cursor: c, anchor: c }
}

/// Ctrl+L: plain → `- [ ] ` → `- [x] ` → plain.
pub fn cycle_task(text: &[u16], cursor: usize) -> Edit {
    let (ls, le) = line_bounds(text, cursor);
    let line = s(&text[ls..le]);
    let p = parse_prefix(&line);
    let base = p.quote.encode_utf16().count() + p.indent.encode_utf16().count();
    let (remove, insert) = match (p.bullet.is_some(), p.task) {
        (true, Some(false)) => (0, None),
        (true, Some(true)) => (p.len - base, Some(String::new())),
        (true, None) => (p.len - base, Some("- [ ] ".to_string())),
        (false, _) => (0, Some("- [ ] ".to_string())),
    };
    let Some(ins) = insert else {
        return toggle_checkbox(text, cursor).unwrap_or(Edit { ops: vec![], cursor, anchor: cursor });
    };
    let at = ls + base;
    let n = ins.encode_utf16().count();
    let new_cursor = if cursor >= at + remove { cursor + n - remove } else { at + n };
    Edit { ops: vec![replace(at, remove, &ins)], cursor: new_cursor, anchor: new_cursor }
}

/// Flip `[ ]` ↔ `[x]` on the task line containing `pos`.
pub fn toggle_checkbox(text: &[u16], pos: usize) -> Option<Edit> {
    let (ls, le) = line_bounds(text, pos.min(text.len()));
    let line = s(&text[ls..le]);
    let p = parse_prefix(&line);
    let done = p.task?;
    // The box sits 4 units (`[ ] `) before the end of the prefix, or 3 when
    // the line ends right after it.
    let box_start = ls + p.len - if line.encode_utf16().count() > p.len || line.ends_with(' ') { 4 } else { 3 };
    let ins = if done { " " } else { "x" };
    Some(Edit { ops: vec![replace(box_start + 1, 1, ins)], cursor: pos, anchor: pos })
}

/// Marks where the content goes in an [`insert_inline`] / [`insert_block`]
/// template. Two marks enclose default text, which ends up selected.
const SLOT: char = '\u{1}';

/// (before, default content, after)
fn split_template(tpl: &str) -> (&str, &str, &str) {
    let mut p = tpl.splitn(3, SLOT);
    match (p.next().unwrap_or(""), p.next(), p.next()) {
        (a, Some(d), Some(c)) => (a, d, c),
        (a, Some(c), None) => (a, "", c),
        (a, None, _) => (a, "", ""),
    }
}

fn len16(s: &str) -> usize {
    s.encode_utf16().count()
}

/// Number of UTF-16 units of a heading marker (`## `) at the start of `s`.
fn heading_len(s: &str) -> usize {
    let n = s.bytes().take_while(|&c| c == b'#').count();
    match s.as_bytes().get(n) {
        Some(b' ') if (1..=6).contains(&n) => n + 1,
        None if (1..=6).contains(&n) => n,
        _ => 0,
    }
}

/// Make the selected lines headings, list items, tasks or quotes: `prefix`
/// is `# `…`###### `, `- `, `1. `, `- [ ] ` or `> `. It replaces another
/// heading or list marker, and is removed when every line already has it.
pub fn toggle_line(text: &[u16], cursor: usize, anchor: usize, prefix: &str) -> Edit {
    let (a, b) = (cursor.min(anchor), cursor.max(anchor));
    let first = line_bounds(text, a).0;
    // A selection that ends at the start of a line doesn't include that line.
    let last = if b > a && text[b - 1] == NL { b - 1 } else { b };
    let single = !text[first..last.max(first)].contains(&NL);
    let numbered = prefix.starts_with("1.");
    // (position, units to replace, the marker there now, usable line?)
    let mut lines: Vec<(usize, usize, bool)> = Vec::new();
    let mut pos = first;
    loop {
        let (ls, le) = line_bounds(text, pos);
        let line = s(&text[ls..le]);
        if single || !line.trim().is_empty() {
            let p = parse_prefix(&line);
            if prefix == "> " {
                let n = if line.starts_with("> ") { 2 } else { usize::from(line.starts_with('>')) };
                lines.push((ls, n, n > 0));
            } else {
                let at = len16(&p.quote) + len16(&p.indent);
                let (remove, has) = if p.bullet.is_some() {
                    let has = match prefix {
                        "- [ ] " => p.task.is_some(),
                        "- " => p.task.is_none() && p.delim == '\0',
                        _ => numbered && p.task.is_none() && p.delim != '\0',
                    };
                    (p.len - at, has)
                } else {
                    let n = heading_len(&line[p.quote.len()..]);
                    (n, n > 0 && line[p.quote.len()..][..n].trim_end() == prefix.trim_end())
                };
                lines.push((ls + at, remove, has));
            }
        }
        if le >= last {
            break;
        }
        pos = le + 1;
    }
    let off = !lines.is_empty() && lines.iter().all(|l| l.2);
    let quote = prefix == "> ";
    let edits: Vec<(usize, usize, String)> = lines
        .iter()
        .enumerate()
        .map(|(i, &(at, remove, _))| match (off, quote) {
            (true, _) => (at, remove, String::new()),
            (false, true) => (at, 0, prefix.to_string()),
            (false, false) if numbered => (at, remove, format!("{}. ", i + 1)),
            (false, false) => (at, remove, prefix.to_string()),
        })
        .collect();
    line_edits(edits, cursor, anchor)
}

/// Change the note's callout whose lines are [start, end) to another type, or
/// to plain text when `name` is empty. A title that only repeats the type
/// follows it; any other title is kept.
pub fn set_callout(text: &[u16], start: usize, end: usize, name: &str, cursor: usize, anchor: usize) -> Option<Edit> {
    let (_, le) = line_bounds(text, start);
    let line = s(&text[start..le]);
    let head = callout_head(&line)?;
    let at = |b: usize| start + len16(&line[..b]);
    let title = line[head.title..].trim();
    let own_title = !title.is_empty() && title != callout_title(&line[head.name.clone()]);
    let mut edits = Vec::new();
    if !name.is_empty() {
        edits.push((at(head.name.start), len16(&line[head.name.clone()]), name.to_string()));
        if !title.is_empty() && !own_title {
            edits.push((at(head.title), le - at(head.title), callout_title(name)));
        }
        return Some(line_edits(edits, cursor, anchor));
    }
    if own_title {
        edits.push((start, at(head.title) - start, String::new()));
    } else {
        edits.push((start, (le + 1).min(end.max(le)) - start, String::new()));
    }
    let mut pos = le + 1;
    while pos < end {
        let (ls, le) = line_bounds(text, pos);
        let line = s(&text[ls..le]);
        let quote = line.len() - line.trim_start().len();
        if let Some(rest) = line[quote..].strip_prefix('>') {
            edits.push((ls, quote + 1 + usize::from(rest.starts_with(' ')), String::new()));
        }
        pos = le + 1;
    }
    Some(line_edits(edits, cursor, anchor))
}

/// Several replacements `(position, units to remove, new text)` in ascending
/// order, with the cursor and anchor staying at their text.
fn line_edits(edits: Vec<(usize, usize, String)>, cursor: usize, anchor: usize) -> Edit {
    let map = |p: usize| {
        let mut out = p as isize;
        for (at, remove, ins) in &edits {
            if p >= at + remove {
                out += len16(ins) as isize - *remove as isize;
            } else if p > *at {
                out += (at + len16(ins)) as isize - p as isize;
            }
        }
        out.max(0) as usize
    };
    let (c, an) = (map(cursor), map(anchor));
    let ops = edits.iter().rev().map(|(at, remove, ins)| replace(*at, *remove, ins)).collect();
    Edit { ops, cursor: c, anchor: an }
}

/// Put the selection into an inline template such as `[[␁]]` or `%%␁%%`.
pub fn insert_inline(text: &[u16], cursor: usize, anchor: usize, tpl: &str) -> Edit {
    let (a, b) = (cursor.min(anchor), cursor.max(anchor));
    let (open, default, close) = split_template(tpl);
    let sel = s(&text[a..b]);
    // `#tag` needs a space before it.
    let gap = if open.starts_with('#') && a > 0 && !matches!(text[a - 1], 0x20 | 0x09 | NL) { " " } else { "" };
    let body = if sel.is_empty() { default } else { &sel };
    let ins = format!("{gap}{open}{body}{close}");
    let start = a + len16(gap) + len16(open);
    let end = start + len16(body);
    let (an, c) = if sel.is_empty() { (start, end) } else { (a + len16(&ins), a + len16(&ins)) };
    Edit { ops: vec![replace(a, b - a, &ins)], cursor: c, anchor: an }
}

/// Insert a block template (code block, callout, table, …) on lines of its
/// own. With `wrap`, the selected lines become its content.
pub fn insert_block(text: &[u16], cursor: usize, anchor: usize, tpl: &str, wrap: bool) -> Edit {
    let (open, default, close) = split_template(tpl);
    let (mut a, mut b) = (cursor.min(anchor), cursor.max(anchor));
    let wrapping = wrap && a != b;
    if !wrapping {
        a = cursor;
        b = cursor;
    } else if text[b - 1] == NL {
        b -= 1;
    }
    let ls = line_bounds(text, a).0;
    let le = line_bounds(text, b.max(a)).1;
    let current = s(&text[ls..le]);
    let blank = |l: &[u16]| s(l).trim().is_empty();
    // Replace the line(s), or go below a line that has text.
    let below = !wrapping && !current.trim().is_empty();
    let (at, remove) = if below { (le, 0) } else { (ls, le - ls) };
    let lead = if below {
        "\n\n"
    } else if ls > 0 && !blank(&text[line_bounds(text, ls - 1).0..ls - 1]) {
        "\n" // `---` or a table right under text would mean something else
    } else {
        ""
    };
    let tail = if le < text.len() && !blank(&text[le + 1..line_bounds(text, le + 1).1]) { "\n" } else { "" };
    // Content lines repeat what precedes the slot on its line (`> `).
    let line_prefix = open.rsplit('\n').next().unwrap_or("");
    let body = if wrapping { current.split('\n').collect::<Vec<_>>().join(&format!("\n{line_prefix}")) } else { default.to_string() };
    let start = at + len16(lead) + len16(open);
    let end = start + len16(&body);
    let ins = format!("{lead}{open}{body}{close}{tail}");
    Edit { ops: vec![replace(at, remove, &ins)], cursor: end, anchor: if wrapping { end } else { start } }
}

/// `[^n]` after the cursor or selection and its definition at the end of the
/// note, where the cursor goes.
pub fn insert_footnote(text: &[u16], cursor: usize, anchor: usize) -> Edit {
    let t = s(text);
    let n = t.split("[^").skip(1).filter_map(|r| r.split(']').next()?.parse::<u32>().ok()).max().unwrap_or(0).saturating_add(1);
    let at = cursor.max(anchor);
    let reference = format!("[^{n}]");
    let newlines = text[at..].iter().rev().take_while(|&&c| c == NL).count();
    // Definitions sit together; otherwise leave a blank line.
    let wanted = if t.trim_end_matches('\n').rsplit('\n').next().is_some_and(|l| l.starts_with("[^")) { 1 } else { 2 };
    let def = format!("{}[^{n}]: ", "\n".repeat(wanted - newlines.min(wanted)));
    let c = text.len() + len16(&reference) + len16(&def);
    Edit { ops: vec![replace(text.len(), 0, &def), replace(at, 0, &reference)], cursor: c, anchor: c }
}

/// Add YAML front matter, or go to the end of what is there.
pub fn insert_front_matter(text: &[u16]) -> Edit {
    let t = s(text);
    if let Some(body) = t.strip_prefix("---\n") {
        let end = if body.starts_with("---") { Some(0) } else { body.find("\n---") };
        if let Some(i) = end {
            let c = 4 + len16(&body[..i]);
            return Edit { ops: vec![], cursor: c, anchor: c };
        }
    }
    let c = len16("---\ntags: ");
    Edit { ops: vec![replace(0, 0, "---\ntags: \n---\n")], cursor: c, anchor: c }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Apply an edit to a string; `|` marks the cursor in input and output.
    fn run(input: &str, f: impl Fn(&[u16], usize) -> Option<Edit>) -> Option<String> {
        let cur = input.find('|').unwrap();
        let t: Vec<u16> = u(&input.replace('|', ""));
        let cur16 = input[..cur].encode_utf16().count();
        let e = f(&t, cur16)?;
        let mut v = t.clone();
        for op in &e.ops {
            v.splice(op.pos..op.pos + op.remove, op.insert.iter().copied());
        }
        let mut out = s(&v[..e.cursor]);
        out.push('|');
        out.push_str(&s(&v[e.cursor..]));
        Some(out)
    }

    fn enter_(i: &str) -> Option<String> {
        run(i, |t, c| enter(t, c, c, &Prefs::default()))
    }

    #[test]
    fn enter_continues_lists() {
        assert_eq!(enter_("- one|").unwrap(), "- one\n- |");
        assert_eq!(enter_("\t* nested|").unwrap(), "\t* nested\n\t* |");
        assert_eq!(enter_("1. first|").unwrap(), "1. first\n2. |");
        assert_eq!(enter_("9) x|").unwrap(), "9) x\n10) |");
        assert_eq!(enter_("- [x] done|").unwrap(), "- [x] done\n- [ ] |");
        assert_eq!(enter_("> quote|").unwrap(), "> quote\n> |");
        assert_eq!(enter_("> - in quote|").unwrap(), "> - in quote\n> - |");
        assert_eq!(enter_("- sp|lit").unwrap(), "- sp\n- |lit");
        assert_eq!(enter_("plain|"), None);
    }

    #[test]
    fn enter_on_empty_item_ends_or_outdents() {
        assert_eq!(enter_("- a\n- |").unwrap(), "- a\n|");
        assert_eq!(enter_("- a\n\t- |").unwrap(), "- a\n- |");
        assert_eq!(enter_("> a\n> |").unwrap(), "> a\n|");
        assert_eq!(enter_("- [ ] |").unwrap(), "|");
    }

    #[test]
    fn code_fences_close_themselves() {
        let p = Prefs::default();
        let tick = |i: &str| run(i, |t, c| type_char(t, c, c, b'`' as u16, &p));
        assert_eq!(tick("``|").unwrap(), "```|\n```");
        assert_eq!(tick("text\n``|").unwrap(), "text\n```|\n```");
        // Closing an open block: no extra fence.
        assert_eq!(tick("```\ncode\n``|"), None);
        // Not at the start of a line.
        assert_eq!(tick("a ``|"), None);
        // Enter on an unclosed opening fence adds the closing fence.
        assert_eq!(enter_("```rust|").unwrap(), "```rust\n|\n```");
        // Already closed below: plain newline.
        assert_eq!(enter_("```|\n```"), None);
        // Enter on a closing fence: plain newline.
        assert_eq!(enter_("```\nx\n```|"), None);
    }

    #[test]
    fn tab_indents_list_items() {
        let p = Prefs::default();
        assert_eq!(run("- a\n- b|", |t, c| indent(t, c, c, false, &p)).unwrap(), "- a\n\t- b|");
        assert_eq!(run("- a\n\t- b|", |t, c| indent(t, c, c, true, &p)).unwrap(), "- a\n- b|");
        assert_eq!(run("plain|", |t, c| indent(t, c, c, false, &p)), None);
        let sp = Prefs { indent_tabs: false, ..Prefs::default() };
        assert_eq!(run("- b|", |t, c| indent(t, c, c, false, &sp)).unwrap(), "    - b|");
    }

    #[test]
    fn backspace_removes_marker_and_pairs() {
        let p = Prefs::default();
        // Markers go one character at a time (plain backspace).
        assert_eq!(run("- |", |t, c| backspace(t, c, c, &p)), None);
        assert_eq!(run("\t- [ ] |x", |t, c| backspace(t, c, c, &p)), None);
        assert_eq!(run("(|)", |t, c| backspace(t, c, c, &p)).unwrap(), "|");
        assert_eq!(run("ab|", |t, c| backspace(t, c, c, &p)), None);
    }

    #[test]
    fn pairs_and_wraps() {
        let p = Prefs::default();
        assert_eq!(run("x |", |t, c| type_char(t, c, c, b'(' as u16, &p)).unwrap(), "x (|)");
        assert_eq!(run("[|]", |t, c| type_char(t, c, c, b'[' as u16, &p)).unwrap(), "[[|]]");
        assert_eq!(run("(a|)", |t, c| type_char(t, c, c, b')' as u16, &p)).unwrap(), "(a)|");
        assert_eq!(run("|word", |t, c| type_char(t, c, c, b'(' as u16, &p)), None);
        // Selection "word" (anchor 0, cursor 4) wrapped in `=`.
        let t = u("word");
        let e = type_char(&t, 4, 0, b'=' as u16, &p).unwrap();
        let mut v = t.clone();
        for op in &e.ops {
            v.splice(op.pos..op.pos + op.remove, op.insert.iter().copied());
        }
        assert_eq!(s(&v), "=word=");
        assert_eq!((e.anchor, e.cursor), (1, 5));
    }

    #[test]
    fn toggles_bold() {
        assert_eq!(run("a wo|rd b", |t, c| Some(toggle_wrap(t, c, c, "**"))).unwrap(), "a **wo|rd** b");
        assert_eq!(run("a **wo|rd** b", |t, c| Some(toggle_wrap(t, c, c, "**"))).unwrap(), "a wo|rd b");
        assert_eq!(run("a | b", |t, c| Some(toggle_wrap(t, c, c, "**"))).unwrap(), "a **|** b");
    }

    #[test]
    fn links_and_paste() {
        assert_eq!(run("|", |t, c| Some(insert_link(t, c, c))).unwrap(), "[|]()");
        let t = u("see docs");
        let e = paste(&t, 8, 4, "https://x.org");
        let mut v = t.clone();
        for op in &e.ops {
            v.splice(op.pos..op.pos + op.remove, op.insert.iter().copied());
        }
        assert_eq!(s(&v), "see [docs](https://x.org)");
        let e = paste(&t, 8, 8, "a\r\nb");
        assert_eq!(s(&e.ops[0].insert), "a\nb");
    }

    #[test]
    fn tasks() {
        assert_eq!(run("buy milk|", |t, c| Some(cycle_task(t, c))).unwrap(), "- [ ] buy milk|");
        assert_eq!(run("- [ ] buy|", |t, c| Some(cycle_task(t, c))).unwrap(), "- [x] buy|");
        assert_eq!(run("- [x] buy|", |t, c| Some(cycle_task(t, c))).unwrap(), "buy|");
        assert_eq!(run("- [ ] a|", |t, c| toggle_checkbox(t, c)).unwrap(), "- [x] a|");
        assert_eq!(run("> - [x] |", |t, c| toggle_checkbox(t, c)).unwrap(), "> - [ ] |");
    }

    #[test]
    fn italic_and_bold_combine() {
        let it = |i: &str| run(i, |t, c| Some(toggle_wrap(t, c, c, "*"))).unwrap();
        assert_eq!(it("**wo|rd**"), "***wo|rd***");
        assert_eq!(it("***wo|rd***"), "**wo|rd**");
        assert_eq!(it("*wo|rd*"), "wo|rd");
        assert_eq!(run("*wo|rd*", |t, c| Some(toggle_wrap(t, c, c, "**"))).unwrap(), "***wo|rd***");
    }

    #[test]
    fn line_prefixes_toggle_and_replace() {
        let l = |i: &str, p: &str| run(i, |t, c| Some(toggle_line(t, c, c, p))).unwrap();
        assert_eq!(l("ti|tle", "## "), "## ti|tle");
        assert_eq!(l("## ti|tle", "## "), "ti|tle");
        assert_eq!(l("# ti|tle", "### "), "### ti|tle");
        assert_eq!(l("- it|em", "# "), "# it|em");
        assert_eq!(l("# it|em", "- "), "- it|em");
        assert_eq!(l("- it|em", "- [ ] "), "- [ ] it|em");
        assert_eq!(l("- [x] it|em", "- "), "- it|em");
        assert_eq!(l("> - q|", "1. "), "> 1. q|");
        assert_eq!(l("a\n|", "> "), "a\n> |");
        assert_eq!(l("> é|", "> "), "é|");
        // Several lines: numbered in order, blank lines skipped, then off.
        let apply = |src: &str, p: &str| {
            let t = u(src);
            let e = toggle_line(&t, t.len(), 0, p);
            let mut v = t.clone();
            for op in &e.ops {
                v.splice(op.pos..op.pos + op.remove, op.insert.iter().copied());
            }
            assert!(e.cursor <= v.len() && e.anchor <= v.len());
            s(&v)
        };
        assert_eq!(apply("a\n\nb\nc\n", "1. "), "1. a\n\n2. b\n3. c\n");
        assert_eq!(apply("1. a\n\n2. b", "1. "), "a\n\nb");
        assert_eq!(apply("- a\nb", "- "), "- a\n- b");
    }

    #[test]
    fn templates() {
        let i = |x: &str, p: &str| run(x, |t, c| Some(insert_inline(t, c, c, p))).unwrap();
        assert_eq!(i("a |b", "[[\u{1}]]"), "a [[|]]b");
        assert_eq!(i("a|", "#\u{1}"), "a #|");
        let b = |x: &str, p: &str| run(x, |t, c| Some(insert_block(t, c, c, p, true))).unwrap();
        assert_eq!(b("|", "```\n\u{1}\n```"), "```\n|\n```");
        assert_eq!(b("te|xt", "```\n\u{1}\n```"), "text\n\n```\n|\n```");
        assert_eq!(b("text\n|\nnext", "---\n\u{1}"), "text\n\n---\n|\n\nnext");
        let t = u("one\ntwo\nthree");
        let e = insert_block(&t, 7, 0, "> [!note] Title\n> \u{1}", true);
        assert_eq!(s(&e.ops[0].insert), "> [!note] Title\n> one\n> two\n");
        assert_eq!((e.ops[0].pos, e.ops[0].remove), (0, 7));
    }

    #[test]
    fn callout_types_change() {
        let set = |x: &str, name: &str| run(x, |t, c| set_callout(t, 0, t.len(), name, c, c)).unwrap();
        assert_eq!(set("> [!tip] My title\n> bo|dy", "warning"), "> [!warning] My title\n> bo|dy");
        assert_eq!(set("> [!tip]- Tip\n> body|", "faq"), "> [!faq]- Faq\n> body|");
        assert_eq!(set("> [!tip]\n> body|", "faq"), "> [!faq]\n> body|");
        assert_eq!(set("> [!tip]\n> one\n>\n> - t|wo\n> > three", ""), "one\n\n- t|wo\n> three");
        assert_eq!(set("> [!tip] Mine\n> one|", ""), "Mine\none|");
        assert_eq!(set("> [!tip]|", ""), "|");
        assert!(run("> quote|", |t, c| set_callout(t, 0, t.len(), "tip", c, c)).is_none());
    }

    #[test]
    fn footnotes_and_front_matter() {
        let f = |x: &str| run(x, |t, c| Some(insert_footnote(t, c, c))).unwrap();
        assert_eq!(f("word| more"), "word[^1] more\n\n[^1]: |");
        assert_eq!(f("a[^1] b|\n\n[^1]: x\n"), "a[^1] b[^2]\n\n[^1]: x\n[^2]: |");
        let m = |x: &str| run(x, |t, _| Some(insert_front_matter(t))).unwrap();
        assert_eq!(m("hi|"), "---\ntags: |\n---\nhi");
        assert_eq!(m("---\na: 1\n---\nhi|"), "---\na: 1|\n---\nhi");
    }
}
