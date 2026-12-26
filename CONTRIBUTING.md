# Contributing

## Bug reports

Please include the output of `varbdawn --version`, your distro, desktop (Wayland or X11) and Qt version, and the log from running
with `QT_FORCE_STDERR_LOGGING=1 varbdawn --standalone note.md`. If certain markdown triggers the problem, paste the smallest piece that does,
without anything private from your notes.

## Pull requests

CI runs these in an Arch container on every pull request. Run them locally first:

```sh
shellcheck packaging/*.sh packaging/*/*.sh tools/*/*.sh
cargo clippy --locked --release --all-targets -- -D warnings
cargo test --locked --release     # parser, undo, editing helpers, file round-trips, vault links
```

CI doesn't run the self-test, which drives the real window, so please run it too if you change the editor or the QML:

```sh
cargo build --release
XDG_CONFIG_HOME=$(mktemp -d) QT_QPA_PLATFORM=offscreen QT_FORCE_STDERR_LOGGING=1 ./target/release/varbdawn --selftest
```

It covers edits, clicks, zoom, the panes, tables and embeds (it writes a few `varbdawn-selftest*` files to `$XDG_RUNTIME_DIR`), and needs QtTest (part of `qt6-declarative`). The temporary config folder matters: the test resets the colour settings.

Also useful:

```sh
./target/release/varbdawn --bench FILE.md         # first-frame time
./target/release/varbdawn --screenshot out.png [--show-chrome] [--show=markup|settings|colors] FILE.md
```

[`tools/bench/compare.sh`](tools/bench/README.md) compares start time, memory and typing with Obsidian and Logseq.

## Source layout

```
src/md/        markdown analysis → per-line styles (pulldown-cmark + Obsidian syntax)
src/md/incremental.rs  re-parsing only what an edit touched (tests compare it with a full parse)
src/md/code.rs highlighting of code blocks; a new language is usually one more entry in `SPECS`
src/text.rs    text mirror and undo/redo (QTextDocument's own undo is off)
src/link.rs    taking links apart and rebuilding them (link editor)
src/edit.rs    smart editing (lists, indent, pairs, wraps, links, tasks)
src/table.rs   editing tables by cell, row and column
src/doc.rs     byte-exact load/save, atomic writes
src/vault.rs   .obsidian vault detection, link and embed resolution
src/ipc.rs     single instance
src/engine.rs  per-window state behind the C++ binding
src/bridge/    cxx-qt bridges (App, Settings, Engine FFI)
cpp/mdeditor.* applies formats/block spacing to the TextEdit's document, decorations, keys, files
cpp/tablelayer.*  draws the grid of tables and their wrapped rows
shaders/       the light of the close button (baked with qsb at build time)
qml/           windows, hover chrome, decorations, lazily loaded menu/settings/find/dialogs
```

## Releasing (maintainer)

1. Change `version` in `Cargo.toml`, run `cargo check` to update `Cargo.lock`, and merge that.
2. `git tag vX.Y.Z && git push origin vX.Y.Z`

`release.yml` then checks that the tag matches `Cargo.toml`, runs the tests, builds the Arch package and the `.deb` in clean containers, installs each into another clean container and opens it (`packaging/smoke-test.sh`). Only if all of that works does it publish the release, with the packages, the source archive, `SHA256SUMS` and generated notes. A tag like `v1.2.0-rc.1` makes a pre-release.

Pull requests that change `packaging/` or `release.yml` build and test the packages the same way, without publishing.

Nothing is pushed to the AUR. `varbdawn-X.Y.Z-aur.tar.gz` has the PKGBUILD and .SRCINFO to publish there by hand; the PKGBUILD downloads the source archive from the release.
