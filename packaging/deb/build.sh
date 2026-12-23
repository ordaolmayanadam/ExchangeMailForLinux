#!/usr/bin/env bash
# Builds Postacı and its Debian package: packaging/deb/build.sh. Made for Debian 12 (the paket workflow's container):
# the package installs where glibc and the libraries are at least that old one's (Debian 12 and 13, Ubuntu 24.04).
# Needs cargo and the build packages (build-essential libwebkit2gtk-4.1-dev libgtk-3-dev libsoup-3.0-dev libxdo-dev
# libssl-dev). The desktop and AppStream records are validated by the RPM's build. The package goes to target/paket/.
set -euo pipefail
cd "$(dirname "$0")/../.."

id=io.github.ordaolmayanadam.Postaci
version=$(sed -n '/^\[workspace.package\]/,/^\[/s/^version = "\(.*\)"/\1/p' Cargo.toml)
work="$PWD/target/deb"
root="$work/root"
out="$PWD/target/paket"
cargo build --release --locked -p postaci-app

rm -rf "$root"
mkdir -p "$root/DEBIAN" "$root/usr/share/applications" "$work/debian" "$out"
install -Dm755 target/release/postaci "$root/usr/bin/postaci"
strip --strip-unneeded "$root/usr/bin/postaci"
sed 's#@EXEC@#/usr/bin/postaci#' "packaging/$id.desktop" > "$root/usr/share/applications/$id.desktop"
chmod 644 "$root/usr/share/applications/$id.desktop"
install -Dm644 "packaging/$id.metainfo.xml" "$root/usr/share/metainfo/$id.metainfo.xml"
install -Dm644 crates/postaci-app/assets/icons/postaci.svg "$root/usr/share/icons/hicolor/scalable/apps/$id.svg"
# The panel widget, for Plasma 6 (nothing of KDE is required for it).
mkdir -p "$root/usr/share/plasma/plasmoids/$id.Calendar"
cp -r plasma/package/. "$root/usr/share/plasma/plasmoids/$id.Calendar/"
chmod -R u=rwX,go=rX "$root/usr/share/plasma"
install -Dm644 LICENSE "$root/usr/share/doc/postaci/copyright"

# What the program links to, as package names and versions (dpkg-shlibdeps wants a source package's control file).
printf 'Source: postaci\n\nPackage: postaci\nArchitecture: amd64\n' > "$work/debian/control"
depends=$(cd "$work" && dpkg-shlibdeps -O root/usr/bin/postaci | sed -n 's/^shlibs:Depends=//p')
[ -n "$depends" ] || { echo "dpkg-shlibdeps bağımlılık bulamadı" >&2; exit 1; }

cat > "$root/DEBIAN/control" <<CONTROL
Package: postaci
Version: $version-1
Architecture: amd64
Maintainer: ordaolmayanadam <ordaolmayanadam@users.noreply.github.com>
Installed-Size: $(du -sk --exclude=DEBIAN "$root" | cut -f1)
Depends: $depends
Section: mail
Priority: optional
Homepage: https://github.com/ordaolmayanadam/ExchangeMailForLinux
Description: Mail, calendar and contacts for on-premises Exchange
 Postacı connects to an on-premises Exchange Server with EWS: mail with
 conversations and search, writing with attachments and signatures, the
 calendar with meeting invitations and reminders, and the address book.
CONTROL

dpkg-deb --root-owner-group --build "$root" "$out/postaci_$version-1_amd64.deb"
