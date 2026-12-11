#!/usr/bin/env bash
# Postacı Linux geliştirme ortamı (WSL 2, Ubuntu 24.04). Tekrar çalıştırılabilir.
set -euo pipefail

PKGS=(build-essential pkg-config curl libssl-dev libwebkit2gtk-4.1-dev libgtk-3-dev
      libxdo-dev libayatana-appindicator3-dev librsvg2-dev libsoup-3.0-dev
      dbus-x11 gnome-keyring dunst)

missing=()
for p in "${PKGS[@]}"; do dpkg -s "$p" >/dev/null 2>&1 || missing+=("$p"); done
if ((${#missing[@]})); then
  sudo apt-get update
  sudo apt-get install -y "${missing[@]}"
fi

if [ -x "$HOME/.cargo/bin/rustup" ]; then
  "$HOME/.cargo/bin/rustup" update stable
else
  curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y
fi
export PATH="$HOME/.cargo/bin:$PATH"

if ! command -v dx >/dev/null 2>&1; then
  cargo install dioxus-cli --locked
fi

# zsh ~/.profile okumaz; kabuk zsh ise aynı satırlar ~/.zshrc'ye de yazılır.
rcs=("$HOME/.profile")
[ -f "$HOME/.zshrc" ] && rcs+=("$HOME/.zshrc")
line='export CARGO_TARGET_DIR="$HOME/.cache/postaci-target"'
for rc in "${rcs[@]}"; do
  grep -qxF "$line" "$rc" 2>/dev/null || echo "$line" >> "$rc"
  grep -q '.cargo/bin' "$rc" 2>/dev/null || echo 'export PATH="$HOME/.cargo/bin:$PATH"' >> "$rc"
done

rustc --version
dx --version
wk=$(pkg-config --modversion webkit2gtk-4.1)
echo "webkit2gtk-4.1 $wk"
if ! printf '2.40\n%s\n' "$wk" | sort -V -C; then
  echo "WebKitGTK $wk, en az 2.40 gerekli" >&2
  exit 1
fi
