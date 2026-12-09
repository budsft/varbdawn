//! varbdawn — a lightweight, Obsidian-compatible markdown editor.

mod bridge;
mod config;
mod doc;
mod edit;
mod engine;
mod ipc;
mod link;
mod md;
mod startup;
mod table;
mod text;
mod vault;

use cxx_qt_lib::{QGuiApplication, QQmlApplicationEngine, QUrl};
use std::time::Instant;

const USAGE: &str = "\
varbdawn [OPTIONS] [FILE.md ...]

Options:
  --standalone       don't hand files to an already running instance
  --bench            print startup timing after the first frame, then exit
  --screenshot PATH  save the window to PATH after the first frame, then exit
  -h, --help         show this help
  -V, --version      show version
";

fn main() {
    let _ = bridge::app::START.set(Instant::now());

    let mut paths = Vec::new();
    let mut standalone = false;
    let mut bench = false;
    let mut shot = String::new();
    let mut selftest = false;
    let mut args = std::env::args().skip(1);
    while let Some(a) = args.next() {
        match a.as_str() {
            "--standalone" => standalone = true,
            "--show-chrome" => {}
            s if s.starts_with("--cursor=") || s.starts_with("--show=") => {}
            "--bench" => {
                bench = true;
                standalone = true;
            }
            "--screenshot" => {
                shot = args.next().unwrap_or_else(|| "varbdawn-shot.png".into());
                standalone = true;
            }
            "--selftest" => {
                selftest = true;
                standalone = true;
            }
            "-h" | "--help" => {
                print!("{USAGE}");
                return;
            }
            "-V" | "--version" => {
                println!("varbdawn {}", env!("CARGO_PKG_VERSION"));
                return;
            }
            s if s.starts_with('-') && s.len() > 1 && !std::path::Path::new(s).exists() => {
                eprintln!("varbdawn: unknown option {s}");
            }
            _ => paths.push(startup::normalize_arg(&a)),
        }
    }
    if paths.is_empty() {
        paths.push(String::new());
    }

    // Before any thread exists (set_var is only sound single-threaded).
    startup::prefer_nvidia_egl();

    if !standalone {
        if ipc::try_forward(&paths) {
            return;
        }
        ipc::bind();
    }
    *bridge::app::INITIAL.lock().unwrap() = paths;
    *bridge::app::FLAGS.lock().unwrap() = (bench, shot, selftest);

    bridge::ffi::app_prepare();
    let mut app = QGuiApplication::new();
    bridge::ffi::app_setup();
    let mut engine = QQmlApplicationEngine::new();
    if let Some(engine) = engine.as_mut() {
        engine.load(&QUrl::from("qrc:/qt/qml/Varbdawn/qml/Main.qml"));
    }
    if let Some(app) = app.as_mut() {
        app.exec();
    }
    if !standalone {
        ipc::cleanup();
    }
}
