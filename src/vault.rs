//! Obsidian vault awareness: find the vault root (the nearest ancestor with a
//! `.obsidian/` folder) and resolve `[[wikilinks]]` / `![[embeds]]` the way
//! Obsidian does: same folder, then the attachment folder, then anywhere in
//! the vault by file name.

use std::ffi::OsStr;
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

/// `name` relative to the note, the vault root or the attachment folder.
fn near(note: &Path, root: Option<&Path>, name: &str) -> Option<PathBuf> {
    let dir = note.parent()?;
    // Also handles `folder/note` paths.
    let p = dir.join(name);
    if p.exists() {
        return Some(p);
    }
    let root = root?;
    let p = root.join(name);
    if p.exists() {
        return Some(p);
    }
    Some(attachment_folder(root, dir)?.join(name)).filter(|p| p.exists())
}

/// Look for files anywhere in the vault by name, all in one (bounded) walk.
fn search(root: &Path, names: &[String]) -> Vec<Option<PathBuf>> {
    let bases: Vec<_> = names.iter().map(|n| Path::new(n).file_name().map(OsStr::to_os_string)).collect();
    let mut found = vec![None; names.len()];
    let mut missing = bases.iter().flatten().count();
    let mut stack = vec![root.to_path_buf()];
    let mut seen = 0usize;
    while let Some(d) = stack.pop().filter(|_| missing > 0) {
        let Ok(rd) = std::fs::read_dir(&d) else { continue };
        for e in rd.flatten() {
            seen += 1;
            if seen > 50_000 {
                return found;
            }
            let fname = e.file_name();
            if fname.to_string_lossy().starts_with('.') {
                continue;
            }
            let Ok(ft) = e.file_type() else { continue };
            if ft.is_dir() {
                stack.push(e.path());
                continue;
            }
            for (base, slot) in bases.iter().zip(&mut found) {
                if slot.is_none() && base.as_ref().is_some_and(|b| fname.eq_ignore_ascii_case(b)) {
                    *slot = Some(e.path());
                    missing -= 1;
                }
            }
        }
    }
    found
}

/// Resolve a wikilink / embed target relative to `note`.
pub fn resolve(note: &Path, target: &str) -> Option<PathBuf> {
    let t = clean_target(target);
    if t.is_empty() {
        return Some(note.to_path_buf());
    }
    let name = with_md(t);
    let root = vault_root(note);
    near(note, root.as_deref(), &name).or_else(|| search(root.as_deref()?, &[name]).pop()?)
}

/// Resolve the targets of embeds, given with whether they are `![[wiki]]`
/// ones. Finds the same files as [`resolve`] and [`resolve_dest`], but walks
/// the vault at most once.
pub fn resolve_embeds(note: Option<&Path>, targets: &[(&str, bool)]) -> Vec<Option<PathBuf>> {
    let root = note.and_then(vault_root);
    let mut out = vec![None; targets.len()];
    let (mut names, mut slots) = (Vec::new(), Vec::new());
    for (i, &(target, wiki)) in targets.iter().enumerate() {
        let decoded = if wiki { target.to_string() } else { percent_decode(target.split('#').next().unwrap_or(target)) };
        if !wiki {
            let p = note.and_then(Path::parent).map_or_else(|| PathBuf::from(&decoded), |d| d.join(&decoded));
            if !decoded.is_empty() && p.is_absolute() && p.exists() {
                out[i] = Some(p);
                continue;
            }
        }
        let Some(note) = note else { continue };
        let t = clean_target(&decoded);
        if t.is_empty() {
            out[i] = Some(note.to_path_buf());
            continue;
        }
        let name = with_md(t);
        out[i] = near(note, root.as_deref(), &name);
        if out[i].is_none() {
            names.push(name);
            slots.push(i);
        }
    }
    if let Some(root) = root.filter(|_| !names.is_empty()) {
        for (i, p) in slots.into_iter().zip(search(&root, &names)) {
            out[i] = p;
        }
    }
    out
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
        fs::write(root.join("notes/deep/Photo 1.JPG"), "").unwrap();
        let embeds = [("pic.png", true), ("photo 1.jpg", true), ("../assets/pic.png", false), ("Photo%201.JPG", false), ("gone.png", true), ("#Here", true), ("Target Note#H", true)];
        let found = resolve_embeds(Some(&note), &embeds);
        assert_eq!(found[0].as_deref(), Some(root.join("assets/pic.png").as_path()));
        assert_eq!(found[1].as_deref(), Some(root.join("notes/deep/Photo 1.JPG").as_path()));
        assert_eq!(found[2].as_deref(), Some(root.join("notes/../assets/pic.png").as_path()));
        assert_eq!(found[3], found[1]);
        assert_eq!(found[4], None);
        assert_eq!(found[5].as_deref(), Some(note.as_path()));
        assert_eq!(found[6].as_deref(), Some(root.join("notes/deep/Target Note.md").as_path()));
        // A note without a file has only absolute paths.
        let abs = root.join("assets/pic.png").to_string_lossy().into_owned();
        assert_eq!(resolve_embeds(None, &[(&abs, false), ("pic.png", true), ("pic.png", false)]), [Some(root.join("assets/pic.png")), None, None]);
        fs::remove_dir_all(&root).unwrap();
    }
}
