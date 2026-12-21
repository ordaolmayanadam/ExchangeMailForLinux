#!/usr/bin/env bash
# A linuxdeploy input plugin (`--plugin postaci`), run after the libraries are in the AppDir: makes the bundled
# WebKitGTK find its helper processes inside the AppImage. The library has their folder compiled in
# (/usr/lib/x86_64-linux-gnu/webkit2gtk-4.1); it becomes ././/lib/… ("/usr" and "././" are both four characters),
# and the AppImage starts from usr/ in it (the hook), where build.sh put them.
set -euo pipefail

case "${1:-}" in
  --plugin-api-version) echo 0; exit 0 ;;
  --plugin-type) echo input; exit 0 ;;
  --appdir) appdir=$2 ;;
  *) echo "Usage: $0 --appdir <AppDir>" >&2; exit 2 ;;
esac

webkit_dir=/usr/lib/x86_64-linux-gnu/webkit2gtk-4.1
lib="$appdir/usr/lib/libwebkit2gtk-4.1.so.0"
[ -f "$lib" ] || { echo "postaci plugin: no $lib" >&2; exit 1; }
for f in WebKitNetworkProcess WebKitWebProcess injected-bundle/libwebkit2gtkinjectedbundle.so; do
  [ -f "$appdir$webkit_dir/$f" ] || { echo "postaci plugin: no $appdir$webkit_dir/$f" >&2; exit 1; }
done
if ! grep -q "$webkit_dir" "$lib"; then
  echo "postaci plugin: the helper folder is not in $lib; the paths in the WebKit libraries:" >&2
  for l in "$appdir"/usr/lib/libwebkit2gtk-4.1.so* "$appdir"/usr/lib/libjavascriptcoregtk-4.1.so*; do
    echo "== $l" >&2
    strings -a "$l" | grep -E 'webkit2gtk-4\.1|libexec|WebKitWebProcess|injected-bundle' | sort -u | head -40 >&2
  done
  exit 1
fi
sed -i "s#$webkit_dir#././${webkit_dir#/usr}#g" "$lib"
if grep -q "$webkit_dir" "$lib"; then echo "postaci plugin: $lib still has $webkit_dir" >&2; exit 1; fi

mkdir -p "$appdir/apprun-hooks"
cat > "$appdir/apprun-hooks/postaci-webkit.sh" <<'HOOK'
# WebKitGTK finds its helper processes at ././/lib/x86_64-linux-gnu/webkit2gtk-4.1, from usr/ in the AppImage.
cd "${APPDIR:-$(dirname "$(realpath "$0")")}/usr"
HOOK
echo "postaci plugin: WebKitGTK's helpers are found inside the AppImage"
