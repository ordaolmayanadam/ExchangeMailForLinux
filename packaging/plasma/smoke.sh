#!/usr/bin/env bash
# Opens the installed panel widget in this system's Plasma and checks it: packaging/plasma/smoke.sh. Made for a fresh
# container with the package, plasma-workspace, Xvfb, D-Bus and python3-gobject (the paket workflow installs them).
set -euo pipefail
cd "$(dirname "$0")/../.."
package=/usr/share/plasma/plasmoids/io.github.ordaolmayanadam.Postaci.Calendar
[ -f "$package/metadata.json" ] || { echo "FAIL the package has no widget" >&2; exit 1; }
plasmashell --version || true
XDG_RUNTIME_DIR=$(mktemp -d)
export XDG_RUNTIME_DIR DISPLAY=:98 QT_QPA_PLATFORM=xcb QT_QUICK_BACKEND=software
chmod 700 "$XDG_RUNTIME_DIR"
unset WAYLAND_DISPLAY
Xvfb :98 -screen 0 1440x900x24 -nolisten tcp > /dev/null 2>&1 &
xvfb=$!
trap 'kill $xvfb 2>/dev/null || true' EXIT
for _ in $(seq 50); do [ -e /tmp/.X11-unix/X98 ] && break; sleep 0.1; done
[ -f /usr/share/zoneinfo/Africa/Cairo ] || { echo "FAIL no time zones" >&2; exit 1; }
PACKAGE="$package" dbus-run-session -- plasma/tests/window.sh
# Where the clock change skips midnight.
TZ=Africa/Cairo PACKAGE="$package" dbus-run-session -- plasma/tests/window.sh
