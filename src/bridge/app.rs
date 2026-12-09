//! `App` QML singleton: the files to open at startup, window requests from
//! other launches (single instance), and small process-wide helpers.

#[cxx_qt::bridge]
pub mod qobject {
    unsafe extern "C++" {
        include!("cxx-qt-lib/qstring.h");
        type QString = cxx_qt_lib::QString;
        include!("cxx-qt-lib/qstringlist.h");
        type QStringList = cxx_qt_lib::QStringList;
    }

    #[auto_cxx_name]
    extern "RustQt" {
        #[qobject]
        #[qml_element]
        #[qml_singleton]
        /// --bench: print startup timing after the first frame, then quit.
        #[qproperty(bool, bench)]
        /// --screenshot PATH: save the first window after it renders, then quit.
        #[qproperty(QString, screenshot)]
        /// --selftest: run qml/SelfTest.qml against the first window, then quit.
        #[qproperty(bool, selftest)]
        type App = super::AppRust;

        /// Paths given on the command line ("" = one empty window).
        #[qinvokable]
        fn initial_paths(self: &App) -> QStringList;

        /// Milliseconds since the process started.
        #[qinvokable]
        fn elapsed_ms(self: &App) -> f64;

        /// Print a line to stdout (bench output).
        #[qinvokable]
        fn log(self: &App, line: &QString);

        /// For --selftest: create a folder and those above it.
        #[qinvokable]
        fn make_folder(self: &App, path: &QString) -> bool;

        /// Open `path` in a new window ("" = empty note).
        #[qinvokable]
        fn request_open(self: Pin<&mut App>, path: &QString);

        /// Show the file selected in the file manager (Dolphin).
        #[qinvokable]
        fn show_in_folder(self: &App, path: &QString);

        /// Another launch asked for a window (single instance).
        #[qsignal]
        fn open_requested(self: Pin<&mut App>, path: QString);
    }

    impl cxx_qt::Threading for App {}
    impl cxx_qt::Initialize for App {}
}

use core::pin::Pin;
use cxx_qt::Threading;
use cxx_qt_lib::{QString, QStringList};
use std::sync::{Mutex, OnceLock};
use std::time::Instant;

pub static START: OnceLock<Instant> = OnceLock::new();
pub static INITIAL: Mutex<Vec<String>> = Mutex::new(Vec::new());
pub static FLAGS: Mutex<(bool, String, bool)> = Mutex::new((false, String::new(), false));

pub struct AppRust {
    bench: bool,
    screenshot: QString,
    selftest: bool,
}

impl Default for AppRust {
    fn default() -> Self {
        let f = FLAGS.lock().unwrap();
        Self { bench: f.0, screenshot: QString::from(f.1.as_str()), selftest: f.2 }
    }
}

impl cxx_qt::Initialize for qobject::App {
    fn initialize(self: Pin<&mut Self>) {
        let thread = self.qt_thread();
        crate::ipc::serve(move |path| {
            let _ = thread.queue(move |app| app.open_requested(QString::from(path.as_str())));
        });
    }
}

impl qobject::App {
    fn initial_paths(&self) -> QStringList {
        let mut l = QStringList::default();
        for p in INITIAL.lock().unwrap().iter() {
            l.append(QString::from(p.as_str()));
        }
        l
    }

    fn elapsed_ms(&self) -> f64 {
        START.get().map(|s| s.elapsed().as_secs_f64() * 1000.0).unwrap_or(0.0)
    }

    fn log(&self, line: &QString) {
        println!("{line}");
    }

    fn make_folder(&self, path: &QString) -> bool {
        std::fs::create_dir_all(path.to_string()).is_ok()
    }

    fn request_open(self: Pin<&mut Self>, path: &QString) {
        self.open_requested(path.clone());
    }

    fn show_in_folder(&self, path: &QString) {
        let p = path.to_string();
        let url = format!("file://{}", p);
        // org.freedesktop.FileManager1.ShowItems selects the file in Dolphin;
        // fall back to opening the folder.
        let ok = std::process::Command::new("dbus-send")
            .args([
                "--session",
                "--dest=org.freedesktop.FileManager1",
                "--type=method_call",
                "/org/freedesktop/FileManager1",
                "org.freedesktop.FileManager1.ShowItems",
                &format!("array:string:{url}"),
                "string:",
            ])
            .status()
            .is_ok_and(|s| s.success());
        if !ok {
            if let Some(dir) = std::path::Path::new(&p).parent() {
                let _ = std::process::Command::new("xdg-open").arg(dir).spawn();
            }
        }
    }
}
