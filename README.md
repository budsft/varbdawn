<img src="assets/icons/varbdawn.svg" width="96" align="right" alt="">

# varbdawn

A small, fast markdown editor for Linux (KDE Plasma / Arch first), written in Rust with a Qt Quick UI.
It edits one note per window and is meant to be opened from a file manager such as Dolphin. It has no vault browser, graph or plugins.
It is a lightweight alternative to Obsidian and Logseq for editing plain markdown files.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/screenshot-dark.png">
  <img src="docs/screenshot-light.png" alt="A note with headings, tasks, two callouts and a code block, with the outline at the left edge and the formatting pane at the right">
</picture>

varbdawn is young (0.x). It saves your notes as you type, so keep backups of the ones that matter.

The window holds only the text. When windowed it is frameless with rounded corners. Controls fade in when the pointer is near them:
- a pill with the app icon at the top middle to drag the window (double-click maximizes),
- at the left edge, the note's outline (click to jump), recent notes and the word count,
- at the right edge, formatting, view mode, zoom, find and colours,
- at the top right, the close button: a light in the corner that rises as the pointer comes closer. Settings → Appearance has its colour (amber, red, plum, blue, green, the theme's accent or your own) and can put an × in it,
- a round ⋯ menu at the bottom left: new, open, recent, save as, show in folder, find/replace, outline, view mode, fullscreen, always on top, settings, and word and character counts.

Drag any window edge to resize.

## Editing

**Live Preview.** Typing `#`, `**`, `- `, `- [ ] `, `> ` and so on formats the text right away. The markup is hidden unless the cursor is inside that element.
One click shows an element's markup and clicking elsewhere hides it again. Code blocks keep their size either way.
- **Ctrl+E** switches to Reading view.
- **Ctrl+Shift+E** switches to Source mode.

**Markup list.** **Ctrl+/** (or F1, or + in the right pane) lists everything you can type here. Type to search; click an entry or press Enter to insert it at the cursor or around the selection.

**Zoom.** **Ctrl+wheel**, Ctrl+= and Ctrl+- scale the text, its spacing and the line width together, so lines keep their breaks until the column fills the window. Ctrl+0 goes back to 100 %. Each window has its own zoom; new ones start with the last used. The font size in the settings stays the 100 % size.

**Colours.** Settings → Colours has seven colour themes (Obsidian, Obsidian Vivid, Varbdawn, Catppuccin, Rosé Pine, Nord, Gruvbox), each for light and dark. Any element (each heading level, bold, italic, code and its keywords and strings, quotes, links, tags, …) can be recoloured on top of a theme; the changes are kept per theme and separately for light and dark.

**Rendered syntax:**
- Headings, bold, italic, strikethrough, `==highlight==` and inline code.
- Links, `[[wikilinks]]`, `[[note|alias]]` and `#tags`.
- Bullet, numbered and task lists (click a checkbox to toggle it).
- Blockquotes, callouts (`> [!note]`, `> [!tip]`, `> [!warning]`, …), fenced code, rules, tables, footnotes, `%%comments%%` and YAML front matter.

**Ctrl+click** in bold, italic, `code`, ==highlights==, ~~strike-through~~ or a link selects the text inside, without the markup around it. Ctrl+click again to select the next markup out (`**bold *italic* bold**`: first `italic`, then `bold *italic* bold`).

**Right-click.** Cut, copy and paste, formatting, paragraph styles, links and Insert (footnote, callout, table, code, …), for the selection or the word under the pointer (Shift+F10 opens the menu at the cursor). Dismissing the menu leaves the text and cursor alone.

**Code.** Fenced blocks with a language (```` ```rust ````, ```` ```js ````, …) are highlighted: about 60 languages, from Rust, Python, JavaScript, C and Java to shell, HTML, CSS, SQL, JSON, YAML and diffs. The colours belong to the colour theme and can be changed like all others.

**Callouts.** 27 types (note, tip, warning, …), with icons and colours; without a title of its own a callout shows its type. Right-click a rendered callout → Callout type to change or remove it. "All types…" lists every name, one row per look, and takes names of your own.

**Tables.** They show as a grid, and you type right into the cells.
- Tab and Shift+Tab go to the next and previous cell, Enter to the one below. Both add a row at the end; Enter in an empty last row ends the table.
- `|` goes to the next cell, so a row can also be typed the way it is written. Inside a word it becomes `\|`.
- Right-click → Table adds and deletes rows and columns and aligns a column.
- Columns share the text width, and long cells wrap. A row with a wrapped cell shows its source while the cursor is in it.
- The `|---|` line is hidden unless the cursor is on it; Source mode shows the whole table as written.

**Footnotes.** They show as raised numbers, counted in the order the text refers to them, whatever their labels. Rest the pointer on a footnote number to read the footnote. Ctrl+click goes to it, and Ctrl+click on its label goes back; in Reading view a plain click is enough.

**Links.** Click a link to open it (Ctrl+click in Source mode). To change one, rest the pointer on it and choose Edit, right-click it, or press Ctrl+K inside it: a small editor shows its text and address. Ctrl+click selects its text and shows its source instead. "Add external link" in the right-click menu links the selected words and fills in a web address from the clipboard; `example.com` becomes `https://example.com`.

**Link suggestions.** Typing `[[` lists the notes and folders next to the note; type to narrow the list. Pick a folder (`example/`, or `../` for the one above) to look inside it, and a note to finish the link with Enter, Tab or a click. `![[` lists every file, pictures too. Escape closes the list. Only the folder at hand is read, when the list opens.

**Pictures and embedded notes.** `![[photo.jpg]]` and `![alt](photo.jpg)` show the picture, `![[note]]`, `![[note#heading]]` and `![[note#^block]]` the note or that part of it.
- `![[photo.jpg|300]]` or `|300x200` sets the size; wider pictures shrink to the text width.
- They go on a line of their own: a picture in the middle of a sentence shows below that line.
- Click one to see its source, Ctrl+click to open the file (in Reading view a click opens it).
- Only files on your computer are shown. Pictures on the web stay links, so opening a note never contacts a server.
- Notes inside an embedded note stay links, and so do embedded PDF, audio and video files and pictures in tables.

Wikilinks and embeds are looked up in this order:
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
- Notes save themselves one second after you stop typing, and when the window loses focus or closes.
- Files are written atomically and keep their permissions, BOM and CRLF line endings. Bytes you didn't edit never change.
- If another program changes the file, the window reloads it. If you had unsaved edits, it asks first.

## Why it's light

- **Single instance.** Opening a second note hands the path to the running process over a unix socket (about 15 ms), and the note opens as a new window there.
- **The editor is a plain QtQuick `TextEdit`.** Live Preview styling is applied as per-line `QTextLayout` formats computed in Rust (pulldown-cmark plus a pass for wikilinks, callouts, tags and the like). Only lines whose formatting changed are touched.
- **Only what changed is parsed again**: the paragraphs and lists around an edit, not the whole note. A 1 MB note is re-analysed in about 2 ms per key press instead of 60 ms.
- **Only the visible part is drawn**, however long the note is.
- **Lazy UI.** QQC2, the KDE style, Kirigami and file dialogs load the first time the menu, settings, find bar or a dialog is used.
- **Little idle work.** Nothing animates while you're not typing, apart from the blinking cursor.

## Compared with Obsidian and Logseq

| | varbdawn | Obsidian | Logseq |
|---|---|---|---|
| Start, 3 KB note | **0.14 s** | 0.73 s | 2.0 s |
| Start, same size note among 1,000 others | **0.14 s** | 0.79 s | 2.6 s |
| Start, 200 KB note | **0.31 s** | 0.73 s | 2.2 s |
| Start, 1 MB note | 0.98 s | **0.75 s** | 2.3 s |
| Open a second note from outside | **49 ms** | 242 ms | 524 ms |
| Private memory (USS), 3 KB note | **49 MB** | 306 MB | 501 MB |
| Private memory, same size note among 1,000 others | **49 MB** | 349 MB | 599 MB |
| Private memory, 200 KB note | **54 MB** | 310 MB | 515 MB |
| Idle CPU (of one core), 3 KB note | **0.2 %** | 1.2 % | 2.6 % |
| Idle CPU, same size note among 1,000 others | **0.2 %** | 1.5 % | 3.1 % |
| Idle CPU, 200 KB note | **0.3 %** | 1.3 % | 1.7 % |
| Key press → next frame, 3 KB note | **2 ms** | 7 ms | 14 ms |
| Key press → next frame, 200 KB note | **4 ms** | 8 ms | 9 ms |
| Key press → next frame, 1 MB note | 9 ms | 12 ms | **8 ms** |

varbdawn reads the whole note when it opens, so Obsidian opens very long notes faster. Obsidian and Logseq also do much more (vault search, graph, plugins), which is part of what their start time and memory pay for.

Medians, measured in December 2026 on Arch (Ryzen 5 5600X, GTX 1060) with varbdawn 0.2.0, Obsidian 1.15.1 (Arch package) and Logseq 0.10.15 (Flatpak). Each ran in a virtual KWin Wayland session with a fresh profile, no plugins, generated notes and warm caches. "Start" is from launching the program until the note is on screen. Memory and CPU are summed over all of an app's processes, from 15 s after the start. Key presses came 150 ms apart. Reproduce with [`tools/bench/compare.sh`](tools/bench/README.md).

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
# deps (Arch): rust qt6-base qt6-declarative qt6-shadertools kirigami qqc2-desktop-style
cargo build --release
./target/release/varbdawn notes/today.md
```

To make varbdawn the default for `.md` files once it is installed:

```sh
xdg-mime default varbdawn.desktop text/markdown
```

Settings live in `~/.config/varbdawn/config.toml`.

## Contributing

Bug reports and pull requests are welcome, see [CONTRIBUTING.md](CONTRIBUTING.md).

## License

[MIT](LICENSE). The callout and file icons are from [Lucide](https://lucide.dev) ([ISC and MIT](assets/icons/callouts/LICENSE)).

varbdawn is an independent project, not affiliated with Obsidian or Logseq.
