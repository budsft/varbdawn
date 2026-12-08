#!/usr/bin/env bash
# Compare varbdawn with Obsidian and Logseq: start time, memory, idle CPU, typing. See README.md.
#
#   tools/bench/compare.sh [--apps varbdawn,obsidian,logseq] [--quick] [--out DIR]
#
# Runs everything in a virtual KWin session of its own, so no windows appear. That session has its
# own D-Bus, home and runtime directories: services started in it (portals, wallet) would otherwise
# use the files and mounts of the real session.
set -euo pipefail

here="$(cd "$(dirname "$0")" && pwd)"
out="" args=()
while (($#)); do
  case "$1" in
    --out) out="${2:?--out needs a directory}"; shift 2 ;;
    --apps) args+=(--apps "${2:?--apps needs a list}"); shift 2 ;;
    --quick) args+=(--quick); shift ;;
    *) sed -n '2,8s/^# \{0,1\}//p' "$0"; exit 1 ;;
  esac
done
varbdawn="$(realpath "${VARBDAWN:-$here/../../target/release/varbdawn}")"
[[ -x "$varbdawn" ]] || { echo "build varbdawn first: cargo build --release" >&2; exit 1; }
for tool in node cc wayland-scanner kwin_wayland dbus-run-session systemd-run; do
  command -v "$tool" >/dev/null || { echo "$tool is missing" >&2; exit 1; }
done

if [[ -z "$out" ]]; then
  out="$(mktemp -d -t vbench-XXXXXX)"
elif [[ -e "$out" && -n "$(ls -A "$out")" ]]; then
  echo "$out is not empty" >&2
  exit 1
fi
mkdir -p "$out"
out="$(realpath "$out")"
((${#out} < 70)) || { echo "$out is too long for socket names, use a shorter --out" >&2; exit 1; }
echo "results in $out"

mkdir -p "$out"/{build,logs,run} "$out"/home/{.config,.cache,.local/share,.local/state}
chmod 700 "$out/run"
wayland-scanner client-header "$here/fake-input.xml" "$out/build/fake-input.h"
wayland-scanner private-code "$here/fake-input.xml" "$out/build/fake-input.c"
cc -O2 -I"$out/build" "$here/keys.c" "$out/build/fake-input.c" -lwayland-client -lm -o "$out/build/keys"
# No wallet: the Electron apps would wait for it.
printf '[Wallet]\nEnabled=false\nFirst Use=false\n[org.freedesktop.secrets]\napiEnabled=false\n' >"$out/home/.config/kwalletrc"

{
  echo '#!/usr/bin/env bash'
  echo 'dbus-update-activation-environment WAYLAND_DISPLAY DISPLAY XAUTHORITY'
  printf 'exec node %q --out %q --varbdawn %q' "$here/compare.mjs" "$out" "$varbdawn"
  ((${#args[@]})) && printf ' %q' "${args[@]}"
  printf ' >%q 2>&1\n' "$out/logs/compare.log"
} >"$out/build/inner.sh"
chmod +x "$out/build/inner.sh"

# The scope is how compare.mjs tells the session's processes from everything else on the machine,
# and how all of them are stopped in the end. Flatpak moves each instance into a scope of its own;
# the session's runtime directory lists the ones that belong to it.
unit="varbdawn-bench-$$.scope"
cleanup() {
  trap - EXIT
  trap '' INT TERM # a second Ctrl+C must not stop this halfway
  local units=("$unit") dir
  for dir in "$out"/run/.flatpak/*/; do
    dir="$(basename "$dir")"
    [[ "$dir" =~ ^[0-9]+$ ]] && units+=("app-flatpak-com.logseq.Logseq-$dir.scope")
  done
  systemctl --user kill --signal=KILL "${units[@]}" 2>/dev/null || true
  sleep 0.5
  awk -v r="$out/run/" 'index($2, r) == 1 { print $2 }' /proc/mounts | while read -r m; do fusermount3 -u "$m" || true; done
  [[ -z "${tail:-}" ]] || kill "$tail" 2>/dev/null || true
}
trap cleanup EXIT
trap 'cleanup; exit 130' INT TERM
touch "$out/logs/compare.log"
tail -f "$out/logs/compare.log" &
tail=$!

systemd-run --user --scope --quiet --collect --unit="$unit" \
  env -i PATH="$PATH" LANG="${LANG:-C.UTF-8}" USER="$(id -un)" SHELL=/bin/bash HOME="$out/home" \
  XDG_RUNTIME_DIR="$out/run" XDG_CONFIG_HOME="$out/home/.config" XDG_CACHE_HOME="$out/home/.cache" \
  XDG_DATA_HOME="$out/home/.local/share" XDG_STATE_HOME="$out/home/.local/state" \
  XDG_DATA_DIRS=/var/lib/flatpak/exports/share:/usr/local/share:/usr/share \
  XDG_CURRENT_DESKTOP=KDE XDG_SESSION_TYPE=wayland KDE_FULL_SESSION=true KDE_SESSION_VERSION=6 \
  KWIN_WAYLAND_NO_PERMISSION_CHECKS=1 \
  dbus-run-session -- kwin_wayland --virtual --width 1920 --height 1080 --socket vbench --xwayland \
  --no-lockscreen --exit-with-session "$out/build/inner.sh" >"$out/logs/session.log" 2>&1 &
wait $! || true # in the background, so that the traps run at once
sleep 1
[[ -s "$out/summary.md" ]] || { echo "it did not finish, see $out/logs" >&2; exit 1; }
