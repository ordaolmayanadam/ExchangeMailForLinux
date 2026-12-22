#!/usr/bin/env bash
# Starts the AppImage once on a clean system and checks that it works: packaging/appimage/smoke.sh <AppImage>.
# Made for a fresh container with only Xvfb, D-Bus, fonts, Mesa and the base libraries every desktop has (the paket
# workflow installs them): the AppImage has to bring everything else. With --demo, so no account is needed and nothing goes to the network. Checks:
#   - `--version` answers;
#   - WebKitGTK's web process starts, and from inside the AppImage (it draws the page);
#   - the AppImage puts its desktop entry, starting the AppImage itself, and `--remove-desktop-entry` takes it away;
#   - a local agent reads the demo's calendar through `mcp`.
set -euo pipefail

appimage=$(realpath "$1")
id=io.github.ordaolmayanadam.Postaci
work=$(mktemp -d)
export HOME="$work/home" XDG_CONFIG_HOME="$work/home/.config" XDG_DATA_HOME="$work/home/.local/share"
export XDG_RUNTIME_DIR="$work/run" APPIMAGE_EXTRACT_AND_RUN=1 TMPDIR="$work/tmp"
mkdir -p "$HOME" "$XDG_RUNTIME_DIR" "$TMPDIR"
chmod 700 "$XDG_RUNTIME_DIR"
pass() { echo "ok   $1"; }
fail() { echo "FAIL $1" >&2; [ -f "$work/app.log" ] && tail -40 "$work/app.log" >&2; exit 1; }

# What the AppImage leaves to the system (linuxdeploy's exclude list: glibc, Mesa, X11, fontconfig, HarfBuzz...) must
# be on it: every library its programs need and cannot find, at once.
(cd "$work" && "$appimage" --appimage-extract > /dev/null)
missing=$(find "$work/squashfs-root/usr" -type f \( -perm -u+x -o -name '*.so*' \) -exec sh -c \
  'file -b "$1" | grep -q ELF && LD_LIBRARY_PATH="$2" ldd "$1" 2>/dev/null | grep "not found"' _ {} "$work/squashfs-root/usr/lib" \; | sort -u)
[ -z "$missing" ] || fail "libraries the system does not have:
$missing"
pass "every library is in the AppImage or on the system"

version=$("$appimage" --version) || fail "--version"
[[ $version == "Postacı "* ]] || fail "--version said: $version"
pass "--version: $version"

Xvfb :99 -screen 0 1440x900x24 -nolisten tcp > "$work/xvfb.log" 2>&1 &
xvfb=$!
trap 'kill $xvfb 2>/dev/null || true' EXIT
for _ in $(seq 50); do [ -e /tmp/.X11-unix/X99 ] && break; sleep 0.1; done
export DISPLAY=:99 GDK_BACKEND=x11
unset WAYLAND_DISPLAY

# The app's session bus and process id, told by the shell it replaces.
dbus-run-session -- sh -c 'printf "%s" "$DBUS_SESSION_BUS_ADDRESS" > "$1/bus"; echo $$ > "$1/pid"; shift; exec "$@"' _ "$work" "$appimage" --demo > "$work/app.log" 2>&1 &
app=$!

# The helpers are children of the app, started from the AppImage's extracted folder.
helpers() {
  local name=$1 pid exe
  for pid in $(pgrep -x "$name" || true); do
    exe=$(readlink "/proc/$pid/exe" || true)
    case $exe in "$TMPDIR"/*|/tmp/appimage_extracted_*) echo "$exe"; return 0 ;; esac
  done
  return 1
}
found=
for _ in $(seq 120); do
  kill -0 $app 2>/dev/null || fail "the app left early"
  # Process names are cut at 15 characters.
  if web=$(helpers WebKitWebProces); then found=1; break; fi
  sleep 0.5
done
[ -n "$found" ] || fail "WebKitGTK's helper processes from the AppImage did not start"
pass "WebKitWebProcess: $web"
if net=$(helpers WebKitNetworkPr); then pass "WebKitNetworkProcess: $net"; fi
sleep 3
kill -0 $app 2>/dev/null || fail "the app left after the page started"
pass "the window stays up"

# A local agent reads the calendar on the same session bus.
# Extracted, each start shares one folder: the agent's must not delete it under the app.
NO_CLEANUP=1 DBUS_SESSION_BUS_ADDRESS=$(cat "$work/bus") "$(dirname "$0")/../mcp-smoke.sh" "$appimage" || fail "the calendar for local agents"

entry="$XDG_DATA_HOME/applications/$id.desktop"
grep -qx "Exec=$appimage" "$entry" 2>/dev/null || fail "the desktop entry does not start the AppImage"
[ -f "$XDG_DATA_HOME/icons/hicolor/scalable/apps/$id.svg" ] || fail "no icon"
pass "desktop entry and icon"

kill "$(cat "$work/pid")" 2>/dev/null || true
kill $app 2>/dev/null || true
wait $app 2>/dev/null || true

"$appimage" --remove-desktop-entry > /dev/null || fail "--remove-desktop-entry"
[ ! -e "$entry" ] || fail "the desktop entry is still there"
pass "--remove-desktop-entry"
