//! Things that must happen before Qt starts.

/// On NVIDIA-only systems, tell libglvnd to load only NVIDIA's EGL vendor.
/// That skips Mesa/LLVM (about 80 MB and 20–35 ms). Same as vaimage; set
/// `VARBDAWN_KEEP_EGL_VENDORS=1` to turn it off. Must run before any thread
/// exists (`set_var` is only sound single-threaded).
pub fn prefer_nvidia_egl() {
    use std::env::var_os;
    if var_os("__EGL_VENDOR_LIBRARY_FILENAMES").is_some()
        || var_os("__EGL_VENDOR_LIBRARY_DIRS").is_some()
        || var_os("VARBDAWN_KEEP_EGL_VENDORS").is_some()
    {
        return;
    }
    let Ok(nodes) = std::fs::read_dir("/sys/class/drm") else { return };
    let mut drivers = nodes
        .flatten()
        .filter(|e| e.file_name().to_string_lossy().starts_with("renderD"))
        .map(|e| std::fs::read_link(e.path().join("device/driver")).ok().and_then(|p| p.file_name().map(|n| n.to_owned())));
    let mut any = false;
    if !drivers.all(|d| {
        any = true;
        d.is_some_and(|n| n == "nvidia")
    }) || !any
    {
        return;
    }
    let vendor = ["/etc/glvnd/egl_vendor.d", "/usr/share/glvnd/egl_vendor.d"].iter().find_map(|dir| {
        std::fs::read_dir(dir).ok()?.flatten().map(|e| e.path()).find(|p| {
            p.extension().is_some_and(|x| x == "json") && std::fs::read_to_string(p).is_ok_and(|s| s.contains("libEGL_nvidia"))
        })
    });
    if let Some(v) = vendor {
        // SAFETY: called first thing in main(), before any other thread starts.
        std::env::set_var("__EGL_VENDOR_LIBRARY_FILENAMES", v);
    }
}

/// `file:///a%20b.md` or a relative path → absolute path.
pub fn normalize_arg(a: &str) -> String {
    let p = match a.strip_prefix("file://") {
        Some(rest) => crate::vault::percent_decode(rest),
        None => a.to_string(),
    };
    let path = std::path::Path::new(&p);
    if path.is_absolute() {
        p
    } else {
        std::env::current_dir().map(|d| d.join(path).to_string_lossy().into_owned()).unwrap_or(p)
    }
}
