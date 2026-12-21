#!/usr/bin/env bash
# Postacı'yı Fedora'da (45; KDE Plasma ya da GNOME) kaynaktan derleyip yalnız bu kullanıcıya kurar.
# Depo kökünden ya da herhangi bir yerden çalıştırılır: tools/fedora-kur.sh. Tekrar çalıştırılabilir; her seferinde
# yeniden derleyip üzerine kurar. sudo yalnız eksik paketler için istenir; parolayı kullanıcı kendisi girer.
set -euo pipefail

cd "$(dirname "$0")/.."

# Derleme için gerekenler: OpenSSL, WebKitGTK 4.1 (GTK3 ve libsoup3'ü de getirir), libxdo (menü kısayolları).
# Tepsi kütüphanesi çalışırken aranır, D-Bus ve anahtarlık saf Rust; ikisi derlemede gerekmez.
PKGS=(gcc git pkgconf-pkg-config openssl-devel webkit2gtk4.1-devel libxdo-devel)

# rustup kuruluysa onun derleyicisi kullanılır; yoksa Fedora'nın rust ve cargo paketleri.
if [ -x "$HOME/.cargo/bin/cargo" ]; then
  export PATH="$HOME/.cargo/bin:$PATH"
else
  PKGS+=(rust cargo)
fi

missing=()
for p in "${PKGS[@]}"; do rpm -q "$p" >/dev/null 2>&1 || missing+=("$p"); done
if ((${#missing[@]})); then
  echo "Kurulacak paketler: ${missing[*]}"
  sudo dnf install -y "${missing[@]}"
fi

echo "Derleyici: $(rustc --version)"
export CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-$PWD/target}"
cargo build --release --locked -p postaci-app

bin_dir="$HOME/.local/bin"
apps_dir="$HOME/.local/share/applications"
install -Dm755 "$CARGO_TARGET_DIR/release/postaci" "$bin_dir/postaci"

# Uygulamanın simgesi (Windows sürümününki) ve menüdeki kaydı. Kaydın adı pencerenin kimliğiyle (Wayland app_id:
# postaci) aynı; masaüstü görev çubuğundaki simgeyi bu eşleşmeyle bulur.
install -Dm644 crates/postaci-app/assets/icons/postaci.svg "$HOME/.local/share/icons/hicolor/scalable/apps/postaci.svg"
mkdir -p "$apps_dir"
cat > "$apps_dir/postaci.desktop" <<EOF
[Desktop Entry]
Type=Application
Name=Postacı
GenericName=E-posta istemcisi
Comment=Exchange posta, takvim ve kişiler
Exec=$bin_dir/postaci
Icon=postaci
StartupWMClass=postaci
Terminal=false
Categories=Network;Email;Office;
EOF
command -v update-desktop-database >/dev/null 2>&1 && update-desktop-database "$apps_dir" >/dev/null 2>&1 || true

echo
echo "Kuruldu: $bin_dir/postaci"
echo "Menüde: Postacı. Hesapsız denemek için: $bin_dir/postaci --demo"
