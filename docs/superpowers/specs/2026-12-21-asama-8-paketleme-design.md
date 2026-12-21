# Aşama 8: Paketleme — tasarım

Tarih: 2026-12-21. Ana tasarımın bölüm 9'daki 8. aşaması ve bölüm 12'de açık bırakılan "paketleme biçimi ve uygulama kimliği" sorusu.

## Amaç

İlk sürüm (1.0.0) iki paketle çıkar:
- **RPM:** Fedora için. Sistemin WebKitGTK'sını kullanır, `dnf` ile kurulur ve kaldırılır.
- **AppImage:** tek dosya, kurulum gerekmez. WebKitGTK içinde gelir; başka dağıtımlarda da (Ubuntu 22.04 ve sonrası, Debian 12, Pardus 23) çalışır.

Kullanıcının kararları (2026-12-21):
- AppImage yapılır, yapılabiliyorsa RPM de.
- KDE'deki gerçek masaüstü denemeleri genel olarak sorunsuz.
- GNOME denemesi yapılmaz.
- Aşama 7'den kalan küçük işler bu aşamada yapılır (`docs/kararlar.md`, "Aşama 8").

## Uygulama kimliği

Kimlik `io.github.ordaolmayanadam.Postaci`. Tek örnek D-Bus adı ve arayüzü Aşama 7'den beri bunu kullanıyor; depo da bu GitHub hesabında. Şimdiye dek `postaci` olan her yer bu kimliğe geçer:

| Yer | Şimdi | Aşama 8 |
|---|---|---|
| Wayland `app_id` / X11 sınıfı (`window::APP_ID`, GTK program adı) | `postaci` | `io.github.ordaolmayanadam.Postaci` |
| Masaüstü dosyası, `StartupWMClass` | `postaci.desktop` | `io.github.ordaolmayanadam.Postaci.desktop` |
| Uygulama simgesi (hicolor `apps`) | `postaci.svg` | `io.github.ordaolmayanadam.Postaci.svg` |
| Bildirimlerin `desktop-entry` ipucu | `postaci` | kimlik |
| Oturum açılışı dosyası (`~/.config/autostart`) | `postaci.desktop` | kimlik; eski dosya açıksa yenisi yazılıp eskisi silinir |
| Komut adı (`/usr/bin`, `~/.local/bin`) | `postaci` | `postaci` (değişmez) |
| Tepsi simgeleri | `postacitray-…-symbolic` | değişmez |

Ayar, önbellek ve durum klasörleri (`~/.config/postaci` vb.) değişmez; var olan ayarlar ve parola olduğu gibi kalır.

## Sürüm

`1.0.0`: Windows sürümünün paket sürümü de 1.0.0. Bütün crate'lerin sürümü çalışma alanından (`workspace.package.version`) gelir. Hakkında sayfası sürümü zaten `CARGO_PKG_VERSION`'dan okuyor.

## Ortak dosyalar (`packaging/`)

- `io.github.ordaolmayanadam.Postaci.desktop`: menü kaydı.
  - `Categories=Network;Email;` (Aşama 7'den kalan uyarı: `Office` ikinci ana kategoriydi).
  - `Exec` yerine paket kendi yolunu yazar: RPM `/usr/bin/postaci`, AppImage kendi dosyasının yolu (`APPIMAGE`), geliştirici kurulumu `~/.local/bin/postaci`.
  - `desktop-file-validate` uyarısız geçer.
- `io.github.ordaolmayanadam.Postaci.metainfo.xml`: AppStream kaydı. Ad, özet, açıklama, lisans (MIT), sürüm notu. Discover bunu gösterir; AppImage araçları da ister. `appstreamcli validate --no-net` ile denetlenir.
- Simge: `crates/postaci-app/assets/icons/postaci.svg`, kimlik adıyla kurulur.

## Nerede derlenir: GitHub Actions

Paketler bu makinede değil, GitHub Actions'ta derlenir (kullanıcının kararı, 2026-12-21). Bu makineye derleme için hiçbir şey indirilmez. İş akışı `.github/workflows/paket.yml`:

- **Elle başlatma** (`workflow_dispatch`): iki paket derlenir, denenir ve iş akışının ekleri (artifact) olarak kalır.
- **Sürüm etiketi** (`v*`, ör. `v1.0.0`): aynısı, ardından paketler ve SHA-256 dosyası bir GitHub sürüm sayfasına konur.
  - Depo özel olduğu için sürüm sayfası da yalnız depo sahibine görünür.
  - Etiketi kullanıcı onaylayınca Claude gönderir.
- İş akışı yalnız sürüm sayfası için `contents: write` izni alır; PR'larda çalışmaz. Mevcut CI (test ve clippy) olduğu gibi kalır.
- Süre tahmini her çalışmada 15–25 dakika. Özel depoda bu, hesabın aylık ücretsiz Actions dakikasından düşer.

## RPM

- `packaging/rpm/postaci.spec`. Actions'ta `fedora:45` kabında derlenir: Fedora'nın paketleriyle (`webkit2gtk4.1-devel` vb.) ve rustup ile `stable` derleyiciyle `cargo build --release --locked`, sonra `rpmbuild -bb`. Çıktı `postaci-1.0.0-1.fc45.x86_64.rpm`.
- İçerik:
  - `/usr/bin/postaci`
  - masaüstü dosyası
  - metainfo
  - simge
  - `LICENSE`
- Bağımlılıklar (`webkit2gtk4.1`, `gtk3`, `libsoup3`, `openssl-libs`, `libxdo`) `rpmbuild`'in ikili inceleme adımından kendiliğinden çıkar. Tepsi ve bildirim çalışma anında D-Bus ile konuştuğu için ek paket istemez.
- Kaynak RPM yapılmaz: ikili, depodaki kilitli bağımlılıklarla (`Cargo.lock`) kapta derlenir. Paket Fedora 45 ve sonrası içindir.
- Kurulum `sudo dnf install ./postaci-….rpm`; parolayı kullanıcı girer.

## AppImage

### Derleme ortamı

- Actions'ın `ubuntu-22.04` makinesinde derlenir. AppImage'ın çalıştığı en eski sistemi derlendiği sistemin glibc'si belirler: 22.04'ün glibc 2.35'i Debian 12, Pardus 23 ve Ubuntu 22.04 ve sonrasını kapsar.
- apt ile `libwebkit2gtk-4.1-dev`, `libxdo-dev` ve `libssl-dev`; derleyici `stable`, CI'daki gibi. Çıktı `Postaci-1.0.0-x86_64.AppImage`.

### İçerik ve WebKitGTK

- Paketi `linuxdeploy` ve `linuxdeploy-plugin-gtk` kurar. İş akışı ikisini belli bir sürümden indirir ve SHA-256 özetlerini denetler. Paketlemenin adımları bir betikte durur (`packaging/appimage/build.sh`), iş akışı yalnız onu çağırır. GTK, WebKitGTK, libsoup ve bağımlılıkları paketin içine konur. Grafik sürücüleri (Mesa, libGL, libdrm), glibc ve D-Bus'ın kendisi dışarıda kalır; bunlar `linuxdeploy`'un dışlama listesiyle sistemden gelir.
- WebKitGTK yardımcı süreçlerini (`WebKitWebProcess`, `WebKitNetworkProcess`) derlendiği sabit yolda (`/usr/lib/x86_64-linux-gnu/webkit2gtk-4.1`) arar. Tauri'nin AppImage'larının yaptığı gibi:
  - bu klasör paketin içine kopyalanır,
  - kütüphanedeki `/usr` yolu aynı uzunlukta `././` ile değiştirilir,
  - `AppRun` çalışma klasörünü paketin köküne alır.

  Uygulama hiçbir yerde göreli yol kullanmadığı için bunun bir yan etkisi yok. Bu yöntemin işe yaradığı ayrıca sınanır (aşağıda, "Doğrulama").
- Boyut tahmini 120–180 MB.

### Uygulamadaki değişiklikler

AppImage çalışırken uygulamanın kendi dosyası (`/proc/self/exe`) geçici bir bağlama noktasındadır ve uygulama kapanınca kaybolur. Paketin kalıcı yolu `APPIMAGE` ortam değişkenindedir. Bu yüzden:
- **Yeniden başlatma** `APPIMAGE`'ı çalıştırır. Aksi halde yeni süreç, eskisi kapanınca kaybolan dosyalardan çalışır.
- **Oturum açılışı dosyası** `Exec=` olarak `APPIMAGE`'ı yazar.
- **Masaüstü kaydı:** AppImage açıldığında kullanıcının `~/.local/share/applications` klasörüne kimlik adlı bir masaüstü dosyası, `~/.local/share/icons/hicolor` altına da simge koyar.
  - Bu kayıt olmadan görev çubuğu simgeyi, bildirimler de uygulamanın adını bulamaz.
  - Dosya yalnız yoksa ya da başka bir AppImage yolunu gösteriyorsa yazılır.
  - AppImage silinince kayıt kalır; `Postaci-….AppImage --remove-desktop-entry` kaydı ve simgeyi siler.
  - RPM ya da geliştirici kurulumu (`APPIMAGE` yok) bu adımı hiç yapmaz.

Her biri saf bir işlevle yazılır ve sahte ortamla test edilir.

## Geliştirici kurulumu (`tools/fedora-kur.sh`)

Kalır; yeni kimlik adlarıyla kurar. Daha önce kendi kurduğu `postaci.desktop` ve `postaci.svg` dosyalarını siler (yalnız bu iki dosya, tam yollarıyla). Ortak masaüstü dosyasını `packaging/` altından alır.

## İndirilecekler

Bu makineye derleme için hiçbir şey indirilmez. Actions kendi makinesine şunları indirir: Ubuntu ve Fedora paketleri, `fedora:45` kap görüntüsü, Rust derleyicisi, `linuxdeploy` ve GTK eklentisi.

Bu makineye inen tek şey, kullanıcının denemesi için iki paket olur (`gh run download` ya da sürüm sayfasından). Claude bunları yalnız kullanıcı izin verince `~/inbox/` altına indirir.

## Doğrulama

- Birim testleri:
  - masaüstü dosyasının ve metainfo'nun içeriği,
  - kimliğin her yerde aynı olduğu,
  - `APPIMAGE` varken yeniden başlatma ve oturum açılışı yolu,
  - masaüstü kaydının ne zaman yazıldığı.
- Yeni dosyalar için `desktop-file-validate` ve `appstreamcli validate --no-net`; iş akışı ikisini de çalıştırır.
- **RPM** (iş akışında):
  - `rpm -qlp` ile içerik ve `rpm -qp --requires` ile bağımlılıklar denetlenir.
  - Ardından ayrı, temiz bir `fedora:45` kabında `dnf install` ile kurulur; bağımlılıkların çözüldüğü ve `postaci --version`'un çalıştığı görülür.
- **AppImage** (iş akışında): WebKitGTK yüklü olmayan temiz bir kapta `--appimage-extract-and-run --demo` ile, Xvfb ekranında çalıştırılır.
  - Pencerenin açıldığı ve `WebKitWebProcess`'in paketin içinden başladığı süreç ağacından görülür.
  - Böylece derleme makinesinin WebKitGTK'sı bir eksikliği örtemez.
- `postaci --version` eklenir; sürümü yazar ve çıkar (Windows'ta karşılığı yok, paket denemeleri için).
- Pencere sınamaları ve `cargo test` / clippy her zamanki gibi.
- Kullanıcının denemesi:
  - RPM'yi kurup menüden açmak,
  - AppImage'ı çalıştırmak,
  - görev çubuğu simgesi, bildirim ve tepsi.

## Kapsam dışı

- GNOME denemesi (kullanıcının kararı).
- Flatpak, .deb, imzalı paket, kendiliğinden güncelleme.
- Herkese açık dağıtım; depo özel kalır.
