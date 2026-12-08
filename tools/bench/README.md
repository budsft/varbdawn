# varbdawn vs Obsidian and Logseq

`compare.sh` measures the three under the same conditions, for the table in the [main README](../../README.md#compared-with-obsidian-and-logseq):
- **start:** from launching the program until the note is on screen
- **second note:** from opening another note from outside until it is on screen, with the app already running
- **memory and idle CPU:** 15 s after the start
- **typing:** from a key press to the next frame the app shows

## Run it

```sh
cargo build --release
tools/bench/compare.sh              # everything, about 40 minutes
tools/bench/compare.sh --quick      # small and 200 KB note, few repeats, about 9 minutes
```

| Option | Meaning |
|---|---|
| `--apps varbdawn,obsidian,logseq` | Which apps to run |
| `--quick` | Fewer notes and repeats, to see that it works |
| `--out DIR` | Where everything goes: a new or empty directory (default: a new temp dir) |
| `VARBDAWN=PATH` (environment) | Another varbdawn than `target/release/varbdawn` |

`summary.md` in that directory has the table, `results.json` every single measurement and `logs/` the apps' output.

Needs KWin 6, systemd, Node 22 or newer, a C compiler with wayland-client and wayland-scanner, Obsidian as `obsidian` in the PATH
(the Arch package) and Logseq 0.10 from Flathub (`com.logseq.Logseq`).

## Your own notes and settings

Nothing of yours is opened or changed. The apps run in a virtual KWin session, so no windows appear, with its own D-Bus, home,
config and runtime directories inside `--out`. The notes are generated. Only processes of that session are measured and stopped,
so your own Obsidian or Logseq can stay open, though it's fairer to close them.

Electron's DevTools port is open on localhost (9333–9335) while Obsidian or Logseq run in the test.

## How it measures

- **Start:** varbdawn runs with `--bench` and prints a line after its first frame, which has the note in it. In Obsidian and
  Logseq a script looks for a word of the note through the DevTools port, and takes the time two frames after it is inside the window.
- **Second note:** the path (varbdawn) or an `obsidian://` or `logseq://` link is passed to the running app, as a file manager or
  browser would. varbdawn opens a new window, the others show the note in the same one.
- **Memory** is USS, the private memory, summed over all processes of the app. PSS is in `results.json`.
- **Typing:** `keys.c` sends real key presses through KWin, about 150 ms apart. The frames are the `wl_surface.commit` requests in
  the app's `WAYLAND_DEBUG` log.
- Each app is launched once per note before anything counts, so that caches, shaders and indexes exist. After that the apps take turns.

## Caveats

- **Typing** counts the next frame after the key press, whatever is in it, so take differences of a few milliseconds lightly.
- **Warm caches only.** The first launch after booting is slower for all of them.
- **Window sizes differ:** 1200×850 for varbdawn, their defaults for the others.
- **Logseq** runs through `flatpak run`, which is part of its start time.
- The click that focuses the text is at a fixed place for each app. If an update moves things, the typing test fails with "the key
  presses did not arrive".
