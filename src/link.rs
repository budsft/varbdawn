//! Taking links apart and putting them back together, for the link editor:
//! `[text](address "title")`, `[[note|text]]`, `<https://…>` and bare URLs.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Form {
    Inline,
    Wiki,
    /// `<https://…>`
    Auto,
    /// `https://…`
    Bare,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Parts {
    pub form: Form,
    pub embed: bool,
    pub text: String,
    pub target: String,
    /// ` "title"` as written, kept when the link is edited.
    title: String,
    /// `\|` instead of `|` (a wikilink in a table).
    escaped_bar: bool,
}

/// Byte offset of the `]` that closes the `[` at the start of `s`.
fn closing_bracket(s: &str) -> Option<usize> {
    let b = s.as_bytes();
    let (mut depth, mut i, mut code) = (0usize, 0usize, false);
    while i < b.len() {
        match b[i] {
            b'\\' if !code => i += 1,
            b'`' => code = !code,
            b'[' if !code => depth += 1,
            b']' if !code => {
                depth -= 1;
                if depth == 0 {
                    return Some(i);
                }
            }
            _ => {}
        }
        i += 1;
    }
    None
}

/// `None` for reference links (`[text][ref]`) and anything else whose address
/// isn't part of the link itself.
pub fn parse(src: &str) -> Option<Parts> {
    let embed = src.starts_with("![");
    let body = if embed { &src[1..] } else { src };
    let new = |form, text: &str, target: &str, title: &str, escaped_bar| Parts { form, embed, text: text.into(), target: target.into(), title: title.into(), escaped_bar };
    if let Some(inner) = body.strip_prefix("[[").and_then(|b| b.strip_suffix("]]")) {
        return Some(match inner.split_once('|') {
            Some((t, alias)) => new(Form::Wiki, alias, t.strip_suffix('\\').unwrap_or(t), "", t.ends_with('\\')),
            None => new(Form::Wiki, inner, inner, "", false),
        });
    }
    if let Some(url) = src.strip_prefix('<').and_then(|b| b.strip_suffix('>')) {
        return Some(new(Form::Auto, url, url, "", false));
    }
    if body.starts_with('[') {
        let close = closing_bracket(body)?;
        let dest = body[close + 1..].strip_prefix('(')?.strip_suffix(')')?.trim();
        let (target, title) = match dest.strip_prefix('<').and_then(|d| d.split_once('>')) {
            Some(x) => x,
            None => dest.split_at(dest.find(char::is_whitespace).unwrap_or(dest.len())),
        };
        return Some(new(Form::Inline, &body[1..close], target, title.trim(), false));
    }
    (src.starts_with("http://") || src.starts_with("https://")).then(|| new(Form::Bare, src, src, "", false))
}

fn has_scheme(t: &str) -> bool {
    t.split_once(':').is_some_and(|(s, rest)| {
        s.len() > 1 && s.starts_with(|c: char| c.is_ascii_alphabetic()) && s.bytes().all(|c| c.is_ascii_alphanumeric() || b"+.-".contains(&c))
            // `localhost:3000` and `example.com:80` are hosts with a port.
            && !rest.starts_with(|c: char| c.is_ascii_digit()) | matches!(s, "tel" | "sms")
    })
}

/// The URL to open for an address that isn't a file: as it is when it has a
/// scheme, with `https://` added when it looks like `example.com/page`.
pub fn web_address(target: &str) -> Option<String> {
    let t = target.trim();
    if t.is_empty() || t.contains(char::is_whitespace) {
        return None;
    }
    if has_scheme(t) {
        return Some(t.to_string());
    }
    let host_port = t.split(['/', '?', '#']).next().unwrap_or("");
    let host = host_port.split(':').next().unwrap_or("");
    if host == "localhost" || host.parse::<std::net::Ipv4Addr>().is_ok() {
        return Some(format!("http://{t}"));
    }
    if host_port.contains('@') && host_port == t {
        return Some(format!("mailto:{t}"));
    }
    let (name, tld) = host.rsplit_once('.')?;
    // `todo.md` or `photo.png` is a file that doesn't exist, not a site.
    const FILES: &[&str] = &[
        "md", "markdown", "txt", "pdf", "png", "jpg", "jpeg", "gif", "svg", "webp", "bmp", "avif", "html", "htm", "csv", "json", "canvas", "base", "mp3",
        "mp4", "wav", "ogg", "webm", "mkv", "zip", "doc", "docx", "odt", "xlsx", "rs", "py", "js", "sh", "toml", "yaml", "yml",
    ];
    let is_file = host == t && FILES.contains(&tld.to_ascii_lowercase().as_str());
    let ok = !name.is_empty() && !name.starts_with('.') && tld.len() >= 2 && tld.bytes().all(|c| c.is_ascii_alphabetic()) && !is_file;
    ok.then(|| format!("https://{t}"))
}

fn balanced(s: &str, open: char, close: char) -> bool {
    let mut depth = 0i32;
    for c in s.chars() {
        depth += i32::from(c == open) - i32::from(c == close);
        if depth < 0 {
            return false;
        }
    }
    depth == 0
}

fn inline(embed: bool, text: &str, target: &str, title: &str) -> String {
    let mut dest = target.replace(' ', "%20").replace('<', "%3C").replace('>', "%3E");
    if !balanced(&dest, '(', ')') {
        dest = dest.replace('(', "%28").replace(')', "%29");
    }
    let mut text = if text.is_empty() && !embed { target.to_string() } else { text.to_string() };
    // `close` is past the end when an unpaired bracket swallows the rest.
    if closing_bracket(&format!("[{text}]")) != Some(text.len() + 1) {
        text = text.replace('[', "\\[").replace(']', "\\]");
    }
    let (bang, gap) = (if embed { "!" } else { "" }, if title.is_empty() { "" } else { " " });
    format!("{bang}[{text}]({dest}{gap}{title})")
}

fn one_line(s: &str) -> String {
    s.split(['\n', '\r']).map(str::trim).filter(|l| !l.is_empty()).collect::<Vec<_>>().join(" ")
}

/// A new link from what was typed into the editor.
pub fn create(text: &str, target: &str) -> String {
    inline(false, &one_line(text), &one_line(target), "")
}

/// The link with another text and address, in the same form if it fits.
pub fn rebuild(old: &Parts, text: &str, target: &str) -> String {
    let (text, target) = (one_line(text), one_line(target));
    let url = target.contains("://");
    let same_text = text.is_empty() || text == target || text == old.target;
    match old.form {
        Form::Wiki if !url => {
            let target = target.replace(['[', ']', '|'], "");
            let bang = if old.embed { "!" } else { "" };
            if same_text {
                format!("{bang}[[{target}]]")
            } else {
                let bar = if old.escaped_bar { "\\|" } else { "|" };
                format!("{bang}[[{target}{bar}{}]]", text.replace("]]", ""))
            }
        }
        Form::Auto if url && same_text => format!("<{target}>"),
        Form::Bare if url && same_text => target,
        Form::Auto | Form::Bare if same_text => inline(false, &target, &target, ""),
        _ => inline(old.embed, &text, &target, &old.title),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn edit(src: &str, text: &str, target: &str) -> String {
        rebuild(&parse(src).unwrap(), text, target)
    }

    #[test]
    fn takes_links_apart() {
        let p = |s: &str| parse(s).map(|p| (p.text, p.target));
        let some = |a: &str, b: &str| Some((a.to_string(), b.to_string()));
        assert_eq!(p("[a](https://x.org)"), some("a", "https://x.org"));
        assert_eq!(p("[a [b] `]`](x.md \"T\")"), some("a [b] `]`", "x.md"));
        assert_eq!(p("[w](https://en.wikipedia.org/wiki/A_(b))"), some("w", "https://en.wikipedia.org/wiki/A_(b)"));
        assert_eq!(p("[a](<my file.md>)"), some("a", "my file.md"));
        assert_eq!(p("![alt](p.png)"), some("alt", "p.png"));
        assert_eq!(p("[[Note]]"), some("Note", "Note"));
        assert_eq!(p("[[Note#H|alias]]"), some("alias", "Note#H"));
        assert_eq!(p("<https://x.org>"), some("https://x.org", "https://x.org"));
        assert_eq!(p("[a][ref]"), None);
        assert_eq!(p("[a]"), None);
    }

    #[test]
    fn puts_links_together() {
        assert_eq!(edit("[a](https://x.org \"T\")", "b", "https://y.org"), "[b](https://y.org \"T\")");
        assert_eq!(edit("[a](x)", "b]", "y z"), "[b\\]](y%20z)");
        assert_eq!(edit("[a](x)", "", "https://y.org/a_(b)"), "[https://y.org/a_(b)](https://y.org/a_(b))");
        assert_eq!(edit("[a](x)", "a", "y)"), "[a](y%29)");
        assert_eq!(edit("![](p.png)", "", "q.png"), "![](q.png)");
        assert_eq!(edit("[[Note]]", "Note", "Other"), "[[Other]]");
        assert_eq!(edit("[[Note]]", "text", "Note"), "[[Note|text]]");
        assert_eq!(edit("[[Note\\|a]]", "b", "Note"), "[[Note\\|b]]");
        assert_eq!(edit("[[Note]]", "site", "https://x.org"), "[site](https://x.org)");
        assert_eq!(edit("https://x.org", "https://x.org", "https://y.org"), "https://y.org");
        assert_eq!(edit("https://x.org", "site", "https://x.org"), "[site](https://x.org)");
        assert_eq!(create("two\nlines", " https://x.org\n"), "[two lines](https://x.org)");
        // What comes out parses back to the same link.
        for (t, d) in [("a", "b.md"), ("x ] y", "https://x.org/(("), ("[b]", "c d")] {
            let p = parse(&create(t, d)).unwrap();
            assert_eq!(p.target, d.replace(' ', "%20").replace('(', if d.contains("((") { "%28" } else { "(" }));
        }
    }

    #[test]
    fn web_addresses() {
        let w = |s: &str| web_address(s).unwrap_or_default();
        assert_eq!(w("example.com/a"), "https://example.com/a");
        assert_eq!(w("www.example.co.uk"), "https://www.example.co.uk");
        assert_eq!(w("https://x.org"), "https://x.org");
        assert_eq!(w("mailto:a@b.c"), "mailto:a@b.c");
        assert_eq!(w("me@example.com"), "mailto:me@example.com");
        assert_eq!(w("localhost:3000/x"), "http://localhost:3000/x");
        assert_eq!(w("example.com:8080"), "https://example.com:8080");
        for not in ["todo.md", "photo.png", "folder/note", "#heading", "", "two words.com", "../up.md", "v1.2"] {
            assert_eq!(w(not), "", "{not}");
        }
    }
}
