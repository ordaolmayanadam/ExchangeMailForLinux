#!/usr/bin/env bash
# Packs the panel widget as a file of its own, for those who use the AppImage: packaging/plasma/build.sh. The RPM and
# the deb carry it already. It goes to target/paket/; `kpackagetool6 -t Plasma/Applet -i <file>` installs it.
set -euo pipefail
cd "$(dirname "$0")/../.."
version=$(sed -n '/^\[workspace.package\]/,/^\[/s/^version = "\(.*\)"/\1/p' Cargo.toml)
file="$PWD/target/paket/Postaci-Takvim-$version.plasmoid"
mkdir -p target/paket
cd plasma/package
python3 -m zipfile -c "$file" metadata.json contents
python3 -m zipfile -t "$file"
ls "$file"
