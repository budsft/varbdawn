#!/usr/bin/env bash
# Try an installed varbdawn without a display: open the settings (Kirigami and the KDE style) and
# the file dialogs. Fails if a library, QML module or plugin is missing.
#
#   packaging/smoke-test.sh [screenshot.png]
#
# Install the package into a clean container first, so that only its own dependencies are there.
set -euo pipefail

shot="$(realpath -m "${1:-shot.png}")"
note="$(cd "$(dirname "$0")/.." && pwd)/tests/fixtures/obsidian-showcase.md"
tmp="$(mktemp -d)"
trap 'rm -rf "$tmp"' EXIT
cp "$note" "$tmp/note.md"
export XDG_CONFIG_HOME="$tmp/config" XDG_RUNTIME_DIR="$tmp" LANG=C.UTF-8
export QT_QPA_PLATFORM=offscreen QT_QUICK_BACKEND=software QT_FORCE_STDERR_LOGGING=1

varbdawn --version
if ldd "$(command -v varbdawn)" | grep 'not found'; then exit 1; fi

for show in dialogs colors; do
  rm -f "$shot"
  timeout 60 varbdawn --screenshot "$shot" "--show=$show" "$tmp/note.md" >"$tmp/log" 2>&1 || {
    cat "$tmp/log"
    echo "varbdawn failed (--show=$show)" >&2
    exit 1
  }
  cat "$tmp/log"
  if grep -Ei 'is not installed|module .* not found|Cannot load|could not load|failed to load|failed to get image|is not a type|unavailable' "$tmp/log"; then
    echo "something is missing (see above)" >&2
    exit 1
  fi
  [[ -s "$shot" ]] || { echo "no screenshot written" >&2; exit 1; }
done
echo "OK: $shot"
