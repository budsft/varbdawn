//! Loading and saving markdown files without changing anything the user
//! didn't edit: the BOM and CRLF line endings are kept, and saves are atomic
//! (temp file + rename) and keep the file's permissions.

use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};

#[derive(Clone, Debug, Default)]
pub struct FileState {
    pub path: PathBuf,
    pub bom: bool,
    pub crlf: bool,
    /// The file wasn't valid UTF-8; saving would alter it, so it's read-only.
    pub lossy: bool,
    /// Bytes last read from or written to disk.
    pub disk: Vec<u8>,
}

pub struct Loaded {
    pub state: FileState,
    /// Editor text, `\n` line endings, as UTF-16.
    pub text: Vec<u16>,
}

pub fn load(path: &Path) -> std::io::Result<Loaded> {
    // Write through symlinks to their target, like most editors.
    let path = fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
    let bytes = match fs::read(&path) {
        Ok(b) => b,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Vec::new(),
        Err(e) => return Err(e),
    };
    Ok(decode(path, bytes))
}

pub fn decode(path: PathBuf, bytes: Vec<u8>) -> Loaded {
    let bom = bytes.starts_with(&[0xEF, 0xBB, 0xBF]);
    let body = if bom { &bytes[3..] } else { &bytes[..] };
    let (s, lossy) = match std::str::from_utf8(body) {
        Ok(s) => (std::borrow::Cow::Borrowed(s), false),
        Err(_) => (String::from_utf8_lossy(body), true),
    };
    let crlf_count = s.matches("\r\n").count();
    let lf_count = s.bytes().filter(|&b| b == b'\n').count();
    // CRLF when most line endings are CRLF; lone CRs are kept as they are.
    let crlf = crlf_count > 0 && crlf_count * 2 >= lf_count;
    let text: Vec<u16> = if crlf_count > 0 { s.replace("\r\n", "\n").encode_utf16().collect() } else { s.encode_utf16().collect() };
    Loaded { state: FileState { path, bom, crlf, lossy, disk: bytes }, text }
}

/// File bytes for the editor text with the file's original conventions.
pub fn encode(state: &FileState, text: &[u16]) -> Vec<u8> {
    let s = String::from_utf16_lossy(text);
    let mut out = Vec::with_capacity(s.len() + 16);
    if state.bom {
        out.extend_from_slice(&[0xEF, 0xBB, 0xBF]);
    }
    if state.crlf {
        out.extend_from_slice(s.replace('\n', "\r\n").as_bytes());
    } else {
        out.extend_from_slice(s.as_bytes());
    }
    out
}

/// Write `bytes` to `path` atomically. Returns Ok(false) if the file already
/// held exactly these bytes (nothing written, mtime untouched).
pub fn write_atomic(path: &Path, bytes: &[u8], known_disk: &[u8]) -> std::io::Result<bool> {
    if bytes == known_disk && fs::read(path).is_ok_and(|b| b == bytes) {
        return Ok(false);
    }
    let dir = path.parent().filter(|p| !p.as_os_str().is_empty()).unwrap_or(Path::new("."));
    let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| "note.md".into());
    let tmp = dir.join(format!(".{name}.varbdawn-tmp"));
    let perms = fs::metadata(path).ok().map(|m| m.permissions());
    let result = (|| -> std::io::Result<()> {
        let mut f = fs::File::create(&tmp)?;
        f.write_all(bytes)?;
        f.sync_data()?;
        if let Some(p) = &perms {
            fs::set_permissions(&tmp, p.clone())?;
        }
        fs::rename(&tmp, path)
    })();
    match result {
        Ok(()) => Ok(true),
        Err(_) => {
            // No write access to the directory (or a different filesystem):
            // fall back to writing in place.
            let _ = fs::remove_file(&tmp);
            fs::write(path, bytes)?;
            Ok(true)
        }
    }
}

/// Default location for a new note, like Obsidian's "Untitled.md".
pub fn untitled_path(dir: &Path) -> PathBuf {
    let first = dir.join("Untitled.md");
    if !first.exists() {
        return first;
    }
    (1..)
        .map(|i| dir.join(format!("Untitled {i}.md")))
        .find(|p| !p.exists())
        .unwrap()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn roundtrip(bytes: &[u8]) {
        let l = decode(PathBuf::from("x.md"), bytes.to_vec());
        assert_eq!(encode(&l.state, &l.text), bytes, "roundtrip of {bytes:?}");
    }

    #[test]
    fn roundtrips_exact_bytes() {
        roundtrip(b"# Title\n\nbody\n");
        roundtrip(b"no final newline");
        roundtrip(b"crlf\r\nfile\r\n");
        roundtrip(b"\xEF\xBB\xBFbom file\n");
        roundtrip(b"\xEF\xBB\xBFbom\r\ncrlf\r\n");
        roundtrip("unicode \u{1F600} – ñ\n".as_bytes());
        roundtrip(b"");
    }

    #[test]
    fn crlf_text_uses_lf() {
        let l = decode(PathBuf::from("x.md"), b"a\r\nb".to_vec());
        assert_eq!(String::from_utf16(&l.text).unwrap(), "a\nb");
        assert!(l.state.crlf);
    }

    #[test]
    fn invalid_utf8_is_lossy() {
        let l = decode(PathBuf::from("x.md"), vec![b'a', 0xFF, b'b']);
        assert!(l.state.lossy);
    }

    #[test]
    fn atomic_write_keeps_permissions() {
        use std::os::unix::fs::PermissionsExt;
        let dir = std::env::temp_dir().join(format!("varbdawn-test-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let p = dir.join("n.md");
        fs::write(&p, b"old").unwrap();
        fs::set_permissions(&p, fs::Permissions::from_mode(0o600)).unwrap();
        assert!(write_atomic(&p, b"new", b"old").unwrap());
        assert_eq!(fs::read(&p).unwrap(), b"new");
        assert_eq!(fs::metadata(&p).unwrap().permissions().mode() & 0o777, 0o600);
        assert!(!write_atomic(&p, b"new", b"new").unwrap());
        fs::remove_dir_all(&dir).unwrap();
    }
}
