#!/usr/bin/env bash
# Windows'tan WSL'de komut çalıştırmak için: ortamı hazırlar, spike/ ya da verilen klasörde çalıştırır.
# Kullanım: wsl -d Ubuntu -- bash /mnt/d/dev/code/ExchangeMailForLinux/tools/wsl-run.sh [-C klasör] komut...
set -euo pipefail
export PATH="$HOME/.cargo/bin:$PATH"
export CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-$HOME/.cache/postaci-target}"
root="$(cd "$(dirname "$0")/.." && pwd)"
dir="$root/spike"
if [ "${1:-}" = "-C" ]; then dir="$root/$2"; shift 2; fi
cd "$dir"
exec "$@"
