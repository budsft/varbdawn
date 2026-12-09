//! Embeds: which ones refer to a file, the size asked for, and the part of a
//! note that `![[note#heading]]` or `![[note#^block]]` shows.

use super::{analyze, kind, list};

/// Longer notes are cut off when shown inside another one.
const MAX_EXCERPT: usize = 40_000;

/// Whether the target is a file, not something on the web.
pub fn is_file(target: &str) -> bool {
    !target.is_empty() && !target.contains("://") && !target.starts_with("data:") && !target.starts_with("//")
}

/// The size in `![[a.png|300]]`, `![[a.png|alt|300x200]]` or
/// `![alt|300](a.png)`; 0 = not given.
pub fn size(src: &str) -> (u32, u32) {
    let Some(p) = crate::link::parse(src) else { return (0, 0) };
    let wiki = p.form == crate::link::Form::Wiki;
    let last = match p.text.rsplit_once('|') {
        Some((_, last)) => last,
        None if wiki && p.text != p.target => &p.text,
        None => return (0, 0),
    };
    let number = |s: &str| s.parse::<u32>().ok().filter(|n| (1..=10_000).contains(n) && s.bytes().all(|b| b.is_ascii_digit()));
    match last.trim().split_once('x') {
        Some((w, h)) => number(w).zip(number(h)).unwrap_or((0, 0)),
        None => (number(last.trim()).unwrap_or(0), 0),
    }
}

/// Links to headings leave out punctuation that has a meaning in links.
fn same_heading(a: &str, b: &str) -> bool {
    let words = |s: &str| s.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).map(str::to_lowercase).collect::<Vec<_>>();
    let (wa, wb) = (words(a), words(b));
    a.trim() == b.trim() || (!wa.is_empty() && wa == wb)
}

/// The text to show for an embedded note: all of it without its front matter,
/// the part below a heading (`Heading` or `Heading#Subheading`), or one block
/// (`^id`). `None` if there is no such part.
pub fn excerpt(text: &str, section: &str) -> Option<String> {
    let a = analyze(text);
    let lines: Vec<&str> = text.split('\n').collect();
    let part = if let Some(id) = section.rsplit('#').next().and_then(|s| s.trim().strip_prefix('^')) {
        block(&a.lines.iter().map(|l| (l.kind, l.list)).collect::<Vec<_>>(), &lines, id)?
    } else if section.trim().is_empty() {
        let first = a.lines.iter().position(|l| !matches!(l.kind, kind::FM | kind::FM_FENCE)).unwrap_or(lines.len());
        lines[first..].join("\n")
    } else {
        let mut rest = a.headings.iter();
        let mut at = None;
        for name in section.split('#').filter(|s| !s.trim().is_empty()) {
            at = Some(rest.find(|h| same_heading(&h.text, name))?);
        }
        let (at, next) = (at?, rest);
        let end = next.clone().find(|h| h.level <= at.level).map_or(lines.len(), |h| h.line as usize);
        lines[at.line as usize..end].join("\n")
    };
    let part = part.trim_matches('\n').trim_end();
    if part.len() <= MAX_EXCERPT {
        return Some(part.to_string());
    }
    let mut cut = MAX_EXCERPT;
    while !part.is_char_boundary(cut) {
        cut -= 1;
    }
    let cut = part[..cut].rfind('\n').unwrap_or(cut);
    Some(format!("{}\n\n…", part[..cut].trim_end()))
}

/// The block marked with ` ^id` at its end or with `^id` on a line below it.
fn block(kinds: &[(u8, u8)], lines: &[&str], id: &str) -> Option<String> {
    let mark = format!("^{}", id.trim());
    let at = lines.iter().position(|l| {
        l.trim_end().strip_suffix(mark.as_str()).is_some_and(|before| before.is_empty() || before.ends_with(char::is_whitespace))
    })?;
    let blank = |l: usize| lines[l].trim().is_empty();
    let own_line = lines[at].trim() == mark;
    if !own_line && !matches!(kinds[at].1, list::NONE | list::CONT) {
        // A list item and what is nested in it.
        let depth = |l: &str| l.len() - l.trim_start().len();
        let d = depth(lines[at]);
        let end = (at + 1..lines.len()).find(|&l| blank(l) || depth(lines[l]) <= d).unwrap_or(lines.len());
        let first = lines[at].trim_end().strip_suffix(mark.as_str())?.trim();
        let nested = lines[at + 1..end].iter().map(|l| l.get(d..).unwrap_or(l));
        return Some(std::iter::once(first).chain(nested).collect::<Vec<_>>().join("\n"));
    }
    let last = if own_line { (0..at).rev().find(|&l| !blank(l))? } else { at };
    let first = (0..=last).rev().take_while(|&l| !blank(l) && (l == last || kinds[l].0 != kind::HEADING)).last()?;
    let part = lines[first..=last].join("\n");
    Some(if own_line { part } else { part.trim_end().strip_suffix(mark.as_str())?.trim_end().to_string() })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::md::flag;

    #[test]
    fn sizes() {
        assert_eq!(size("![[a.png]]"), (0, 0));
        assert_eq!(size("![[a.png|300]]"), (300, 0));
        assert_eq!(size("![[a.png|alt|300x200]]"), (300, 200));
        assert_eq!(size("![[a.png|alt]]"), (0, 0));
        assert_eq!(size("![alt|120](a.png)"), (120, 0));
        assert_eq!(size("![|120x80](a.png)"), (120, 80));
        assert_eq!(size("![2024](a.png)"), (0, 0));
        assert_eq!(size("![[300]]"), (0, 0));
        assert_eq!(size("![[a.png|0]]"), (0, 0));
        assert_eq!(size("![[a.png|+5]]"), (0, 0));
    }

    #[test]
    fn finds_embeds() {
        let a = analyze("é ![[a.png]] x\n![b](b.png) ![[c.png|50]]\n> ![[d.png]]\n- ![[e.png]]\n- [ ] t ![[f.png]]\n![w](https://x.org/a.png)\n`![[no.png]]`\n[[link]]\n[![g](g.png)](https://x.org)\n\n| ![[t.png]] |\n|---|\n");
        let got: Vec<_> = a.embeds.iter().map(|e| (e.line, e.start, e.end, e.target.as_str())).collect();
        assert_eq!(
            got,
            [(0, 2, 12, "a.png"), (1, 0, 11, "b.png"), (1, 12, 25, "c.png"), (2, 2, 12, "d.png"), (3, 2, 12, "e.png"), (4, 8, 18, "f.png"), (8, 1, 12, "g.png")]
        );
        let flags = |l: usize| (a.lines[l].flags & flag::EMBED != 0, a.lines[l].flags & flag::EMBED_ONLY != 0);
        assert_eq!([0, 1, 2, 3, 4, 5, 6, 7, 8].map(flags), [(true, false), (true, true), (true, true), (true, true), (true, false), (false, false), (false, false), (false, false), (true, true)]);
    }

    const NOTE: &str = "---\na: 1\n---\nintro\n\n# One\ntext one\nmore ^p1\n\n## Sub: *two*\nsub text\n\n- item ^i1\n\t- nested\n- other\n\n> quote\n> more\n\n^q1\n\n# Three\nend";

    #[test]
    fn excerpts() {
        let e = |s: &str| excerpt(NOTE, s);
        let some = |s: &str| Some(s.to_string());
        assert!(e("").unwrap().starts_with("intro\n\n# One"));
        assert_eq!(e("three"), some("# Three\nend"));
        assert!(e("One").unwrap().ends_with("^q1"));
        assert!(e("Sub two").unwrap().starts_with("## Sub: *two*\nsub text"));
        assert_eq!(e("One#Sub two"), e("Sub two"));
        assert_eq!(e("Three#Sub two"), None);
        assert_eq!(e("nope"), None);
        assert_eq!(e("^p1"), some("text one\nmore"));
        assert_eq!(e("^i1"), some("- item\n\t- nested"));
        assert_eq!(e("^q1"), some("> quote\n> more"));
        assert_eq!(e("^none"), None);
        assert_eq!(excerpt("", ""), some(""));
        let long = excerpt(&"é line of text\n".repeat(5000), "").unwrap();
        assert!(long.len() < MAX_EXCERPT + 10 && long.ends_with("text\n\n…"));
    }
}
