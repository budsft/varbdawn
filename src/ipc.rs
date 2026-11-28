//! Single instance: a second `varbdawn file.md` hands its paths to the
//! running process over a unix socket, which opens them as new windows. Each
//! extra window then costs a few MB instead of a whole Qt process.

use std::io::{Read, Write};
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::PathBuf;
use std::sync::Mutex;
use std::time::Duration;

static LISTENER: Mutex<Option<UnixListener>> = Mutex::new(None);

pub fn socket_path() -> PathBuf {
    match std::env::var_os("XDG_RUNTIME_DIR") {
        Some(d) => PathBuf::from(d).join("varbdawn.sock"),
        None => std::env::temp_dir().join(format!("varbdawn-{}.sock", unsafe_uid())),
    }
}

fn unsafe_uid() -> u32 {
    use std::os::unix::fs::MetadataExt;
    std::fs::metadata("/proc/self").map(|m| m.uid()).unwrap_or(0)
}

/// Send `paths` ("" = new empty window) to a running instance. True if it
/// acknowledged them.
pub fn try_forward(paths: &[String]) -> bool {
    let Ok(mut s) = UnixStream::connect(socket_path()) else { return false };
    let _ = s.set_read_timeout(Some(Duration::from_secs(2)));
    let mut msg = Vec::new();
    for p in paths {
        msg.extend_from_slice(p.as_bytes());
        msg.push(0);
    }
    if s.write_all(&msg).is_err() || s.shutdown(std::net::Shutdown::Write).is_err() {
        return false;
    }
    let mut ack = [0u8; 1];
    matches!(s.read(&mut ack), Ok(1))
}

/// Become the instance: bind the socket (replacing a stale one).
pub fn bind() {
    let p = socket_path();
    let l = match UnixListener::bind(&p) {
        Ok(l) => l,
        Err(_) => {
            // Nobody answered try_forward, so the socket is stale.
            let _ = std::fs::remove_file(&p);
            match UnixListener::bind(&p) {
                Ok(l) => l,
                Err(_) => return,
            }
        }
    };
    *LISTENER.lock().unwrap() = Some(l);
}

/// Serve forwarded paths on a thread, calling `open` for each.
pub fn serve(open: impl Fn(String) + Send + 'static) {
    let Some(l) = LISTENER.lock().unwrap().take() else { return };
    std::thread::Builder::new()
        .name("ipc".into())
        .spawn(move || {
            for mut s in l.incoming().flatten() {
                let _ = s.set_read_timeout(Some(Duration::from_secs(2)));
                let mut buf = Vec::new();
                if s.read_to_end(&mut buf).is_err() {
                    continue;
                }
                // Every path is 0-terminated; "" asks for an empty window.
                if let Some(body) = buf.strip_suffix(&[0]) {
                    for p in body.split(|&b| b == 0) {
                        open(String::from_utf8_lossy(p).into_owned());
                    }
                }
                let _ = s.write_all(&[1]);
            }
        })
        .ok();
}

pub fn cleanup() {
    let _ = std::fs::remove_file(socket_path());
}
