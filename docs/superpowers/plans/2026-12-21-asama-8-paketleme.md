# Aşama 8: Paketleme — plan

Tasarım: `docs/superpowers/specs/2026-12-21-asama-8-paketleme-design.md` (onaylandı 2026-12-21). Dal `asama-8`. Küçük işler (Windows'un `b5bcf5c`'si, bildirim göndereni, ad geri alma, "ve n kişi daha" bağlantısı) bu dalda bitti.

Her görev TDD ile yapılır: önce test, kırmızı görülür, sonra kod. Her görevden sonra `cargo test --workspace --all-targets` ve clippy temiz olur.

## Görev 1: Sürüm ve `--version`

- `workspace.package.version = "1.0.0"`; crate'ler `version.workspace = true`.
- `args.rs`: `--version` sürümü yazar (`Postacı 1.0.0`) ve pencere açmadan çıkar. Test: argüman ayrıştırma.

## Görev 2: Uygulama kimliği

- `postaci_core::app_info::APP_ID = "io.github.ordaolmayanadam.Postaci"`; `window::APP_ID`, tek örnek adı ve D-Bus yolu bundan gelir.
- GTK program adı, bildirim `desktop-entry` ipucu ve oturum açılışı dosyasının adı kimliğe geçer.
- Oturum açılışı: eski `postaci.desktop` varsa durumu okunurken yenisine taşınır; açık olduğu yeni dosyada da açık kalır.
- Testler:
  - kimliğin her yerde aynı olduğu,
  - eski autostart dosyasının taşındığı,
  - bildirim ipucu.

## Görev 3: Ortak paket dosyaları

- `packaging/io.github.ordaolmayanadam.Postaci.desktop`: `Exec=@EXEC@` yer tutucusuyla; RPM, AppImage ve kurulum betiği kendi yolunu yazar.
- `packaging/io.github.ordaolmayanadam.Postaci.metainfo.xml`.
- Testler (`postaci-app`, dosyalar `include_str!` ile okunur):
  - dosya adları ve içerikteki kimlik,
  - `Categories=Network;Email;`,
  - `StartupWMClass` = kimlik,
  - metainfo'daki sürüm = `CARGO_PKG_VERSION`.
- `desktop-file-validate` ve `appstreamcli validate --no-net` bu makinede elle çalıştırılır; iş akışı da çalıştırır.

## Görev 4: AppImage'da çalışırken

- `desktop::appimage` modülü, saf işlevler:
  - `program(appimage_env, proc_self_exe)`: yeniden başlatma ve oturum açılışı için kalıcı yol.
  - `entry_needed(existing, appimage)`: masaüstü kaydının yazılıp yazılmayacağı.
  - `entry_text(appimage)`: kaydın metni (Görev 3'teki dosyadan).
- Açılışta `APPIMAGE` varsa kayıt ve simge `~/.local/share` altına yazılır.
- `--remove-desktop-entry`: kaydı ve simgeyi siler, çıkar.
- `restart.rs` ve `autostart.rs` `program()`'ı kullanır.
- Testler: geçici klasörde, sahte ortamla.

## Görev 5: Geliştirici kurulumu

- `tools/fedora-kur.sh`:
  - masaüstü dosyasını `packaging/`'den, kimlik adıyla kurar;
  - simgeyi kimlik adıyla kurar;
  - eski `~/.local/share/applications/postaci.desktop` ve `~/.local/share/icons/hicolor/scalable/apps/postaci.svg` dosyalarını siler.
- Var olan test (`window.rs`: kurulum adları) yeni adlara göre güncellenir; önce kırmızı.

## Görev 6: RPM

- `packaging/rpm/postaci.spec`: önceden derlenmiş ikiliyi ve ortak dosyaları kurar; `%check` içinde `desktop-file-validate` ve `appstreamcli validate --no-net`.
- `packaging/rpm/build.sh`: `cargo build --release --locked`, kaynak klasörünü hazırlar, `rpmbuild -bb`. Çıktı `out/`'a.
- Bu makinede sınanabilir (indirme gerekmez): betik çalıştırılır, `rpm -qlp` ve `rpm -qp --requires` okunur. Kurulmaz.

## Görev 7: AppImage betiği

- `packaging/appimage/build.sh` (Ubuntu 22.04 içindir; bu makinede çalıştırılmaz):
  - `linuxdeploy` ve `linuxdeploy-plugin-gtk`'yı sabit sürümden indirir, SHA-256'larını denetler;
  - AppDir'i kurar: ikili, masaüstü dosyası (`Exec=postaci`), simge, metainfo;
  - WebKitGTK yardımcı klasörünü kopyalar ve kütüphanedeki `/usr` yolunu `././` ile değiştirir;
  - `AppRun` kancası çalışma klasörünü AppDir'e alır;
  - `linuxdeploy --plugin gtk --output appimage`.
- `packaging/appimage/smoke.sh`: temiz kapta `--appimage-extract-and-run --demo`, Xvfb, süreç ağacı denetimi.

## Görev 8: İş akışı

- `.github/workflows/paket.yml`:
  - `rpm` (`fedora:45` kabında) → `rpm-dene` (temiz `fedora:45`: `dnf install`, `postaci --version`);
  - `appimage` (`ubuntu-22.04`) → `appimage-dene` (temiz kap, `smoke.sh`);
  - `surum` (yalnız `v*` etiketinde): paketler ve `SHA256SUMS` sürüm sayfasına.
- Tetikleyiciler: `workflow_dispatch`, `v*` etiketi. Ayrıca `packaging/**`, iş akışının kendisi ve `Cargo.lock` değişen PR'lar; böylece paketleme PR'da sınanır. Sürüm sayfası yalnız etiketle.
  - Not: tasarım "PR'larda çalışmaz" diyordu. Elle başlatma ancak iş akışı main'e girince mümkün olduğundan PR tetikleyicisi eklenir. Bu değişiklik `kararlar.md`'ye yazılır.
- Dal gönderilip PR açılınca iş akışı çalışır; kırmızıysa düzeltilir, yeşil olana dek.

## Görev 9: Belgeler

- `docs/kurulum.md`: RPM ve AppImage kurulumu; AppImage'ın kaydı ve `--remove-desktop-entry`; geliştirici kurulumu.
- README: kurulum satırı ve sürüm.
- `docs/gelistirme.md`: Aşama 8 bölümü (iş akışı, denemeler, kullanıcının kontrol listesi).
- `CLAUDE.md`: durum, komutlar.
- `docs/kararlar.md`: alınan kararlar.

## Görev 10: Son inceleme ve PR

- Taze bir gözden geçirici bütün dalı inceler. Önemli bulgular tek turda, kırmızıdan yeşile düzeltilir.
- PR açılır; birleştirmeyi kullanıcı yapar.
- Birleştikten sonra kullanıcı onaylarsa `v1.0.0` etiketi gönderilir. Sürüm sayfası oluşunca paketler, kullanıcının izniyle `~/inbox/` altına indirilir.

## Kullanıcının denemesi (kontrol listesi, `gelistirme.md`)

- RPM: `sudo dnf install ./postaci-1.0.0-1.fc45.x86_64.rpm`; menüden açılıyor, görev çubuğu simgesi, bildirim ve tepsi, oturum açılışı.
- AppImage: çalıştırılabilir yapıp açmak; menü kaydı oluşuyor; yeniden başlatma; `--remove-desktop-entry`.
- Geliştirici kurulumundan geçiş: eski menü kaydı gidiyor, ayarlar ve parola yerinde.
