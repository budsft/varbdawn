//! Obsidian vault awareness: find the vault root (the nearest ancestor with a
//! `.obsidian/` folder) and resolve `[[wikilinks]]` / `![[embeds]]` the way
//! Obsidian does: same folder, then the attachment folder, then anywhere in
//! the vault by file name.

use std::path::{Path, PathBuf};

pub fn vault_root(file: &Path) -> Option<PathBuf> {
    file.ancestors().skip(1).find(|d| d.join(".obsidian").is_dir()).map(Path::to_path_buf)
}

/// `attachmentFolderPath` from `.obsidian/app.json` (no JSON dependency: the
/// value is a plain string).
fn attachment_folder(root: &Path, note_dir: &Path) -> Option<PathBuf> {
    let s = std::fs::read_to_string(root.join(".obsidian/app.json")).ok()?;
    let key = s.find("\"attachmentFolderPath\"")?;
    let rest = &s[key + 22..];
    let q1 = rest.find('"')?;
    let rest = &rest[q1 + 1..];
    let q2 = rest.find('"')?;
    let v = &rest[..q2];
    if v.is_empty() || v == "/" {
        return Some(root.to_path_buf());
    }
    if let Some(rel) = v.strip_prefix("./") {
        return Some(note_dir.join(rel));
    }
    Some(root.join(v))
}

/// Strip `#heading`, `^block` and `|alias` parts from a link target.
pub fn clean_target(target: &str) -> &str {
    let t = target.split('|').next().unwrap_or(target);
    let t = t.split('#').next().unwrap_or(t);
    t.split('^').next().unwrap_or(t).trim()
}

fn with_md(name: &str) -> String {
    if Path::new(name).extension().is_some() {
        name.to_string()
    } else {
        format!("{name}.md")
    }
}

/// Resolve a wikilink / embed target relative to `note`.
pub fn resolve(note: &Path, target: &str) -> Option<PathBuf> {
    let t = clean_target(target);
    if t.is_empty() {
        return Some(note.to_path_buf());
    }
    let name = with_md(t);
    let dir = note.parent()?;
    let root = vault_root(note);
    // 1. Relative to the note (also handles `folder/note` paths).
    let p = dir.join(&name);
    if p.exists() {
        return Some(p);
    }
    if let Some(root) = &root {
        // 2. Relative to the vault root.
        let p = root.join(&name);
        if p.exists() {
            return Some(p);
        }
        // 3. The attachment folder.
        if let Some(att) = attachment_folder(root, dir) {
            let p = att.join(&name);
            if p.exists() {
                return Some(p);
            }
        }
        // 4. Anywhere in the vault by file name (bounded walk).
        let base = Path::new(&name).file_name()?.to_os_string();
        let mut stack = vec![root.clone()];
        let mut seen = 0usize;
        while let Some(d) = stack.pop() {
            let Ok(rd) = std::fs::read_dir(&d) else { continue };
            for e in rd.flatten() {
                seen += 1;
                if seen > 50_000 {
                    return None;
                }
                let fname = e.file_name();
                if fname.to_string_lossy().starts_with('.') {
                    continue;
                }
                let Ok(ft) = e.file_type() else { continue };
                if ft.is_dir() {
                    stack.push(e.path());
                } else if fname.eq_ignore_ascii_case(&base) {
                    return Some(e.path());
                }
            }
        }
    }
    None
}

/// Resolve a markdown link destination (`[x](dest)`): URLs pass through,
/// relative paths resolve against the note's folder (percent-decoded).
pub fn resolve_dest(note: Option<&Path>, dest: &str) -> String {
    if dest.contains("://") || dest.starts_with("mailto:") {
        return dest.to_string();
    }
    let decoded = percent_decode(dest.split('#').next().unwrap_or(dest));
    let p = Path::new(&decoded);
    let full = if p.is_absolute() {
        p.to_path_buf()
    } else if let Some(dir) = note.and_then(Path::parent) {
        dir.join(p)
    } else {
        p.to_path_buf()
    };
    if full.exists() {
        return full.to_string_lossy().into_owned();
    }
    // Obsidian also resolves markdown links by vault-wide name.
    note.and_then(|n| resolve(n, &decoded)).map(|p| p.to_string_lossy().into_owned()).unwrap_or_default()
}

pub fn percent_decode(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%' && i + 2 < b.len() {
            if let Some(v) = std::str::from_utf8(&b[i + 1..i + 3]).ok().and_then(|h| u8::from_str_radix(h, 16).ok()) {
                out.push(v);
                i += 3;
                continue;
            }
        }
        out.push(b[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn resolves_like_obsidian() {
        let root = std::env::temp_dir().join(format!("varbdawn-vault-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(root.join(".obsidian")).unwrap();
        fs::create_dir_all(root.join("notes/deep")).unwrap();
        fs::create_dir_all(root.join("assets")).unwrap();
        fs::write(root.join(".obsidian/app.json"), r#"{"attachmentFolderPath": "assets"}"#).unwrap();
        fs::write(root.join("notes/a.md"), "").unwrap();
        fs::write(root.join("notes/deep/Target Note.md"), "").unwrap();
        fs::write(root.join("assets/pic.png"), "").unwrap();
        let note = root.join("notes/a.md");
        assert_eq!(vault_root(&note).unwrap(), root);
        assert_eq!(resolve(&note, "Target Note#Heading|alias").unwrap(), root.join("notes/deep/Target Note.md"));
        assert_eq!(resolve(&note, "pic.png").unwrap(), root.join("assets/pic.png"));
        assert!(resolve(&note, "missing").is_none());
        assert_eq!(resolve_dest(Some(&note), "deep/Target%20Note.md"), root.join("notes/deep/Target Note.md").to_string_lossy());
        assert_eq!(resolve_dest(Some(&note), "https://x.org/a"), "https://x.org/a");
        fs::remove_dir_all(&root).unwrap();
    }
}
