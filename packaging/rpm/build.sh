#!/usr/bin/env bash
# Builds Postacı and its RPM: packaging/rpm/build.sh. Needs a Fedora with the build packages (tools/fedora-kur.sh
# lists them), rpm-build, desktop-file-utils and appstream. The RPM goes to target/paket/.
set -euo pipefail
cd "$(dirname "$0")/../.."

version=$(sed -n '/^\[workspace.package\]/,/^\[/s/^version = "\(.*\)"/\1/p' Cargo.toml)
cargo build --release --locked -p postaci-app

top="$PWD/target/rpmbuild"
out="$PWD/target/paket"
mkdir -p "$top/SOURCES" "$out"
cp target/release/postaci \
   packaging/io.github.ordaolmayanadam.Postaci.desktop \
   packaging/io.github.ordaolmayanadam.Postaci.metainfo.xml \
   crates/postaci-app/assets/icons/postaci.svg \
   LICENSE "$top/SOURCES/"
tar -cf "$top/SOURCES/plasmoid.tar" --owner=0 --group=0 -C plasma/package .
rpmbuild -bb --define "_topdir $top" --define "pkg_version $version" packaging/rpm/postaci.spec
cp "$top"/RPMS/x86_64/postaci-"$version"-*.rpm "$out/"
ls "$out"/postaci-"$version"-*.rpm
