#!/usr/bin/env bash
# Builds Postacı's AppImage: packaging/appimage/build.sh. Made for Ubuntu 22.04 (GitHub Actions' ubuntu-22.04):
# the AppImage runs where the glibc is at least the one it was built with. Needs cargo and the build packages
# (libwebkit2gtk-4.1-dev libxdo-dev libssl-dev build-essential curl file). Downloads linuxdeploy and the GTK
# plugin at fixed versions and checks their SHA-256. The AppImage goes to target/paket/.
set -euo pipefail
cd "$(dirname "$0")/../.."

LINUXDEPLOY_URL=https://github.com/linuxdeploy/linuxdeploy/releases/download/1-alpha-20251107-1/linuxdeploy-x86_64.AppImage
LINUXDEPLOY_SHA256=c20cd71e3a4e3b80c3483cef793cda3f4e990aca14014d23c544ca3ce1270b4d
# Tauri's copy of linuxdeploy-plugin-gtk: GTK 3 only, no GDK_BACKEND=x11 (the app stays on Wayland), and the GIO
# modules (glib-networking: TLS for what WebKit loads itself).
PLUGIN_GTK_URL=https://raw.githubusercontent.com/tauri-apps/tauri/8e7028331ad37ac2db74d4ec20e66be5cacf2c40/crates/tauri-bundler/src/bundle/linux/appimage/linuxdeploy-plugin-gtk.sh
PLUGIN_GTK_SHA256=ef6b9a980417243bc62e0241b51dc49876032afd1bab9b4762389f961b406d9b

id=io.github.ordaolmayanadam.Postaci
version=$(sed -n '/^\[workspace.package\]/,/^\[/s/^version = "\(.*\)"/\1/p' Cargo.toml)
work="$PWD/target/appimage"
tools="$work/tools"
appdir="$work/AppDir"
out="$PWD/target/paket"
# Where Ubuntu's WebKitGTK keeps its helper processes, as compiled into the library (the plugin moves that).
webkit_dir=/usr/lib/x86_64-linux-gnu/webkit2gtk-4.1

fetch() {
  local url=$1 sum=$2 file=$3
  if [ -f "$file" ] && echo "$sum  $file" | sha256sum -c --quiet 2>/dev/null; then return; fi
  curl -fsSL --retry 3 -o "$file.part" "$url"
  echo "$sum  $file.part" | sha256sum -c --quiet
  mv "$file.part" "$file"
  chmod +x "$file"
}

rm -rf "$appdir"
mkdir -p "$tools" "$out"
fetch "$LINUXDEPLOY_URL" "$LINUXDEPLOY_SHA256" "$tools/linuxdeploy-x86_64.AppImage"
fetch "$PLUGIN_GTK_URL" "$PLUGIN_GTK_SHA256" "$tools/linuxdeploy-plugin-gtk.sh"

cargo build --release --locked -p postaci-app

install -Dm755 target/release/postaci "$appdir/usr/bin/postaci"
mkdir -p "$appdir/usr/share/applications"
sed 's#@EXEC@#postaci#' "packaging/$id.desktop" > "$appdir/usr/share/applications/$id.desktop"
install -Dm644 "packaging/$id.metainfo.xml" "$appdir/usr/share/metainfo/$id.metainfo.xml"
install -Dm644 crates/postaci-app/assets/icons/postaci.svg "$appdir/usr/share/icons/hicolor/scalable/apps/$id.svg"

# WebKitGTK's helper processes, in the same place under usr/ (linuxdeploy then brings what they need).
for f in WebKitNetworkProcess WebKitWebProcess injected-bundle/libwebkit2gtkinjectedbundle.so; do
  install -D "$webkit_dir/$f" "$appdir$webkit_dir/$f"
done

# The GTK plugin, then ours (linuxdeploy-plugin-postaci.sh: WebKitGTK finds those helpers inside the AppImage).
cp packaging/appimage/linuxdeploy-plugin-postaci.sh "$tools/"
export ARCH=x86_64 APPIMAGE_EXTRACT_AND_RUN=1 DEPLOY_GTK_VERSION=3 PATH="$tools:$PATH"
export OUTPUT="$out/Postaci-$version-x86_64.AppImage"
"$tools/linuxdeploy-x86_64.AppImage" --appimage-extract-and-run --appdir "$appdir" \
  --executable "$appdir/usr/bin/postaci" \
  --desktop-file "$appdir/usr/share/applications/$id.desktop" \
  --icon-file "$appdir/usr/share/icons/hicolor/scalable/apps/$id.svg" \
  --plugin gtk --plugin postaci --output appimage
ls -l "$OUTPUT"
