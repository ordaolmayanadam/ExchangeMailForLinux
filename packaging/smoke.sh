#!/usr/bin/env bash
# Starts the installed package (RPM or deb) once and checks that it works: packaging/smoke.sh. Made for a fresh
# container where the package was installed with its dependencies, plus Xvfb, D-Bus, a font and procps (the paket
# workflow installs them). With --demo: no account, nothing goes to the network. The AppImage has its own
# (packaging/appimage/smoke.sh).
set -euo pipefail

id=io.github.ordaolmayanadam.Postaci
work=$(mktemp -d)
export HOME="$work/home" XDG_RUNTIME_DIR="$work/run"
unset XDG_CONFIG_HOME XDG_DATA_HOME XDG_STATE_HOME XDG_CACHE_HOME WAYLAND_DISPLAY
mkdir -p "$HOME" "$XDG_RUNTIME_DIR"
chmod 700 "$XDG_RUNTIME_DIR"
pass() { echo "ok   $1"; }
fail() { echo "FAIL $1" >&2; [ -f "$work/app.log" ] && tail -40 "$work/app.log" >&2; exit 1; }

version=$(postaci --version) || fail "--version"
[[ $version == "Postacı "* ]] || fail "--version said: $version"
pass "--version: $version"

grep -qx 'Exec=/usr/bin/postaci' "/usr/share/applications/$id.desktop" || fail "the desktop entry"
[ -f "/usr/share/icons/hicolor/scalable/apps/$id.svg" ] || fail "no icon"
[ -f "/usr/share/metainfo/$id.metainfo.xml" ] || fail "no AppStream record"
pass "desktop entry, icon and AppStream record"

Xvfb :99 -screen 0 1440x900x24 -nolisten tcp > "$work/xvfb.log" 2>&1 &
xvfb=$!
trap 'kill $xvfb 2>/dev/null || true' EXIT
for _ in $(seq 50); do [ -e /tmp/.X11-unix/X99 ] && break; sleep 0.1; done
export DISPLAY=:99 GDK_BACKEND=x11

dbus-run-session -- postaci --demo > "$work/app.log" 2>&1 &
app=$!
found=
for _ in $(seq 120); do
  kill -0 $app 2>/dev/null || fail "the app left early"
  # Process names are cut at 15 characters.
  if pgrep -x WebKitWebProces > /dev/null; then found=1; break; fi
  sleep 0.5
done
[ -n "$found" ] || fail "WebKitGTK's web process did not start"
pass "WebKitWebProcess"
sleep 5
kill -0 $app 2>/dev/null || fail "the app left after the page started"
pgrep -x WebKitWebProces > /dev/null || fail "the web process left"
pass "the window stays up"

# A local agent reads the calendar on the same session bus (its address: from the app's own environment).
bus=$(tr '\0' '\n' < "/proc/$(pgrep -ox postaci)/environ" | sed -n 's/^DBUS_SESSION_BUS_ADDRESS=//p')
[ -n "$bus" ] || fail "the app's session bus is not known"
DBUS_SESSION_BUS_ADDRESS=$bus "$(dirname "$0")/mcp-smoke.sh" postaci || fail "the calendar for local agents"

pkill -TERM -x postaci 2>/dev/null || true
wait $app 2>/dev/null || true
