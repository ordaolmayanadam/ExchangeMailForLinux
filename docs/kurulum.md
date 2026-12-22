# Kurulum

Postacı üç tür paketle gelir. Hepsini GitHub Actions derler (`.github/workflows/paket.yml`), temiz kaplarda kurup dener ve [sürüm sayfasına](https://github.com/ordaolmayanadam/ExchangeMailForLinux/releases) koyar. Paketler oradan tarayıcıyla da indirilebilir.

| Paket | Nerede | Kurulduğu yer |
|---|---|---|
| RPM | Fedora 44 (`.fc44`) ve Fedora 45 (`.fc45`); her sürümün kendi paketi | `/usr/bin/postaci`, menü kaydı ve simge sistem genelinde |
| deb | Debian 12 ve 13, Ubuntu 24.04 (amd64) | `/usr/bin/postaci`, menü kaydı ve simge sistem genelinde |
| AppImage | glibc'si en az Ubuntu 22.04'ünkü olan her x86_64 dağıtım | kurulmaz; dosya nerede duruyorsa oradan çalışır |

Paketleri indirmek ve doğrulamak için (`1.1.0` yerine sürüm):

```bash
gh release download v1.1.0 -R ordaolmayanadam/ExchangeMailForLinux -D ~/Downloads/postaci
cd ~/Downloads/postaci
sha256sum -c SHA256SUMS
```

## RPM (Fedora)

```bash
sudo dnf install ./postaci-1.1.0-1.fc45.x86_64.rpm   # Fedora 44'te: ./postaci-1.1.0-1.fc44.x86_64.rpm
```

Fedora sürümünün kendi paketi kurulur; öteki sürümün paketi başka kütüphane sürümleri ister ve kurulmaz.

dnf, WebKitGTK gibi gerekenleri kendisi kurar. Daha önce `tools/fedora-kur.sh` ile kurulduysa, menüde iki Postacı görünmesin diye önce o kurulumun dosyaları silinir. 1.0.0'dan önceki kurulumlarda bunlar eski adlarıyla da durur:

```bash
rm -f ~/.local/bin/postaci \
  ~/.local/share/applications/io.github.ordaolmayanadam.Postaci.desktop ~/.local/share/applications/postaci.desktop \
  ~/.local/share/icons/hicolor/scalable/apps/io.github.ordaolmayanadam.Postaci.svg ~/.local/share/icons/hicolor/scalable/apps/postaci.svg
```

Postacı uygulama menüsünde görünür. Güncellemek için yeni RPM aynı komutla kurulur. Kaldırmak için `sudo dnf remove postaci` kullanılır.

## deb (Debian, Ubuntu)

```bash
sudo apt install ./postaci_1.1.0-1_amd64.deb
```

apt gerekenleri kendisi kurar. Güncellemek için yeni deb aynı komutla kurulur. Kaldırmak için `sudo apt remove postaci` kullanılır.

## AppImage

```bash
chmod +x Postaci-1.1.0-x86_64.AppImage
./Postaci-1.1.0-x86_64.AppImage
```

- **Menü kaydı:** ilk açılışta uygulama kendi menü kaydını ve simgesini kullanıcının klasörüne koyar: `~/.local/share/applications/io.github.ordaolmayanadam.Postaci.desktop` ve `~/.local/share/icons/hicolor/scalable/apps/`. Kayıt AppImage'ın bulunduğu yeri gösterir. Dosya taşınınca bir sonraki açılışta kayıt da güncellenir.
- **Kayıt yazılmayan durumlar:** RPM ya da deb kuruluysa ya da `tools/fedora-kur.sh` ile kurulmuşsa kayıt yazılmaz; onların kaydına dokunulmaz. AppImage denendikten sonra RPM kurulursa, AppImage'ın eski kaydı bir sonraki AppImage açılışında silinir; hemen silmek için `--remove-desktop-entry` kullanılır.
- **Kaldırmak:** önce `./Postaci-1.1.0-x86_64.AppImage --remove-desktop-entry` çalıştırılır; menü kaydını ve simgeyi siler. Ardından dosyanın kendisi silinir.
- **Güncellemek:** eski dosya yenisiyle değiştirilir.
- **FUSE:** AppImage kendini FUSE ile bağlar; masaüstü dağıtımlarında bu genelde kuruludur. FUSE yoksa:
  - Bir kez çıkarılır: `./Postaci-1.1.0-x86_64.AppImage --appimage-extract`, ardından `squashfs-root/AppRun` ile açılır. Yeniden başlatma da `AppRun` ile yapılır. Menü kaydı bu durumda yazılmaz.
  - `--appimage-extract-and-run` yalnız bir kerelik deneme içindir. Bu kipte yeniden başlatma, oturum açılışında başlatma ve ikinci açılış çalışmayabilir: çıkarılan klasör ilk süreç kapanınca silinir.

## Kaynaktan (geliştirici kurulumu)

Paket beklemeden son kodu denemek için uygulama kaynaktan derlenip yalnız o kullanıcıya kurulur. Betik Fedora 45 için yazıldı.

```bash
gh repo clone ordaolmayanadam/ExchangeMailForLinux
cd ExchangeMailForLinux
bash tools/fedora-kur.sh
```

Betik şunları yapar:

1. **Paketler:** eksikleri `sudo dnf` ile kurar. Derleme için gerekenler:
   - `gcc`, `git`, `pkgconf-pkg-config`, `openssl-devel`;
   - `webkit2gtk4.1-devel` (GTK3 ve libsoup3'ü de getirir) ve `libxdo-devel`;
   - `rustup` kurulu değilse Fedora'nın `rust` ve `cargo` paketleri.

   sudo parolasını kullanıcı kendisi girer.
2. **Derleme:** `cargo build --release --locked -p postaci-app` ile derler. İlk derleme birkaç dakika sürer.
3. **Program:** `~/.local/bin/postaci` olarak kurar.
4. **Simge ve menü kaydı:** simgeyi `~/.local/share/icons/hicolor/scalable/apps/io.github.ordaolmayanadam.Postaci.svg` olarak kurar ve menü kaydını `~/.local/share/applications/io.github.ordaolmayanadam.Postaci.desktop` olarak yazar. Eski adlı `postaci.desktop` ve `postaci.svg` silinir. Kaydın adı pencerenin kimliğiyle (Wayland app_id) aynıdır; görev çubuğu simgeyi bu eşleşmeyle bulur.

Güncellemek için depoda `git pull` yapılır ve betik yeniden çalıştırılır. Kaldırmak için yukarıdaki üç dosya silinir.

Paketleri bu makinede derlemek de mümkün: `packaging/rpm/build.sh` RPM'i `target/paket/` altına koyar. deb betiği (`packaging/deb/build.sh`) Debian 12, AppImage betiği (`packaging/appimage/build.sh`) Ubuntu 22.04 içindir; ikisi Actions'ta çalışır.

## Her kurulumda

- **Klasörler:** ayarlar `~/.config/postaci`, tanılama günlüğü `~/.local/state/postaci`, geçici dosyalar `~/.cache/postaci` altında. Paket kaldırılınca bunlar kalır.
- **Örnek posta kutusu:** Exchange'e bağlanmadan denemek için `postaci --demo` (AppImage'da `./Postaci-….AppImage --demo`) kullanılır.
- **Sürüm:** `postaci --version` sürümü yazar.
- **Yerel ajanlar:** `postaci mcp` takvimi Claude Code gibi ajanlara okutur; önce Ayarlar'dan izin verilir ([ajanlar.md](ajanlar.md)).
- **Oturum açılışında başlatma:** Ayarlar'da açılınca `~/.config/autostart/io.github.ordaolmayanadam.Postaci.desktop` yazılır. O sırada çalışan programı başlatır; AppImage'da AppImage'ın kendisini. Gösterdiği program artık yoksa (AppImage taşındı, kurulum kaldırıldı) bir sonraki açılışta çalışan programa çevrilir.

## Bilinenler

- **Parolayı hatırla:** parola Secret Service üzerinden saklanır. GNOME'da bunu GNOME Anahtarlığı sağlar. KDE'de KWallet sağlar; bunun için Sistem Ayarları'nda KWallet açık olmalı ve Secret Service arayüzüne izin vermeli. Secret Service yoksa oturum açma ekranındaki "Parolayı hatırla" kutusu kapalı gelir ve nedenini yazar. Uygulama çalışmaya devam eder, yalnız her açılışta parola sorulur.
- **Pencere düğmeleri:** uygulama kendi başlık çubuğunu çizer. Düğmelerin yeri ve sırası masaüstünün `button-layout` ayarından okunur; KDE bu ayarı GTK ayarlarıyla birlikte yazar.
- **Boş ya da donuk pencere:** bazı ekran kartı sürücülerinde (özellikle NVIDIA'nın kendi sürücüsünde) WebKitGTK boş bir pencere gösterebilir. Bu durumda program şöyle açılır:

  ```bash
  WEBKIT_DISABLE_DMABUF_RENDERER=1 postaci
  ```

- **Derleyici:** Fedora'nın Rust paketi projeyi derlemeye yetmezse (hata `rustc` sürümünü söyler), `rustup` kurulur ve betik yeniden çalıştırılır. rustup varsa betik onu kullanır.
- **GNOME:** paketler GNOME'da denenmedi; denetimler KDE Plasma'da yapıldı.
- **Fedora 44, Debian ve Ubuntu:** paketler yalnız Actions'ta, temiz kaplarda örnek posta kutusuyla açılarak denendi; bu sistemlerin gerçek masaüstünde denenmedi.
- **Denenmemiş:** gerçek sunucu denetimleri Aşama 2–7 için hâlâ bekliyor (`docs/gelistirme.md`).
