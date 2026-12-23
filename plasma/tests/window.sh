#!/usr/bin/env bash
# The widget in a real Plasma, against a made-up app: plasma/tests/window.sh [picture folder], or against the app's demo:
# POSTACI=<program> plasma/tests/window.sh. PACKAGE is the widget to test, when not this folder's (an installed one).
# Needs plasmawindowed, python3-gobject, and a session bus and display of its own (`dbus-run-session -- …`), as it takes the demo's bus name
# and leaves nothing in the user's own folders.
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
shots=${1:-}
work=$(mktemp -d)
id=io.github.ordaolmayanadam.Postaci.Calendar
name=io.github.ordaolmayanadam.Postaci.Demo
export HOME="$work" XDG_CONFIG_HOME="$work/config" XDG_DATA_HOME="$work/data" XDG_CACHE_HOME="$work/cache" XDG_STATE_HOME="$work/state"
export QT_FORCE_STDERR_LOGGING=1
mkdir -p "$XDG_CONFIG_HOME" "$XDG_DATA_HOME/plasma/plasmoids" "$XDG_CACHE_HOME" "$XDG_STATE_HOME"
printf '[General]\nselectedRegions=tr_tr\n' > "$XDG_CONFIG_HOME/plasma_calendar_holiday_regions"
cp -r "${PACKAGE:-$here/../package}" "$XDG_DATA_HOME/plasma/plasmoids/$id"
ui="$XDG_DATA_HOME/plasma/plasmoids/$id/contents"
# The demo's name, and the test inside the widget.
sed -i "s#<default>io.github.ordaolmayanadam.Postaci</default>#<default>$name</default>#" "$ui/config/main.xml"
sed "s#@SHOTS@#$shots#; s#@APP@#${POSTACI:+app}#" "$here/Probe.qml" > "$ui/ui/Probe.qml"
sed -i '$ s/^}$/    Loader { source: "Probe.qml" }\n}/' "$ui/ui/main.qml"

cp "$here/Windows.qml" "$ui/ui/"
trap 'kill ${fake:-} ${other:-} 2>/dev/null || true' EXIT
[ -n "${POSTACI:-}" ] || { python3 "$here/fake.py" "$name" & fake=$!; }
timeout 45 plasmawindowed "$id" > "$work/out" 2>&1 & window=$!
if [ -n "${POSTACI:-}" ]; then
    # As in a panel, the widget is there first. A window for writing comes before the main one, with the same id.
    timeout 60 python3 -c '
import sys
sys.argv[0] = "io.github.ordaolmayanadam.Postaci"
import gi
gi.require_version("Gtk", "3.0")
from gi.repository import Gtk
Gtk.Window(title="Yeni ileti", default_width=300, default_height=200).show_all()
Gtk.main()' > "$work/other.out" 2>&1 & other=$!
    sleep 2
    kill -0 $other || { echo "the other window did not open" >&2; cat "$work/other.out" >&2; exit 1; }
    "$POSTACI" --demo > "$work/app.out" 2>&1 & fake=$!
fi
for _ in $(seq 400); do
    grep -q 'SINAMA bitti' "$work/out" 2>/dev/null && break
    kill -0 $window 2>/dev/null || break
    sleep 0.1
done
kill $window 2>/dev/null || true
grep -o 'SINAMA .*' "$work/out" || true
# Whatever the widget's own files complain of is a failure too.
if grep -E "plasmoids/$id/" "$work/out" | grep -v SINAMA; then
    echo "QML uyarısı var" >&2
    exit 1
fi
grep -q 'SINAMA bitti: ok' "$work/out" || { tail -20 "$work/out" >&2; exit 1; }
