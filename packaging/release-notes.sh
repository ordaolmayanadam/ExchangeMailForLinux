#!/bin/bash
# Bir sürümün notlarını yazar: CHANGELOG.md'deki bölümü ve kurulum belgesinin bağlantısı. Sürüm sayfası bunu gösterir.
#   packaging/release-notes.sh 1.2.4
set -euo pipefail
version=${1:?sürüm gerekli, örneğin 1.2.4}
cd "$(dirname "$0")/.."
notes=$(awk -v start="## $version (" 'index($0, "## ") == 1 { on = index($0, start) == 1; next } on' CHANGELOG.md)
# Boşluktan başka bir şey yoksa bölüm yoktur.
[ -n "${notes//[[:space:]]/}" ] || { echo "CHANGELOG.md'de $version bölümü yok" >&2; exit 1; }
printf '%s\n\n---\n\nKurulum ve doğrulama: [docs/kurulum.md](https://github.com/ordaolmayanadam/ExchangeMailForLinux/blob/v%s/docs/kurulum.md)\n' "$(sed '/./,$!d' <<< "$notes")" "$version"
