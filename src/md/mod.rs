//! Markdown analysis for Live Preview.
//!
//! Input is the editor's text (UTF-16, exactly as QTextDocument holds it, with
//! `\n` between blocks). Output is per-line information plus non-overlapping
//! style segments in UTF-16 offsets *relative to the line*, which the C++ side
//! turns into `QTextLayout` formats. Nothing here knows about Qt.
//!
//! Parsing is pulldown-cmark (CommonMark, GFM, footnotes, math, wikilinks and
//! YAML front matter) followed by a line scanner for the Obsidian-only syntax
//! it doesn't cover: `==highlight==`, `%%comments%%`, `#tags`, bare URLs and
//! callout headers.

pub mod code;
pub mod embed;
mod incremental;
pub mod obsidian;
pub mod table;
#[cfg(test)]
mod tests;

use pulldown_cmark::{CodeBlockKind, Event, Options, Parser, Tag, TagEnd};
use std::collections::HashMap;
use std::ops::Range;

/// Style bits of a segment. Several can be combined.
pub mod style {
    pub const BOLD: u32 = 1 << 0;
    pub const ITALIC: u32 = 1 << 1;
    pub const STRIKE: u32 = 1 << 2;
    pub const CODE: u32 = 1 << 3;
    pub const HIGHLIGHT: u32 = 1 << 4;
    pub const LINK: u32 = 1 << 5;
    /// Link destination / wikilink target (shown only when revealed).
    pub const URL: u32 = 1 << 6;
    /// Markdown punctuation (`**`, `#`, `[[`…). Faint when shown.
    pub const MARKER: u32 = 1 << 7;
    /// Collapsed to zero width in Live Preview unless the cursor is inside
    /// the segment's reveal range.
    pub const COLLAPSE: u32 = 1 << 8;
    /// Transparent but keeps its width in Live Preview (a decoration such as
    /// a bullet dot or checkbox is drawn in its place).
    pub const GHOST: u32 = 1 << 9;
    pub const TAG: u32 = 1 << 10;
    pub const COMMENT: u32 = 1 << 11;
    pub const MATH: u32 = 1 << 12;
    pub const HTML: u32 = 1 << 13;
    pub const FOOTNOTE: u32 = 1 << 14;
    pub const WIKILINK: u32 = 1 << 15;
    /// Text of a checked task item.
    pub const DONE: u32 = 1 << 16;
    pub const EMBED: u32 = 1 << 17;
    /// List number (`1.`): drawn in the list-marker colour.
    pub const LIST_NUMBER: u32 = 1 << 18;
    /// Callout title text.
    pub const CALLOUT_TITLE: u32 = 1 << 19;
    /// Last character of a footnote reference or label. While that is
    /// collapsed, its number is drawn here: the bits from `NUMBER_SHIFT` on.
    pub const NUMBERED: u32 = 1 << 20;
    pub const NUMBER_SHIFT: u32 = 21;
    pub const NUMBER_MAX: u32 = 1023;
    /// In code blocks, where nothing is numbered, the bits from `NUMBER_SHIFT`
    /// on are the kind of token (see [`super::code::token`]).
    pub const TOKEN_SHIFT: u32 = NUMBER_SHIFT;
    /// The number is that of a definition (`1.`), not a raised reference.
    pub const NUMBER_DEF: u32 = 1 << 31;
}

/// Line kinds.
#[allow(dead_code)]
pub mod kind {
    pub const PARA: u8 = 0;
    pub const HEADING: u8 = 1;
    /// Opening or closing ``` / ~~~ line of a fenced code block.
    pub const FENCE: u8 = 2;
    pub const CODE: u8 = 3;
    pub const HR: u8 = 4;
    pub const TABLE: u8 = 5;
    pub const TABLE_DELIM: u8 = 6;
    /// `---` delimiting YAML front matter.
    pub const FM_FENCE: u8 = 7;
    pub const FM: u8 = 8;
    pub const BLANK: u8 = 9;
    pub const HTML: u8 = 10;
    pub const MATH_FENCE: u8 = 11;
    pub const MATH: u8 = 12;
    pub const FOOTDEF: u8 = 13;
    /// Setext heading underline (`===` / `---` below a heading line).
    pub const SETEXT: u8 = 14;
}

/// List kinds for [`LineInfo::list`].
pub mod list {
    pub const NONE: u8 = 0;
    pub const BULLET: u8 = 1;
    pub const ORDERED: u8 = 2;
    pub const TASK: u8 = 3;
    pub const TASK_DONE: u8 = 4;
    /// A continuation line of a list item (wrapped / lazy / nested paragraph).
    pub const CONT: u8 = 5;
}

/// Line flags.
pub mod flag {
    /// First line of a callout (`> [!type] title`).
    pub const CALLOUT_HEAD: u16 = 1 << 0;
    /// Line is inside a callout.
    pub const CALLOUT: u16 = 1 << 1;
    /// First line of a code block / front matter / math block (for rounded
    /// background corners).
    pub const BLOCK_FIRST: u16 = 1 << 2;
    pub const BLOCK_LAST: u16 = 1 << 3;
    /// Line is entirely inside a `%% … %%` comment.
    pub const COMMENT: u16 = 1 << 4;
    /// Table header row.
    pub const TABLE_HEAD: u16 = 1 << 5;
    /// Line has embeds (see [`Analysis::embeds`]).
    pub const EMBED: u16 = 1 << 6;
    /// Nothing but embeds would show on the line (behind a list marker).
    pub const EMBED_ONLY: u16 = 1 << 7;
}

// `Seg` / `LineInfo` are cxx shared structs so C++ can read them in place.
// Seg: positions are UTF-16 units relative to the line start; `reveal_*` may
// lie outside the line (negative for an element that began earlier).
// LineInfo: `start` is absolute; `marker_start` / `text_start` are offsets in
// the line; `hash` covers everything that affects formatting.
// Embed: `![[file]]` or `![alt](file)`; `start` / `end` are offsets in the
// line, `width` / `height` the size asked for (`|300x200`), 0 = none.
// Table: `rows` lines from line `first` on; its rows are those from
// `row_start` on, the second one the delimiter row, which has no cells.
// `aligns`: 0 none, 1 left, 2 centre, 3 right. Cell: what is between the
// spaces around it, as offsets in the line.
pub use crate::bridge::ffi::{Cell, Embed, LineInfo, Seg, Table, TableRow};

/// A heading for the outline.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Heading {
    pub level: u8,
    pub line: u32,
    pub text: String,
}

/// A link target for Ctrl+click (absolute UTF-16 range).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LinkRef {
    pub start: u32,
    pub end: u32,
    pub target: String,
    pub wiki: bool,
    pub embed: bool,
}

/// A footnote reference (`[^1]`) or the label of a definition (`[^1]:`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Footnote {
    pub start: u32,
    pub end: u32,
    pub label: String,
    /// For a definition: its text, and where that starts.
    pub def: Option<(String, u32)>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Analysis {
    pub lines: Vec<LineInfo>,
    pub segs: Vec<Seg>,
    pub headings: Vec<Heading>,
    pub links: Vec<LinkRef>,
    pub footnotes: Vec<Footnote>,
    /// Files to show in the text, in its order.
    pub embeds: Vec<Embed>,
    /// Tables that can be shown as a grid.
    pub tables: Vec<Table>,
    pub table_rows: Vec<TableRow>,
    pub cells: Vec<Cell>,
    pub words: u32,
    pub chars: u32,
    /// Words and characters of each line.
    pub counts: Vec<(u32, u32)>,
    /// Labels of link reference definitions (`[label]: address`) as written,
    /// with the line they are on.
    pub refdefs: Vec<(u32, String)>,
}

/// What a part of a note needs to know about the rest of it.
#[derive(Default)]
pub struct Context<'a> {
    /// The part doesn't start the note: no front matter.
    pub inside: bool,
    /// Footnotes referred to before and after the part, in order.
    pub before: &'a [String],
    pub after: &'a [String],
}

pub use incremental::reanalyze;

/// A styled range in byte offsets (internal).
#[derive(Clone, Debug)]
struct Span {
    start: usize,
    end: usize,
    style: u32,
    reveal: Range<usize>,
}

/// Maps byte offsets of the UTF-8 text to UTF-16 offsets.
struct OffsetMap {
    ascii: bool,
    /// For non-ASCII text: UTF-16 offset of every line start (byte offsets in
    /// `line_bytes`).
    line_bytes: Vec<usize>,
    line_u16: Vec<u32>,
}

impl OffsetMap {
    fn new(text: &str, line_bytes: &[usize]) -> Self {
        let ascii = text.is_ascii();
        let mut line_u16 = Vec::new();
        if !ascii {
            line_u16.reserve(line_bytes.len());
            let mut acc = 0u32;
            let mut prev = 0usize;
            for &lb in line_bytes {
                acc += text[prev..lb].encode_utf16().count() as u32;
                line_u16.push(acc);
                prev = lb;
            }
        }
        Self { ascii, line_bytes: line_bytes.to_vec(), line_u16 }
    }

    fn u16(&self, text: &str, b: usize) -> u32 {
        if self.ascii {
            return b as u32;
        }
        let li = match self.line_bytes.binary_search(&b) {
            Ok(i) => return self.line_u16[i],
            Err(i) => i - 1,
        };
        let lb = self.line_bytes[li];
        self.line_u16[li] + text[lb..b].encode_utf16().count() as u32
    }
}

fn options() -> Options {
    Options::ENABLE_TABLES
        | Options::ENABLE_FOOTNOTES
        | Options::ENABLE_STRIKETHROUGH
        | Options::ENABLE_TASKLISTS
        | Options::ENABLE_MATH
        | Options::ENABLE_WIKILINKS
}

/// Line-level facts collected while walking the parse tree.
#[derive(Clone, Copy, Default)]
struct LineState {
    kind: u8,
    level: u8,
    quote: u8,
    list: u8,
    list_depth: u8,
    flags: u16,
    marker_start: usize,
    text_start: usize,
}

pub fn analyze(text: &str) -> Analysis {
    analyze_in(text, &Context::default())
}

/// Analyse a part of a note; see [`Context`].
pub fn analyze_in(text: &str, ctx: &Context) -> Analysis {
    // Line starts (byte offsets).
    let mut line_bytes = vec![0usize];
    for (i, b) in text.bytes().enumerate() {
        if b == b'\n' {
            line_bytes.push(i + 1);
        }
    }
    let nlines = line_bytes.len();
    let line_end = |i: usize| -> usize {
        if i + 1 < nlines {
            line_bytes[i + 1] - 1
        } else {
            text.len()
        }
    };
    let line_of = |b: usize| -> usize {
        match line_bytes.binary_search(&b) {
            Ok(i) => i,
            Err(i) => i - 1,
        }
    };

    let mut ls = vec![LineState::default(); nlines];
    for (i, st) in ls.iter_mut().enumerate() {
        if text[line_bytes[i]..line_end(i)].trim().is_empty() {
            st.kind = kind::BLANK;
        }
    }
    let mut spans: Vec<Span> = Vec::new();
    // Byte ranges where the Obsidian scanner must not look (code, math, html,
    // link destinations, front matter).
    let mut excluded: Vec<Range<usize>> = Vec::new();
    let mut links: Vec<(Range<usize>, String, bool, bool)> = Vec::new();
    let mut headings: Vec<(u8, usize, Range<usize>)> = Vec::new();

    // Open tags: (tag start byte, first child byte, last child end byte).
    struct Open {
        child_start: Option<usize>,
        child_end: usize,
    }
    let mut stack: Vec<Open> = Vec::new();
    let mut list_depth: u8 = 0;
    let mut quote_depth: u8 = 0;

    let mark_child = |stack: &mut Vec<Open>, r: &Range<usize>| {
        if let Some(top) = stack.last_mut() {
            if top.child_start.is_none() {
                top.child_start = Some(r.start);
            }
            top.child_end = top.child_end.max(r.end);
        }
    };

    let mut footnotes: Vec<FootnoteRange> = Vec::new();
    let mut tables: Vec<(usize, usize, Vec<u8>)> = Vec::new();
    // Front matter, only at the very start like in Obsidian (pulldown-cmark
    // takes any `---` … `---` for it). The parser gets spaces in its place.
    let front = if ctx.inside { None } else { front_matter(text, &line_bytes, &line_end) };
    let blanked: String;
    let parsed = match front {
        Some(l1) => {
            let end = line_end(l1);
            blanked = text[..end].chars().map(|c| if c == '\n' { "\n".to_string() } else { " ".repeat(c.len_utf8()) }).collect::<String>() + &text[end..];
            for st in &mut ls[..=l1] {
                st.kind = kind::FM;
            }
            ls[0].kind = kind::FM_FENCE;
            ls[0].flags |= flag::BLOCK_FIRST;
            ls[l1].kind = kind::FM_FENCE;
            ls[l1].flags |= flag::BLOCK_LAST;
            excluded.push(0..end);
            for l in [0, l1] {
                let lr = line_bytes[l]..line_end(l);
                spans.push(Span { start: lr.start, end: lr.end, style: style::MARKER, reveal: lr });
            }
            blanked.as_str()
        }
        None => text,
    };
    let mut parser = Parser::new_ext(parsed, options()).into_offset_iter();
    for (ev, r) in parser.by_ref() {
        match ev {
            Event::Start(tag) => {
                mark_child(&mut stack, &r);
                match &tag {
                    Tag::Heading { level, .. } => {
                        let lvl = *level as u8;
                        let l0 = line_of(r.start);
                        let atx = text.as_bytes().get(r.start) == Some(&b'#');
                        if atx {
                            let hashes = text[r.start..].bytes().take_while(|&b| b == b'#').count();
                            let mut m_end = r.start + hashes;
                            m_end += text[m_end..line_end(l0)].bytes().take_while(|&b| b == b' ' || b == b'\t').count();
                            let line = line_bytes[l0]..line_end(l0);
                            spans.push(Span { start: r.start, end: m_end, style: style::MARKER | style::COLLAPSE, reveal: line.clone() });
                            ls[l0].kind = kind::HEADING;
                            ls[l0].level = lvl;
                            headings.push((lvl, l0, m_end..line.end));
                        } else {
                            // Setext (`text` over `---` / `===`): Obsidian's
                            // editor doesn't render these, and they make the
                            // line above jump to a heading while a list item
                            // (`-`, then `- `) is being typed below it. The
                            // text stays a paragraph; the underline shows as
                            // what it looks like: a rule (`---`), a bullet
                            // (`- `) or plain text.
                            let _ = lvl;
                            let l_last = line_of(r.end.saturating_sub(1).max(r.start));
                            let ul = line_bytes[l_last]..line_end(l_last);
                            let t = &text[ul.clone()];
                            let body = t.trim_matches(|c: char| c == ' ' || c == '\t' || c == '>');
                            if body.len() >= 3 && body.bytes().all(|b| b == b'-' || b == b' ') {
                                ls[l_last].kind = kind::HR;
                                spans.push(Span { start: ul.start, end: ul.end, style: style::MARKER | style::COLLAPSE, reveal: ul.clone() });
                            } else if body == "-" && t.trim_end().len() < t.len() {
                                let m = t.find('-').unwrap_or(0);
                                let st = &mut ls[l_last];
                                st.list = list::BULLET;
                                st.list_depth = list_depth.max(1);
                                st.marker_start = m;
                                st.text_start = t.len();
                                spans.push(Span { start: ul.start + m, end: ul.start + m + 1, style: style::GHOST, reveal: ul.clone() });
                            }
                        }
                    }
                    Tag::BlockQuote(_) => {
                        quote_depth += 1;
                        let (l0, l1) = (line_of(r.start), line_of(r.end.saturating_sub(1).max(r.start)));
                        for st in &mut ls[l0..=l1] {
                            st.quote = st.quote.max(quote_depth);
                        }
                    }
                    Tag::CodeBlock(kind_) => {
                        let (l0, l1) = (line_of(r.start), line_of(r.end.saturating_sub(1).max(r.start)));
                        excluded.push(r.clone());
                        match kind_ {
                            CodeBlockKind::Fenced(info) => {
                                for st in &mut ls[l0..=l1] {
                                    st.kind = kind::CODE;
                                }
                                ls[l0].kind = kind::FENCE;
                                ls[l0].flags |= flag::BLOCK_FIRST;
                                let fence_char = text[line_bytes[l0]..].trim_start().as_bytes().first().copied();
                                let last = text[line_bytes[l1]..line_end(l1)].trim_start();
                                if l1 > l0 && fence_char.is_some_and(|c| last.starts_with(c as char)) && last.trim_start_matches(['`', '~']).trim().is_empty() {
                                    ls[l1].kind = kind::FENCE;
                                }
                                ls[l1].flags |= flag::BLOCK_LAST;
                                if let Some(lang) = code::language(info) {
                                    let last = if ls[l1].kind == kind::FENCE { l1 } else { l1 + 1 };
                                    code_spans(text, lang, (l0 + 1..last).map(|l| {
                                        let line = line_bytes[l]..line_end(l);
                                        line.start + quote_prefix(&text.as_bytes()[line.clone()], ls[l].quote)..line.end
                                    }), &mut spans);
                                }
                                // Fence lines are hidden unless the cursor is
                                // somewhere in the block, like Obsidian.
                                for l in [l0, l1] {
                                    if ls[l].kind == kind::FENCE {
                                        let lr = line_bytes[l]..line_end(l);
                                        spans.push(Span { start: lr.start, end: lr.end, style: style::MARKER | style::CODE | style::COLLAPSE, reveal: r.clone() });
                                    }
                                }
                            }
                            CodeBlockKind::Indented => {
                                for st in &mut ls[l0..=l1] {
                                    st.kind = kind::CODE;
                                }
                                ls[l0].flags |= flag::BLOCK_FIRST;
                                ls[l1].flags |= flag::BLOCK_LAST;
                            }
                        }
                    }
                    Tag::HtmlBlock => {
                        let (l0, l1) = (line_of(r.start), line_of(r.end.saturating_sub(1).max(r.start)));
                        for st in &mut ls[l0..=l1] {
                            st.kind = kind::HTML;
                        }
                        excluded.push(r.clone());
                        spans.push(Span { start: r.start, end: r.end, style: style::HTML, reveal: r.clone() });
                    }
                    Tag::List(_) => list_depth += 1,
                    Tag::Item => {
                        // A nested item's range can start at the previous
                        // line's newline; the marker is the first char that
                        // isn't whitespace or a quote `>`.
                        let mpos = r.start + text[r.start..r.end].find(|c: char| !(c.is_whitespace() || c == '>')).unwrap_or(0);
                        let r = mpos..r.end;
                        let l0 = line_of(r.start);
                        let l1 = line_of(r.end.saturating_sub(1).max(r.start));
                        let line = &text[line_bytes[l0]..line_end(l0)];
                        let mstart = r.start - line_bytes[l0];
                        let rest = &line.as_bytes()[mstart.min(line.len())..];
                        let (is_bullet, mlen) = match rest.first() {
                            Some(b'-' | b'*' | b'+') => (true, 1),
                            _ => (false, rest.iter().take_while(|b| b.is_ascii_digit()).count() + 1),
                        };
                        // A marker with nothing after it (`-` at the end of
                        // the line) is an empty item to CommonMark, but
                        // Obsidian keeps showing the dash until a space is
                        // typed; do the same.
                        let bare = mstart + mlen >= line.len();
                        let mut tstart = mstart + mlen;
                        tstart += line.as_bytes()[tstart.min(line.len())..].iter().take_while(|&&b| b == b' ' || b == b'\t').count().min(4);
                        if !bare {
                        let st = &mut ls[l0];
                        st.list = if is_bullet { list::BULLET } else { list::ORDERED };
                        st.list_depth = list_depth;
                        st.marker_start = mstart;
                        st.text_start = tstart.min(line.len());
                        let abs_m = line_bytes[l0] + mstart;
                        let abs_m_end = (abs_m + mlen).min(line_end(l0));
                        let lr = line_bytes[l0]..line_end(l0);
                        if is_bullet {
                            spans.push(Span { start: abs_m, end: abs_m_end, style: style::GHOST, reveal: lr });
                        } else {
                            spans.push(Span { start: abs_m, end: abs_m_end, style: style::LIST_NUMBER, reveal: lr });
                        }
                        for l in l0 + 1..=l1 {
                            if ls[l].list == list::NONE || ls[l].list == list::CONT {
                                ls[l].list = list::CONT;
                                ls[l].list_depth = list_depth;
                                ls[l].text_start = st_text_indent(&text[line_bytes[l]..line_end(l)]);
                            }
                        }
                        }
                    }
                    Tag::Emphasis | Tag::Strong | Tag::Strikethrough => {
                        stack.push(Open { child_start: None, child_end: r.start });
                        let (bit, n) = match tag {
                            Tag::Emphasis => (style::ITALIC, 1),
                            Tag::Strong => (style::BOLD, 2),
                            _ => (style::STRIKE, text[r.start..r.end].bytes().take_while(|&b| b == b'~').count().clamp(1, 2)),
                        };
                        let n = n.min((r.end - r.start) / 2);
                        spans.push(Span { start: r.start, end: r.end, style: bit, reveal: r.clone() });
                        spans.push(Span { start: r.start, end: r.start + n, style: style::MARKER | style::COLLAPSE, reveal: r.clone() });
                        spans.push(Span { start: r.end - n, end: r.end, style: style::MARKER | style::COLLAPSE, reveal: r.clone() });
                        continue;
                    }
                    Tag::Link { .. } | Tag::Image { .. } => {
                        stack.push(Open { child_start: None, child_end: r.start });
                        continue;
                    }
                    Tag::Table(aligns) => {
                        let (l0, l1) = (line_of(r.start), line_of(r.end.saturating_sub(1).max(r.start)));
                        for st in &mut ls[l0..=l1] {
                            st.kind = kind::TABLE;
                        }
                        ls[l0].flags |= flag::TABLE_HEAD;
                        if l0 < l1 {
                            ls[l0 + 1].kind = kind::TABLE_DELIM;
                        }
                        tables.push((l0, l1, aligns.iter().map(|&a| a as u8).collect()));
                    }
                    Tag::FootnoteDefinition(label) => {
                        let l0 = line_of(r.start);
                        ls[l0].kind = kind::FOOTDEF;
                        let line = &text[r.start..line_end(l0)];
                        if let Some(colon) = line.find("]:") {
                            let body = &text[r.start + colon + 2..r.end.max(line_end(l0))];
                            let at = r.start + colon + 2 + body.bytes().take_while(|&c| c == b' ' || c == b'\t').count();
                            let shown = body.lines().map(str::trim).filter(|l| !l.is_empty()).collect::<Vec<_>>().join("\n");
                            footnotes.push((r.start..r.start + colon + 2, label.to_lowercase(), Some((shown.chars().take(600).collect::<String>(), at))));
                        }
                    }
                    _ => {}
                }
                stack.push(Open { child_start: None, child_end: r.start });
            }
            Event::End(tag_end) => {
                let open = stack.pop();
                if let Some(top) = stack.last_mut() {
                    if top.child_start.is_none() {
                        top.child_start = Some(r.start);
                    }
                    top.child_end = top.child_end.max(r.end);
                }
                match tag_end {
                    TagEnd::BlockQuote(_) => quote_depth = quote_depth.saturating_sub(1),
                    TagEnd::List(_) => list_depth = list_depth.saturating_sub(1),
                    TagEnd::Link | TagEnd::Image => {
                        let Some(open) = open else { continue };
                        let embed = matches!(tag_end, TagEnd::Image);
                        link_spans(text, &r, &open.child_start.map(|s| s..open.child_end), embed, &mut spans, &mut links, &mut excluded);
                    }
                    _ => {}
                }
            }
            Event::Code(_) => {
                mark_child(&mut stack, &r);
                let n = text[r.start..r.end].bytes().take_while(|&b| b == b'`').count();
                spans.push(Span { start: r.start, end: r.end, style: style::CODE, reveal: r.clone() });
                spans.push(Span { start: r.start, end: r.start + n, style: style::MARKER | style::COLLAPSE, reveal: r.clone() });
                spans.push(Span { start: r.end - n, end: r.end, style: style::MARKER | style::COLLAPSE, reveal: r.clone() });
                excluded.push(r);
            }
            Event::InlineMath(_) => {
                mark_child(&mut stack, &r);
                spans.push(Span { start: r.start, end: r.end, style: style::MATH, reveal: r.clone() });
                spans.push(Span { start: r.start, end: r.start + 1, style: style::MARKER, reveal: r.clone() });
                spans.push(Span { start: r.end - 1, end: r.end, style: style::MARKER, reveal: r.clone() });
                excluded.push(r);
            }
            Event::DisplayMath(_) => {
                mark_child(&mut stack, &r);
                let (l0, l1) = (line_of(r.start), line_of(r.end.saturating_sub(1).max(r.start)));
                if l1 > l0 {
                    for st in &mut ls[l0..=l1] {
                        st.kind = kind::MATH;
                    }
                    ls[l0].kind = kind::MATH_FENCE;
                    ls[l1].kind = kind::MATH_FENCE;
                    ls[l0].flags |= flag::BLOCK_FIRST;
                    ls[l1].flags |= flag::BLOCK_LAST;
                }
                spans.push(Span { start: r.start, end: r.end, style: style::MATH, reveal: r.clone() });
                spans.push(Span { start: r.start, end: r.start + 2, style: style::MARKER, reveal: r.clone() });
                spans.push(Span { start: r.end.saturating_sub(2).max(r.start), end: r.end, style: style::MARKER, reveal: r.clone() });
                excluded.push(r);
            }
            Event::InlineHtml(_) | Event::Html(_) => {
                mark_child(&mut stack, &r);
                spans.push(Span { start: r.start, end: r.end, style: style::HTML, reveal: r.clone() });
                excluded.push(r);
            }
            Event::FootnoteReference(label) => {
                mark_child(&mut stack, &r);
                footnotes.push((r.clone(), label.to_lowercase(), None));
            }
            Event::TaskListMarker(done) => {
                mark_child(&mut stack, &r);
                let l0 = line_of(r.start);
                let st = &mut ls[l0];
                st.list = if done { list::TASK_DONE } else { list::TASK };
                let lstart = line_bytes[l0];
                let mut t = r.end - lstart;
                t += text.as_bytes()[r.end..line_end(l0)].iter().take_while(|&&b| b == b' ').count().min(1);
                st.text_start = t;
                let lr = lstart..line_end(l0);
                // The `- ` before the box disappears (GHOST + COLLAPSE = always
                // collapsed outside Source mode); the checkbox is drawn over
                // the transparent `[ ]`.
                let m = lstart + st.marker_start;
                if m < r.start {
                    spans.push(Span { start: m, end: r.start, style: style::GHOST | style::COLLAPSE, reveal: lr.clone() });
                }
                spans.push(Span { start: r.start, end: r.end, style: style::GHOST, reveal: lr.clone() });
                if done {
                    spans.push(Span { start: lstart + t, end: lr.end, style: style::DONE, reveal: lr });
                }
            }
            Event::Rule => {
                let l0 = line_of(r.start);
                ls[l0].kind = kind::HR;
                let lr = line_bytes[l0]..line_end(l0);
                spans.push(Span { start: lr.start, end: lr.end, style: style::MARKER | style::COLLAPSE, reveal: lr });
            }
            Event::Text(_) | Event::SoftBreak | Event::HardBreak => mark_child(&mut stack, &r),
        }
    }

    let refdefs: Vec<(u32, String)> = parser.reference_definitions().iter().map(|(label, def)| (line_of(def.span.start) as u32, label.to_string())).collect();
    footnote_spans(&footnotes, ctx, |b| line_end(line_of(b)), &mut spans);

    // Blockquote `>` prefixes and callouts.
    for l in 0..nlines {
        if ls[l].quote == 0 {
            continue;
        }
        let lr = line_bytes[l]..line_end(l);
        let bytes = &text.as_bytes()[lr.clone()];
        let i = quote_prefix(bytes, ls[l].quote);
        if i > 0 {
            spans.push(Span { start: lr.start, end: lr.start + i, style: style::MARKER | style::COLLAPSE, reveal: lr.clone() });
        }
    }
    obsidian::callouts(text, &line_bytes, &line_end, &mut ls, &mut spans);

    // Comments, highlights, tags, bare URLs.
    excluded.sort_by_key(|r| r.start);
    obsidian::inline(text, &line_bytes, &line_end, &mut ls, &excluded, &mut spans, &mut links);

    // Table rows: pipes are markers, and so is the `\` of a `\|`.
    for (l0, l1, _) in &tables {
        for l in *l0..=*l1 {
            let lr = line_bytes[l]..line_end(l);
            if ls[l].kind == kind::TABLE_DELIM {
                spans.push(Span { start: lr.start, end: lr.end, style: style::MARKER, reveal: lr });
                continue;
            }
            for (i, _) in text[lr.clone()].match_indices('|') {
                let p = lr.start + i;
                if i == 0 || text.as_bytes()[p - 1] != b'\\' {
                    spans.push(Span { start: p, end: p + 1, style: style::MARKER, reveal: lr.clone() });
                } else if !links.iter().any(|k| k.0.contains(&p)) {
                    spans.push(Span { start: p - 1, end: p, style: style::MARKER | style::COLLAPSE, reveal: p - 1..p + 1 });
                }
            }
        }
    }

    // ---- flatten spans into per-line segments
    let map = OffsetMap::new(text, &line_bytes);
    spans.sort_by_key(|s| (s.start, std::cmp::Reverse(s.end)));
    let mut out = Analysis { lines: Vec::with_capacity(nlines), ..Default::default() };
    let mut next = 0usize;
    let mut active: Vec<usize> = Vec::new();
    let mut bounds: Vec<usize> = Vec::new();
    links.sort_by_key(|l| l.0.start);
    let mut embeds = links.iter().filter(|l| l.3 && embed::is_file(&l.1)).peekable();
    for l in 0..nlines {
        let (lb, le) = (line_bytes[l], line_end(l));
        active.retain(|&i| spans[i].end > lb);
        while next < spans.len() && spans[next].start < le.max(lb + 1) {
            if spans[next].end > lb || (spans[next].start == spans[next].end && spans[next].start >= lb) {
                active.push(next);
            }
            next += 1;
        }
        let lstart16 = map.u16(text, lb);
        let st = ls[l];
        let seg_start = out.segs.len() as u32;
        bounds.clear();
        for &i in &active {
            let s = &spans[i];
            if s.end <= lb || s.start >= le {
                continue;
            }
            bounds.push(s.start.max(lb));
            bounds.push(s.end.min(le));
        }
        bounds.sort_unstable();
        bounds.dedup();
        for w in bounds.windows(2) {
            let (a, b) = (w[0], w[1]);
            let mut bits = 0u32;
            let mut reveal: Option<&Range<usize>> = None;
            for &i in &active {
                let s = &spans[i];
                if s.start <= a && s.end >= b {
                    bits |= s.style;
                    if s.style & (style::COLLAPSE | style::GHOST | style::MARKER) != 0 {
                        // Innermost (latest-starting) marker wins.
                        if reveal.is_none_or(|r| s.reveal.start >= r.start) {
                            reveal = Some(&s.reveal);
                        }
                    }
                }
            }
            if bits == 0 {
                continue;
            }
            let rv = reveal.cloned().unwrap_or(a..b);
            let s16 = map.u16(text, a);
            let e16 = map.u16(text, b);
            let rs = map.u16(text, rv.start.min(text.len())) as i64 - lstart16 as i64;
            let re = map.u16(text, rv.end.min(text.len())) as i64 - lstart16 as i64;
            // Merge with the previous segment when identical and adjacent.
            let in_line = out.segs.len() as u32 > seg_start;
            if let Some(prev) = out.segs.last_mut() {
                if in_line && prev.style == bits && prev.start + prev.len == s16 - lstart16 && prev.reveal_start == rs as i32 && prev.reveal_end == re as i32 {
                    prev.len += e16 - s16;
                    continue;
                }
            }
            out.segs.push(Seg { start: s16 - lstart16, len: e16 - s16, style: bits, reveal_start: rs as i32, reveal_end: re as i32 });
        }
        let seg_count = out.segs.len() as u32 - seg_start;
        let lend16 = map.u16(text, le);
        let to16 = |b: usize| -> u16 { (map.u16(text, (lb + b).min(le)) - lstart16).min(u16::MAX as u32) as u16 };
        let mut flags = st.flags;
        let first_embed = out.embeds.len();
        while let Some((r, target, wiki, _)) = embeds.next_if(|e| e.0.start < le) {
            // Table cells have no room for them.
            if r.end > le || matches!(st.kind, kind::TABLE | kind::TABLE_DELIM) || flags & flag::COMMENT != 0 {
                continue;
            }
            let (width, height) = embed::size(&text[r.clone()]);
            let (start, end) = (map.u16(text, r.start) - lstart16, map.u16(text, r.end) - lstart16);
            out.embeds.push(Embed { line: l as u32, start, end, width, height, wiki: *wiki, target: target.clone() });
        }
        if out.embeds.len() > first_embed {
            flags |= flag::EMBED;
            let from = if matches!(st.list, list::NONE | list::CONT) { 0 } else { st.text_start };
            let hidden = |at: u32| {
                out.embeds[first_embed..].iter().any(|e| at >= e.start && at < e.end)
                    || out.segs[seg_start as usize..].iter().any(|s| s.style & style::COLLAPSE != 0 && at >= s.start && at < s.start + s.len)
            };
            let mut at = map.u16(text, (lb + from).min(le)) - lstart16;
            let only = text[(lb + from).min(le)..le].chars().all(|c| {
                let here = at;
                at += c.len_utf16() as u32;
                c.is_whitespace() || hidden(here)
            });
            if only && st.kind != kind::FOOTDEF && flags & flag::CALLOUT_HEAD == 0 {
                flags |= flag::EMBED_ONLY;
            }
        }
        let mut info = LineInfo {
            start: lstart16,
            len: lend16 - lstart16,
            kind: st.kind,
            level: st.level,
            quote: st.quote,
            list: st.list,
            list_depth: st.list_depth,
            flags,
            marker_start: to16(st.marker_start),
            text_start: to16(st.text_start),
            seg_start,
            seg_count,
            hash: 0,
        };
        info.hash = line_hash(&info, &out.segs[seg_start as usize..]);
        out.lines.push(info);
    }

    for (l0, l1, aligns) in tables {
        // One that starts behind a list marker or is commented out stays as it is.
        if l1 == l0 || ls[l0..=l1].iter().any(|s| !matches!(s.list, list::NONE | list::CONT) || s.flags & flag::COMMENT != 0) {
            continue;
        }
        let row_start = out.table_rows.len() as u32;
        let mut cols = aligns.len();
        for l in l0..=l1 {
            let cell_start = out.cells.len() as u32;
            if ls[l].kind != kind::TABLE_DELIM {
                let line = &text[line_bytes[l]..line_end(l)];
                let from = quote_prefix(line.as_bytes(), ls[l].quote);
                let to16 = |b: usize| map.u16(text, line_bytes[l] + from + b) - map.u16(text, line_bytes[l]);
                out.cells.extend(table::cells(&line[from..]).into_iter().map(|c| Cell { start: to16(c.start), end: to16(c.end) }));
            }
            let cells = out.cells.len() as u32 - cell_start;
            cols = cols.max(cells as usize);
            out.table_rows.push(TableRow { cell_start, cells });
        }
        out.tables.push(Table { first: l0 as u32, rows: (l1 - l0 + 1) as u32, cols: cols as u32, row_start, aligns });
    }
    for (lvl, l, r) in headings {
        let t = text[r.start.min(text.len())..r.end.min(text.len())].trim().trim_end_matches('#').trim();
        out.headings.push(Heading { level: lvl, line: l as u32, text: t.to_string() });
    }
    for (r, target, wiki, embed) in links {
        out.links.push(LinkRef { start: map.u16(text, r.start), end: map.u16(text, r.end), target, wiki, embed });
    }
    out.links.sort_by_key(|l| l.start);
    for (r, label, def) in footnotes {
        let def = def.map(|(t, at)| (t, map.u16(text, at)));
        out.footnotes.push(Footnote { start: map.u16(text, r.start), end: map.u16(text, r.end), label, def });
    }
    out.footnotes.sort_by_key(|f| f.start);
    out.counts = (0..nlines).map(|l| count_words(&text[line_bytes[l]..line_end(l)])).collect();
    out.words = out.counts.iter().map(|c| c.0).sum();
    out.chars = out.counts.iter().map(|c| c.1).sum();
    out.refdefs = refdefs;
    out.refdefs.sort();
    out
}

/// A [`Footnote`] in byte offsets: range, label, and a definition's text and
/// where that starts.
type FootnoteRange = (Range<usize>, String, Option<(String, usize)>);

/// Footnotes are numbered in the order the text first refers to them,
/// whatever their labels. A definition nothing refers to has no number and
/// stays as written.
fn footnote_spans(footnotes: &[FootnoteRange], ctx: &Context, line_end: impl Fn(usize) -> usize, spans: &mut Vec<Span>) {
    let mut numbers: HashMap<&str, u32> = HashMap::new();
    let here = footnotes.iter().filter(|f| f.2.is_none()).map(|f| f.1.as_str());
    for label in ctx.before.iter().map(String::as_str).chain(here).chain(ctx.after.iter().map(String::as_str)) {
        let next = numbers.len() as u32 + 1;
        numbers.entry(label).or_insert(next);
    }
    for (r, label, def) in footnotes {
        let number = numbers.get(label.as_str()).copied().filter(|&n| n <= style::NUMBER_MAX);
        let reveal = if def.is_some() { r.start..line_end(r.start) } else { r.clone() };
        let collapse = if number.is_some() { style::COLLAPSE } else { 0 };
        let close = r.end - if def.is_some() { 2 } else { 1 };
        spans.push(Span { start: r.start, end: r.end, style: style::FOOTNOTE | collapse, reveal: reveal.clone() });
        spans.push(Span { start: r.start, end: (r.start + 2).min(r.end), style: style::MARKER, reveal: reveal.clone() });
        spans.push(Span { start: close, end: r.end, style: style::MARKER, reveal: reveal.clone() });
        if let Some(n) = number {
            let bits = style::NUMBERED | n << style::NUMBER_SHIFT | if def.is_some() { style::NUMBER_DEF } else { 0 };
            spans.push(Span { start: r.end - 1, end: r.end, style: bits, reveal });
        }
    }
}

/// Highlight a code block, given as its lines without their `> `.
fn code_spans(text: &str, lang: code::Lang, lines: impl Iterator<Item = Range<usize>>, spans: &mut Vec<Span>) {
    let lines: Vec<Range<usize>> = lines.collect();
    let mut src = String::new();
    let mut starts = Vec::with_capacity(lines.len());
    for l in &lines {
        starts.push(src.len());
        src.push_str(&text[l.clone()]);
        src.push('\n');
    }
    for (r, kind) in code::tokens(lang, &src) {
        let mut l = starts.partition_point(|&s| s <= r.start) - 1;
        // A comment or string may go over several lines.
        while l < lines.len() && starts[l] < r.end {
            let (from, to) = (r.start.max(starts[l]) - starts[l], (r.end - starts[l]).min(lines[l].len()));
            if from < to {
                let (start, end) = (lines[l].start + from, lines[l].start + to);
                spans.push(Span { start, end, style: kind << style::TOKEN_SHIFT, reveal: start..end });
            }
            l += 1;
        }
    }
}

/// The last line of the front matter, if the note starts with one.
fn front_matter(text: &str, line_bytes: &[usize], line_end: &dyn Fn(usize) -> usize) -> Option<usize> {
    let fence = |l: usize| text[line_bytes[l]..line_end(l)].trim_end() == "---";
    if line_bytes.len() < 2 || !fence(0) {
        return None;
    }
    (1..line_bytes.len()).find(|&l| fence(l))
}

/// Length of the `> ` markers before a line that is `depth` quotes deep.
pub fn quote_prefix(bytes: &[u8], depth: u8) -> usize {
    let mut i = 0;
    for _ in 0..depth {
        let sp = bytes[i..].iter().take_while(|&&b| b == b' ').count();
        if sp > 3 || bytes.get(i + sp) != Some(&b'>') {
            break;
        }
        i += sp + 1;
        if bytes.get(i) == Some(&b' ') {
            i += 1;
        }
    }
    i
}

/// Indentation (in UTF-16 units) of a continuation line.
fn st_text_indent(line: &str) -> usize {
    line.bytes().take_while(|&b| b == b' ' || b == b'\t').count()
}

fn link_spans(
    text: &str,
    r: &Range<usize>,
    child: &Option<Range<usize>>,
    embed: bool,
    spans: &mut Vec<Span>,
    links: &mut Vec<(Range<usize>, String, bool, bool)>,
    excluded: &mut Vec<Range<usize>>,
) {
    let src = &text[r.clone()];
    let bang = usize::from(embed && src.starts_with('!'));
    if src[bang..].starts_with("[[") && src.ends_with("]]") {
        // Wikilink / embed: [[target]] or [[target|alias]].
        let inner = (r.start + bang + 2)..(r.end - 2);
        let body = &text[inner.clone()];
        let target = body.split('|').next().unwrap_or("").to_string();
        spans.push(Span { start: r.start, end: inner.start, style: style::MARKER | style::COLLAPSE, reveal: r.clone() });
        spans.push(Span { start: inner.end, end: r.end, style: style::MARKER | style::COLLAPSE, reveal: r.clone() });
        let mut shown = inner.clone();
        if let Some(bar) = body.find('|') {
            spans.push(Span { start: inner.start, end: inner.start + bar + 1, style: style::URL | style::COLLAPSE, reveal: r.clone() });
            shown.start = inner.start + bar + 1;
        }
        let bits = style::LINK | style::WIKILINK | if embed { style::EMBED } else { 0 };
        spans.push(Span { start: shown.start, end: shown.end, style: bits, reveal: r.clone() });
        links.push((r.clone(), target, true, embed));
        return;
    }
    if src.starts_with('<') && src.ends_with('>') {
        // Autolink.
        spans.push(Span { start: r.start, end: r.start + 1, style: style::MARKER | style::COLLAPSE, reveal: r.clone() });
        spans.push(Span { start: r.end - 1, end: r.end, style: style::MARKER | style::COLLAPSE, reveal: r.clone() });
        spans.push(Span { start: r.start + 1, end: r.end - 1, style: style::LINK, reveal: r.clone() });
        links.push((r.clone(), src[1..src.len() - 1].to_string(), false, false));
        return;
    }
    // [text](dest) / ![alt](src) / [text][ref] / [text].
    let open = r.start + bang + 1;
    let close = match child {
        Some(c) if c.end > open => text[c.end..r.end].find(']').map(|i| c.end + i).unwrap_or(c.end),
        _ => text[open..r.end].find(']').map(|i| open + i).unwrap_or(open),
    };
    if close >= r.end {
        return;
    }
    let dest = crate::link::parse(src).map(|p| p.target).unwrap_or_default();
    spans.push(Span { start: r.start, end: open, style: style::MARKER | style::COLLAPSE, reveal: r.clone() });
    spans.push(Span { start: close, end: close + 1, style: style::MARKER | style::COLLAPSE, reveal: r.clone() });
    if close + 1 < r.end {
        spans.push(Span { start: close + 1, end: r.end, style: style::URL | style::COLLAPSE, reveal: r.clone() });
        excluded.push(close + 1..r.end);
    }
    let bits = style::LINK | if embed { style::EMBED } else { 0 };
    spans.push(Span { start: open, end: close, style: bits, reveal: r.clone() });
    links.push((r.clone(), dest, false, embed));
}

fn line_hash(info: &LineInfo, segs: &[Seg]) -> u32 {
    // FNV-1a over the position-independent fields.
    let mut h: u32 = 0x811c_9dc5;
    let mut eat = |v: u32| {
        for b in v.to_le_bytes() {
            h ^= b as u32;
            h = h.wrapping_mul(0x0100_0193);
        }
    };
    eat(info.len);
    eat(info.kind as u32 | (info.level as u32) << 8 | (info.quote as u32) << 16 | (info.list as u32) << 24);
    eat(info.list_depth as u32 | (info.flags as u32) << 8);
    eat(info.marker_start as u32 | (info.text_start as u32) << 16);
    for s in segs {
        eat(s.start);
        eat(s.len);
        eat(s.style);
        eat(s.reveal_start as u32);
        eat(s.reveal_end as u32);
    }
    // Never 0 / -1 (u32::MAX), which C++ uses as "not formatted yet".
    match h | 1 {
        u32::MAX => 1,
        v => v,
    }
}

/// Word and character counts the way Obsidian's status bar does (words are
/// runs of non-whitespace; CJK characters count one word each).
pub fn count_words(text: &str) -> (u32, u32) {
    let mut words = 0u32;
    let mut chars = 0u32;
    let mut in_word = false;
    for c in text.chars() {
        if c != '\n' && c != '\r' {
            chars += 1;
        }
        let cjk = matches!(c as u32, 0x3040..=0x30ff | 0x3400..=0x4dbf | 0x4e00..=0x9fff | 0xac00..=0xd7af | 0xf900..=0xfaff);
        if cjk {
            words += 1;
            in_word = false;
        } else if c.is_whitespace() {
            in_word = false;
        } else if !in_word {
            in_word = true;
            words += 1;
        }
    }
    (words, chars)
}
