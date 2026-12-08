<img src="assets/icons/varbdawn.svg" width="96" align="right" alt="">

# varbdawn

A small, fast markdown editor for Linux (KDE Plasma / Arch first), written in Rust with a Qt Quick UI.
It edits one note per window and is meant to be opened from a file manager such as Dolphin. It has no vault browser, graph or plugins.
Notes look like they do in Obsidian's Live Preview, and Obsidian syntax works.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/screenshot-dark.png">
  <img src="docs/screenshot-light.png" alt="A note with headings, tasks, two callouts and a code block, with the outline at the left edge and the formatting pane at the right">
</picture>

varbdawn is young (0.x). It saves your notes as you type, so keep backups of the ones that matter. [Not yet](#not-yet) lists what is missing.

The window holds only the text. When windowed it is frameless with rounded corners. Controls fade in when the pointer is near them:
- a pill with the app icon at the top middle to drag the window (double-click maximizes),
- at the left edge, the note's outline (click to jump), recent notes and the word count,
- at the right edge, formatting, view mode, zoom, find and colours,
- a round ✕ at the top right,
- a round ⋯ menu at the bottom left: new, open, recent, save as, show in folder, find/replace, outline, view mode, fullscreen, always on top, settings, and word and character counts.

Drag any window edge to resize.

## Editing

**Live Preview.** Typing `#`, `**`, `- `, `- [ ] `, `> ` and so on formats the text right away. The markup is hidden unless the cursor is inside that element.
One click shows an element's markup and clicking elsewhere hides it again. Code blocks keep their size either way.
- **Ctrl+E** switches to Reading view.
- **Ctrl+Shift+E** switches to Source mode.

**Markup list.** **Ctrl+/** (or F1, or + in the right pane) lists everything you can type here. Type to search; click an entry or press Enter to insert it at the cursor or around the selection.

**Zoom.** **Ctrl+wheel**, Ctrl+= and Ctrl+- scale the text, its spacing and the line width together, so lines keep their breaks until the column fills the window. Ctrl+0 goes back to 100 %. Each window has its own zoom; new ones start with the last used. The font size in the settings stays the 100 % size.

**Colours.** Settings → Colours has seven colour themes (Obsidian, Obsidian Vivid, Varbdawn, Catppuccin, Rosé Pine, Nord, Gruvbox), each for light and dark. Any element (each heading level, bold, italic, code, quotes, links, tags, …) can be recoloured on top of a theme; the changes are kept per theme and separately for light and dark.

**Rendered syntax:**
- Headings, bold, italic, strikethrough, `==highlight==` and inline code.
- Links, `[[wikilinks]]`, `[[note|alias]]` and `#tags`.
- Bullet, numbered and task lists (click a checkbox to toggle it).
- Blockquotes, callouts (`> [!note]` and the other Obsidian types), fenced code, rules, tables, footnotes, `%%comments%%` and YAML front matter.

**Right-click.** Cut, copy and paste, formatting, paragraph styles, links and Insert (footnote, callout, table, code, …), for the selection or the word under the pointer (Shift+F10 opens the menu at the cursor). Dismissing the menu leaves the text and cursor alone.

**Callouts.** All of Obsidian's types, with its icons and colours; without a title of its own a callout shows its type. Right-click a rendered callout → Callout type to change or remove it. "All types…" lists every name, one row per look, and takes names of your own.

**Footnotes.** They show as raised numbers, counted in the order the text refers to them, whatever their labels. Rest the pointer on a footnote number to read the footnote. Ctrl+click goes to it, and Ctrl+click on its label goes back; in Reading view a plain click is enough.

**Links.** Click a link to open it (Ctrl+click in Source mode). To change one, rest the pointer on it and choose Edit, right-click it, or press Ctrl+K inside it: a small editor shows its text and address. Ctrl+click shows its source instead. "Add external link" in the right-click menu links the selected words and fills in a web address from the clipboard; `example.com` becomes `https://example.com`.

Wikilinks resolve the way Obsidian resolves them:
1. the same folder,
2. the vault root (the nearest folder above the note that contains `.obsidian/`),
3. the vault's attachment folder,
4. anywhere in the vault.

**Typing helpers.**
- Enter continues lists and quotes; Enter on an empty item ends the list.
- Tab / Shift+Tab indent list items.
- Brackets auto-pair, and typing `*`, `_`, `~`, `=`, `` ` `` or `$` over a selection wraps it.
- Ctrl+B, I, K and L for bold, italic, link and checklist; Ctrl+Enter toggles a checkbox.
- Pasting a URL over selected text makes a link.

**Saving.**
- Autosave works like Obsidian: one second after you stop typing, and when the window loses focus or closes.
- Files are written atomically and keep their permissions, BOM and CRLF line endings. Bytes you didn't edit never change.
- If another program changes the file, the window reloads it. If you had unsaved edits, it asks first.

## Why it's light

- **Single instance.** Opening a second note hands the path to the running process over a unix socket (about 15 ms), and the note opens as a new window there.
- **The editor is a plain QtQuick `TextEdit`.** Live Preview styling is applied as per-line `QTextLayout` formats computed in Rust (pulldown-cmark plus an Obsidian syntax pass). Only lines whose formatting changed are touched.
- **Lazy UI.** QQC2, the KDE style, Kirigami and file dialogs load the first time the menu, settings, find bar or a dialog is used.
- **No idle work.** Nothing animates or redraws while you're not typing.

Measured on Arch/Plasma Wayland (Ryzen 5 5600X, NVIDIA), release build, opening `tests/fixtures/obsidian-showcase.md`:

| | varbdawn |
|---|---|
| exec → first frame | ~130 ms |
| Private memory (USS), one window | 47–64 MB |
| Each additional window | ~6 MB |

Obsidian runs as several Electron processes and typically takes a few hundred MB.

## Install

The [releases](https://github.com/budsft/varbdawn/releases) have a package for each system, and `SHA256SUMS`:

- **Arch:** `sudo pacman -U varbdawn-X.Y.Z-1-x86_64.pkg.tar.zst`
- **Debian 13:** `sudo apt install ./varbdawn_X.Y.Z-1.debian13_amd64.deb`. It only installs on Debian 13, because the QML is compiled against that release's exact Qt.

varbdawn is not on the AUR. To build and install the latest `main` on Arch (package `varbdawn-git`):

```sh
git clone https://github.com/budsft/varbdawn.git
cd varbdawn/packaging && makepkg -si
```

On Debian 13, [`packaging/deb/build.sh`](packaging/deb/build.sh) builds a `.deb`; its header lists what it needs.

## Build & run

```sh
# deps (Arch): rust qt6-base qt6-declarative kirigami qqc2-desktop-style
cargo build --release
./target/release/varbdawn notes/today.md
```

To make varbdawn the default for `.md` files once it is installed:

```sh
xdg-mime default varbdawn.desktop text/markdown
```

Settings live in `~/.config/varbdawn/config.toml`.

## Not yet

- Rendered images and embeds.
- Rendered table grid (tables show as aligned source).
- Code syntax highlighting.
- Spell check.
- Math and Mermaid rendering.
- Incremental parsing: re-parsing is about 2–3 ms per 50 KB note, but about 50 ms for a 1 MB file.

## Contributing

Bug reports and pull requests are welcome, see [CONTRIBUTING.md](CONTRIBUTING.md).

## License

[MIT](LICENSE). The callout icons are from [Lucide](https://lucide.dev) ([ISC and MIT](assets/icons/callouts/LICENSE)).

varbdawn is an independent project, not affiliated with or endorsed by Obsidian.
