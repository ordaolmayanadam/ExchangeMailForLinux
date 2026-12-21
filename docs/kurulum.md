# Kurulum (Fedora)

Paket (Aşama 8) henüz yok. Bu arada uygulama kaynaktan derlenip yalnız o kullanıcıya kurulur. Betik Fedora 45 için yazıldı; KDE Plasma'da da GNOME'da da aynı.

## Kurmak

Depo özel olduğu için indirmeden önce GitHub'da oturum açılır (`sudo dnf install gh`, ardından `gh auth login`). İstenirse depo bir USB bellekle ya da zip olarak da taşınabilir.

```bash
gh repo clone ordaolmayanadam/ExchangeMailForLinux
cd ExchangeMailForLinux
bash tools/fedora-kur.sh
```

Betik şunları yapar:

1. Eksik paketleri `sudo dnf` ile kurar. Derleme için `gcc`, `git`, `pkgconf-pkg-config`, `openssl-devel`, `webkit2gtk4.1-devel` (GTK3 ve libsoup3'ü de getirir) ve `libxdo-devel` gerekir. `rustup` kurulu değilse Fedora'nın `rust` ve `cargo` paketleri de kurulur. sudo parolasını kullanıcı kendisi girer.
2. `cargo build --release --locked -p postaci-app` ile derler. İlk derleme birkaç dakika sürer.
3. Programı `~/.local/bin/postaci` olarak kurar.
4. Uygulamanın simgesini (Windows sürümününki) `~/.local/share/icons/hicolor/scalable/apps/postaci.svg` olarak kurar ve uygulama menüsüne `~/.local/share/applications/postaci.desktop` kaydını yazar. Kaydın adı pencerenin kimliğiyle (Wayland app_id `postaci`) aynıdır; görev çubuğu simgeyi bu eşleşmeyle bulur. Kayıt yoksa (ör. uygulama yalnız `cargo run` ile açılmışsa) görev çubuğunda Wayland'ın genel "W" simgesi görünür.

Güncellemek için depoda `git pull` yapılır ve betik yeniden çalıştırılır. Kaldırmak için yukarıdaki iki dosya silinir. Ayarlar `~/.config/postaci`, tanılama günlüğü `~/.local/state/postaci`, geçici dosyalar `~/.cache/postaci` altında kalır.

Önce Exchange'e bağlanmadan denemek için örnek posta kutusu açılabilir:

```bash
~/.local/bin/postaci --demo
```

## Bilinenler

- **Parolayı hatırla:** parola Secret Service üzerinden saklanır. GNOME'da bunu GNOME Anahtarlığı sağlar. KDE'de KWallet sağlar; bunun için Sistem Ayarları'nda KWallet açık olmalı ve Secret Service arayüzüne izin vermeli. Secret Service yoksa oturum açma ekranındaki "Parolayı hatırla" kutusu kapalı gelir ve nedenini yazar. Uygulama çalışmaya devam eder, yalnız her açılışta parola sorulur.
- **Pencere düğmeleri:** uygulama kendi başlık çubuğunu çizer. Düğmelerin yeri ve sırası masaüstünün `button-layout` ayarından okunur; KDE bu ayarı GTK ayarlarıyla birlikte yazar.
- **Boş ya da donuk pencere:** bazı ekran kartı sürücülerinde (özellikle NVIDIA'nın kendi sürücüsünde) WebKitGTK boş bir pencere gösterebilir. Bu durumda program şöyle açılır:

  ```bash
  WEBKIT_DISABLE_DMABUF_RENDERER=1 ~/.local/bin/postaci
  ```

- **Derleyici:** Fedora'nın Rust paketi projeyi derlemeye yetmezse (hata `rustc` sürümünü söyler), `rustup` kurulur ve betik yeniden çalıştırılır. rustup varsa betik onu kullanır.
- **Eksik özellikler:** ayarlar sayfası (Aşama 6), bildirimler ve sistem tepsisi (Aşama 7), yazdırma ve paket (Aşama 8).
- **Denenmemiş:** gerçek sunucu denetimleri Aşama 2–5 için hâlâ bekliyor. Bu betik gerçek bir Fedora makinesinde henüz çalıştırılmadı.
