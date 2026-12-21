#!/usr/bin/env bash
# A linuxdeploy input plugin (`--plugin postaci`), run after the libraries are in the AppDir: makes the bundled
# WebKitGTK start its helper processes from inside the AppImage.
#   - The library has their folder compiled in (/usr/lib/x86_64-linux-gnu/webkit2gtk-4.1). linuxdeploy already
#     turns "/usr" in the libraries into "././" (both four characters); if it did not, this does. The AppImage then
#     starts from usr/ in it (the hook), so ././/lib/… is where build.sh put the helpers.
#   - linuxdeploy gives the helpers the library path $ORIGIN, but the libraries are in usr/lib: their path is set
#     to it (patchelf).
set -euo pipefail

case "${1:-}" in
  --plugin-api-version) echo 0; exit 0 ;;
  --plugin-type) echo input; exit 0 ;;
  --appdir) appdir=$2 ;;
  *) echo "Usage: $0 --appdir <AppDir>" >&2; exit 2 ;;
esac

webkit_dir=/usr/lib/x86_64-linux-gnu/webkit2gtk-4.1
inside="././${webkit_dir#/usr}"
lib="$appdir/usr/lib/libwebkit2gtk-4.1.so.0"
[ -f "$lib" ] || { echo "postaci plugin: no $lib" >&2; exit 1; }
for f in WebKitNetworkProcess WebKitWebProcess injected-bundle/libwebkit2gtkinjectedbundle.so; do
  [ -f "$appdir$webkit_dir/$f" ] || { echo "postaci plugin: no $appdir$webkit_dir/$f" >&2; exit 1; }
done

if grep -q "$webkit_dir" "$lib"; then
  sed -i "s#$webkit_dir#$inside#g" "$lib"
fi
if grep -q "$webkit_dir" "$lib" || ! grep -q "$inside" "$lib"; then
  echo "postaci plugin: $lib does not look for the helpers at $inside:" >&2
  strings -a "$lib" | grep -E 'webkit2gtk-4\.1|libexec' | sort -u >&2
  exit 1
fi

patchelf --set-rpath '$ORIGIN/../..' "$appdir$webkit_dir/WebKitNetworkProcess" "$appdir$webkit_dir/WebKitWebProcess"
patchelf --set-rpath '$ORIGIN/../../..' "$appdir$webkit_dir/injected-bundle/libwebkit2gtkinjectedbundle.so"
for f in WebKitNetworkProcess WebKitWebProcess injected-bundle/libwebkit2gtkinjectedbundle.so; do
  echo "postaci plugin: $f: rpath $(patchelf --print-rpath "$appdir$webkit_dir/$f")"
done

mkdir -p "$appdir/apprun-hooks"
cat > "$appdir/apprun-hooks/postaci-webkit.sh" <<'HOOK'
# WebKitGTK finds its helper processes at ././/lib/x86_64-linux-gnu/webkit2gtk-4.1, from usr/ in the AppImage.
cd "${APPDIR:-$(dirname "$(realpath "$0")")}/usr"
HOOK
echo "postaci plugin: WebKitGTK's helpers are found inside the AppImage"
