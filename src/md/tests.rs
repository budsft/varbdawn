use super::*;

fn segs_of(a: &Analysis, line: usize) -> Vec<(u32, u32, u32)> {
    let li = &a.lines[line];
    a.segs[li.seg_start as usize..(li.seg_start + li.seg_count) as usize].iter().map(|s| (s.start, s.len, s.style)).collect()
}

fn has(a: &Analysis, line: usize, start: u32, len: u32, bits: u32) -> bool {
    segs_of(a, line).iter().any(|&(s, l, st)| s == start && l == len && st & bits == bits)
}

#[test]
fn headings_hide_hashes() {
    let a = analyze("# Title\n### Sub");
    assert_eq!(a.lines[0].kind, kind::HEADING);
    assert_eq!(a.lines[0].level, 1);
    assert_eq!(a.lines[1].level, 3);
    assert!(has(&a, 0, 0, 2, style::MARKER | style::COLLAPSE));
    assert!(has(&a, 1, 0, 4, style::MARKER | style::COLLAPSE));
    assert_eq!(a.headings[1].text, "Sub");
}

#[test]
fn emphasis_markers() {
    let a = analyze("a **bold** and *it* ~~x~~");
    assert!(has(&a, 0, 2, 2, style::MARKER | style::COLLAPSE | style::BOLD));
    assert!(has(&a, 0, 4, 4, style::BOLD));
    assert!(has(&a, 0, 8, 2, style::MARKER | style::BOLD));
    assert!(has(&a, 0, 16, 2, style::ITALIC));
    assert!(has(&a, 0, 20, 2, style::MARKER | style::STRIKE));
}

#[test]
fn lists_and_tasks() {
    let a = analyze("- one\n\t- two\n1. num\n- [ ] todo\n- [x] done");
    assert_eq!(a.lines[0].list, list::BULLET);
    assert_eq!(a.lines[0].text_start, 2);
    assert_eq!(a.lines[1].list_depth, 2);
    assert_eq!(a.lines[1].marker_start, 1);
    assert_eq!(a.lines[2].list, list::ORDERED);
    assert_eq!(a.lines[3].list, list::TASK);
    assert_eq!(a.lines[3].text_start, 6);
    assert_eq!(a.lines[4].list, list::TASK_DONE);
    assert!(has(&a, 4, 6, 4, style::DONE));
    assert!(has(&a, 0, 0, 1, style::GHOST));
    assert!(has(&a, 3, 0, 2, style::GHOST | style::COLLAPSE));
}

#[test]
fn code_blocks_and_inline_code() {
    let a = analyze("text `code` x\n```rust\nfn x() {}\n```\n");
    assert!(has(&a, 0, 5, 1, style::MARKER | style::CODE));
    assert!(has(&a, 0, 6, 4, style::CODE));
    assert_eq!(a.lines[1].kind, kind::FENCE);
    assert_eq!(a.lines[2].kind, kind::CODE);
    assert_eq!(a.lines[3].kind, kind::FENCE);
    // No highlight/tag parsing inside code.
    let b = analyze("```\n#notatag ==no==\n```");
    assert_eq!(segs_of(&b, 1).len(), 0);
}

#[test]
fn obsidian_syntax() {
    let a = analyze("==hi== #tag #123 [[Note|alias]] %%c%% https://x.org.");
    let s = segs_of(&a, 0);
    assert!(has(&a, 0, 0, 2, style::MARKER | style::COLLAPSE | style::HIGHLIGHT));
    assert!(has(&a, 0, 2, 2, style::HIGHLIGHT));
    assert!(has(&a, 0, 7, 4, style::TAG));
    assert!(!s.iter().any(|&(st, _, b)| st == 12 && b & style::TAG != 0), "numeric tag: {s:?}");
    // [[Note|alias]]: `[[` + `Note|` collapsed, alias shown as link.
    assert!(has(&a, 0, 17, 2, style::MARKER | style::COLLAPSE));
    assert!(has(&a, 0, 19, 5, style::URL | style::COLLAPSE));
    assert!(has(&a, 0, 24, 5, style::LINK | style::WIKILINK));
    assert!(has(&a, 0, 32, 5, style::COMMENT));
    assert!(has(&a, 0, 38, 13, style::LINK));
    assert_eq!(a.links.iter().find(|l| l.wiki).unwrap().target, "Note");
    assert!(a.links.iter().any(|l| l.target == "https://x.org"));
}

#[test]
fn markdown_links() {
    let a = analyze("see [docs](https://x.org/a) now");
    assert!(has(&a, 0, 4, 1, style::MARKER | style::COLLAPSE));
    assert!(has(&a, 0, 5, 4, style::LINK));
    assert!(has(&a, 0, 9, 1, style::MARKER | style::COLLAPSE));
    assert!(has(&a, 0, 10, 17, style::URL | style::COLLAPSE));
    assert_eq!(a.links[0].target, "https://x.org/a");
}

#[test]
fn quotes_and_callouts() {
    let a = analyze("> [!warning] Careful\n> body\n\n> plain quote");
    assert_eq!(a.lines[0].flags & flag::CALLOUT_HEAD, flag::CALLOUT_HEAD);
    assert_eq!(a.lines[1].flags & flag::CALLOUT, flag::CALLOUT);
    assert_eq!(a.lines[0].level, obsidian::callout_index("warning"));
    assert!(has(&a, 0, 13, 7, style::CALLOUT_TITLE));
    assert_eq!(a.lines[3].quote, 1);
    assert_eq!(a.lines[3].flags & flag::CALLOUT, 0);
    assert!(has(&a, 3, 0, 2, style::MARKER | style::COLLAPSE));
}

#[test]
fn frontmatter_hr_table() {
    let a = analyze("---\ntitle: x\n---\n\ntext\n\n---\n\n| a | b |\n|---|---|\n| 1 | 2 |\n");
    assert_eq!(a.lines[0].kind, kind::FM_FENCE);
    assert_eq!(a.lines[1].kind, kind::FM);
    assert_eq!(a.lines[2].kind, kind::FM_FENCE);
    assert_eq!(a.lines[6].kind, kind::HR);
    assert_eq!(a.lines[8].kind, kind::TABLE);
    assert_eq!(a.lines[9].kind, kind::TABLE_DELIM);
    assert!(has(&a, 8, 0, 1, style::MARKER));
    // Only at the start: two rules with text between are rules.
    let b = analyze("text\n\n---\nmore: text\n---\n");
    assert_eq!([b.lines[2].kind, b.lines[3].kind, b.lines[4].kind], [kind::HR, kind::PARA, kind::HR]);
    let c = analyze("---\nx: é ok\n---\n# Title\n");
    assert_eq!((c.lines[1].kind, c.lines[3].kind), (kind::FM, kind::HEADING));
    assert_eq!(c.headings.len(), 1);
    // Not closed (yet).
    assert_eq!(analyze("---\ntitle: x\n").lines[0].kind, kind::HR);
}

#[test]
fn utf16_offsets() {
    // 😀 is 2 UTF-16 units, é is 1; offsets must be UTF-16.
    let a = analyze("😀 é **b**\n中文 *i*");
    assert!(has(&a, 0, 5, 2, style::MARKER | style::BOLD));
    assert_eq!(a.lines[0].len, 10);
    assert_eq!(a.lines[1].start, 11);
    assert!(has(&a, 1, 3, 1, style::MARKER | style::ITALIC));
}

#[test]
fn hash_is_position_independent() {
    let a = analyze("x\n**b**");
    let b = analyze("longer first line\n**b**");
    assert_eq!(a.lines[1].hash, b.lines[1].hash);
    assert_ne!(a.lines[0].hash, b.lines[0].hash);
}

#[test]
fn counts_words() {
    assert_eq!(count_words("hello world\nfoo"), (3, 14));
    assert_eq!(count_words("中文"), (2, 2));
}

#[test]
fn large_document_is_fast() {
    let chunk = "# Heading\n\nSome **bold** and *italic* text with a [[link]] and `code`.\n- item one\n- [ ] task\n> quote\n\n```\ncode block\n```\n\n";
    let text = chunk.repeat(1_000_000 / chunk.len());
    let t = std::time::Instant::now();
    let a = analyze(&text);
    let ms = t.elapsed().as_secs_f64() * 1000.0;
    eprintln!("analyze 1 MB: {ms:.1} ms, {} lines, {} segs", a.lines.len(), a.segs.len());
    assert!(a.lines.len() > 50_000);
}



#[test]
fn code_is_highlighted() {
    let kind = |k: u32| k << style::TOKEN_SHIFT;
    let a = analyze("> ```js\n> /* é\n> x */ let a\n> ```\n\n```\nlet a\n```\n- x\n  ```py\n  def f():\n  ```");
    assert!(has(&a, 1, 2, 4, kind(code::token::COMMENT)));
    assert!(has(&a, 2, 2, 4, kind(code::token::COMMENT)));
    assert!(has(&a, 2, 7, 3, kind(code::token::KEYWORD)));
    assert!(segs_of(&a, 6).is_empty());
    assert!(has(&a, 10, 2, 3, kind(code::token::KEYWORD)));
    // A fence that isn't closed yet.
    let a = analyze("```rust\nfn x");
    assert!(has(&a, 1, 0, 2, kind(code::token::KEYWORD)));
    let code = "fn main() { let x: Vec<u32> = vec![1, 2, 3]; println!(\"{x:?}\"); } // done\n".repeat(13_000);
    let t = std::time::Instant::now();
    let a = analyze(&format!("```rust\n{code}```\n"));
    eprintln!("analyze 1 MB of code: {:.1} ms, {} segs", t.elapsed().as_secs_f64() * 1000.0, a.segs.len());
}

#[test]
fn bare_dash_is_not_a_bullet_until_space() {
    let a = analyze("-");
    assert_eq!(a.lines[0].list, list::NONE);
    assert!(segs_of(&a, 0).is_empty());
    let b = analyze("- ");
    assert_eq!(b.lines[0].list, list::BULLET);
    let c = analyze("- a\n-");
    assert_eq!(c.lines[1].list, list::NONE);
    let d = analyze("1.");
    assert_eq!(d.lines[0].list, list::NONE);
}

#[test]
fn no_setext_headings() {
    // `-` under text must not turn the text into a heading.
    let a = analyze("dfdf\n-");
    assert_eq!(a.lines[0].kind, kind::PARA);
    assert_eq!(a.lines[1].list, list::NONE);
    let b = analyze("- dfdf\n- ");
    assert_eq!(b.lines[0].kind, kind::PARA);
    assert_eq!(b.lines[1].list, list::BULLET);
    let c = analyze("text\n---");
    assert_eq!(c.lines[0].kind, kind::PARA);
    assert_eq!(c.lines[1].kind, kind::HR);
    let d = analyze("title\n===");
    assert_eq!(d.lines[0].kind, kind::PARA);
    assert!(d.headings.is_empty());
}

#[test]
fn fences_reveal_with_the_whole_block() {
    let a = analyze("```\ncode\n```\nafter");
    let open = a.segs[a.lines[0].seg_start as usize];
    assert!(open.style & style::COLLAPSE != 0);
    // Reveal range covers the block: from the opening fence to the end of
    // the closing fence (relative to each fence line).
    assert_eq!((open.reveal_start, open.reveal_end), (0, 12));
    let close = a.segs[a.lines[2].seg_start as usize];
    assert_eq!((close.reveal_start, close.reveal_end), (-9, 3));
}

#[test]
fn footnotes_know_their_text() {
    let a = analyze("é one[^1] two[^Note]\n\n[^1]: First **text**.\n\n[^note]: Second\n    more\n");
    let f: Vec<_> = a.footnotes.iter().map(|f| (f.start, f.end, f.label.as_str(), f.def.clone())).collect();
    assert_eq!(f[0], (5, 9, "1", None));
    assert_eq!(f[1], (13, 20, "note", None));
    assert_eq!(f[2], (22, 27, "1", Some(("First **text**.".to_string(), 28))));
    assert_eq!(f[3].3.as_ref().unwrap().0, "Second\nmore");
}

#[test]
fn link_addresses_keep_their_parentheses() {
    let a = analyze("[w](https://en.wikipedia.org/wiki/A_(b)) x");
    assert_eq!(a.links[0].target, "https://en.wikipedia.org/wiki/A_(b)");
}

#[test]
fn footnotes_are_numbered_by_first_reference() {
    let a = analyze("x[^b] y[^a] z[^b]\n\n[^a]: A\n\n[^b]: B\n\n[^c]: C\n");
    let number = |line: usize| -> Vec<(u32, bool)> {
        let l = a.lines[line];
        a.segs[l.seg_start as usize..(l.seg_start + l.seg_count) as usize]
            .iter()
            .filter(|s| s.style & style::NUMBERED != 0)
            .map(|s| ((s.style >> style::NUMBER_SHIFT) & style::NUMBER_MAX, s.style & style::NUMBER_DEF != 0))
            .collect()
    };
    assert_eq!(number(0), [(1, false), (2, false), (1, false)]);
    assert_eq!((number(2), number(4)), (vec![(2, true)], vec![(1, true)]));
    // Nothing refers to it: shown as written.
    assert!(number(6).is_empty());
    assert!(has(&a, 0, 1, 2, style::FOOTNOTE | style::MARKER | style::COLLAPSE));
}

#[test]
fn callout_heads() {
    let name = |l: &str| obsidian::callout_head(l).map(|h| (l[h.name.clone()].to_string(), l[h.title..].to_string()));
    assert_eq!(name("> [!tldr]- Short"), Some(("tldr".into(), "Short".into())));
    assert_eq!(name(">[!NOTE]"), Some(("NOTE".into(), "".into())));
    assert_eq!(name("> [!a b] x"), None);
    assert_eq!(name("> [link]"), None);
    assert_eq!(obsidian::callout_title("NOTE"), "Note");
    assert_eq!(obsidian::callout_title("my-own"), "My own");
}


