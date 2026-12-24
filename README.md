# Postacı (Linux)

Şirket içi Exchange Server'a EWS ile bağlanan posta, takvim ve kişiler uygulaması Postacı'nın Linux sürümü. Windows sürümü (WinUI 3, .NET) Rust ve Dioxus ile yeniden yazılıyor.

![Postacı'nın posta sayfası, sol yarısı açık, sağ yarısı koyu temada](docs/resimler/postaci.png)

- **İşlevler ve ekran yerleşimleri** Windows sürümüyle aynı.
- **Görünüm** farklı: "Buzul", yani yumuşak renk geçişli bir zemin üstünde buzlu cam paneller. Açık ve koyu tema var.
- **Masaüstleri:** GNOME, KDE Plasma, XFCE, Cinnamon, MATE; Wayland ve X11.
- **Kimlik doğrulama:** NTLM (kanal bağlamayla) ya da Basic. Kerberos ile tek oturum açma yok.

Tasarım belgesi: [docs/superpowers/specs/2026-12-10-postaci-linux-design.md](docs/superpowers/specs/2026-12-10-postaci-linux-design.md). Görsel taslak: [mockups/posta-buzul.html](mockups/posta-buzul.html).

## Durum

| Aşama | İçerik | Durum |
|---|---|---|
| 0 | Deneme: WebKitGTK arayüzü, NTLM ve kanal bağlama | Bitti |
| 1 | EWS istemci katmanı (`crates/postaci-ews`) | Bitti, gerçek sunucuda denendi |
| 2 | Kabuk, oturum açma, posta okuma (`postaci-core`, `postaci-app`, `--demo`) | Bitti; gerçek sunucu denetimi bekliyor |
| 3 | Yazma penceresi: yeni ileti, yanıt, iletme, taslak, ekler, alıcı uyarıları | Bitti; gerçek sunucu denetimi bekliyor |
| 4a | Takvim: hafta, gün ve ay görünümü, ayrıntı, yanıt, silme; okuma bölmesinde toplantı şeridi | 4a bitti; gerçek sunucu denetimi bekliyor |
| 4b | Takvime yazmak: etkinlik diyaloğu, yeni etkinlik, düzenleme, sürükleyerek taşıma, uygunluk | 4b bitti; gerçek sunucu denetimi bekliyor |
| 5 | Kişiler: Kişiler sayfası, kişi diyaloğu, kişi kartı | Bitti; gerçek sunucu denetimi bekliyor |
| 6 | Ayarlar: sekiz bölüm, arama, otomatik yanıtlar, renk takımı düzenleyicisi, yazı tipleri, oturumu kapatma | Bitti; gerçek sunucu denetimi bekliyor |
| 7 | Masaüstü uyumu: bildirimler, anımsatıcılar, tepsi, rozet, tek örnek, oturum açılışında başlatma, yazdırma | Bitti; gerçek masaüstü ve sunucu denetimi bekliyor |
| 8 | Paketleme: RPM (Fedora 45) ve AppImage, GitHub Actions'ta derlenip temiz kapta denenir; sürüm 1.0.0 | Bitti; paketlerin kullanıcı denetimi bekliyor |
| 9a | Yerel ajanlar takvimi okuyabilir (`postaci mcp`, izinle); sürüm 1.1.0 | Bitti; gerçek hesapla deneme bekliyor |
| 9b | Plasma 6 için panel aracı: saat, takvim ve Postacı etkinlikleri (izinle); sürüm 1.2.1 | Bitti; kullanıcı denemesi bekliyor |

## Depo yapısı

```
crates/postaci-ews/   EWS istemcisi: işlemler, HTTP/NTLM taşıyıcısı, Autodiscover, testler
  examples/ews-check  Gerçek sunucu denetimi
crates/postaci-core/  Görünüm modelleri, biçimlendirme, metinler (Dioxus'a bağlı değil)
crates/postaci-demo/  Exchange'siz örnek posta kutusu (--demo)
crates/postaci-app/   Dioxus masaüstü arayüzü; `postaci` programı
plasma/               Panel aracı (QML) ve sınamaları
spike/                Aşama 0 denemesi (atılabilir, ayrı çalışma alanı)
docs/                 Geliştirme ortamı, C#–Rust eşleşme tablosu, tasarım ve planlar
mockups/              Buzul görünüm taslakları
packaging/            Masaüstü kaydı, AppStream kaydı, RPM ve deb tarifleri, AppImage betikleri
tools/                Fedora kurulumu, metin ve simge üreteçleri
```

## Kurulum

Fedora 44 ve 45 için RPM, Debian 12, 13 ve Ubuntu 24.04 için deb, diğer dağıtımlar için AppImage; hepsi GitHub'daki sürüm sayfasında. Kurulum, doğrulama ve kaynaktan derleme: [docs/kurulum.md](docs/kurulum.md).

## Yerel ajanlar

Ayarlar'dan izin verilirse Claude Code gibi yerel ajanlar takvimi okuyabilir; erişim kapalı gelir ve salt okunurdur. Bağlamak, ne verildiği ve sınırları: [docs/ajanlar.md](docs/ajanlar.md).

## Panel aracı

KDE Plasma 6'da saatin yerine konabilen bir araç: saat, ay takvimi, günün etkinlikleri ve sıradaki toplantı. Etkinlikler Ayarlar'dan izin verilince görünür: [docs/panel-araci.md](docs/panel-araci.md).

## Geliştirme

Geliştirme Fedora 45 KDE Plasma'da (Wayland) yapılıyor; başlangıçta Windows 11 üstünde WSL 2'deydi. Kurulum ve sorunlar için: [docs/gelistirme.md](docs/gelistirme.md).

Uygulamayı Exchange olmadan, örnek posta kutusuyla açmak:

```bash
cargo run -p postaci-app --release -- --demo
```

Testler (ağa çıkmaz, sahte sunucu ve 127.0.0.1 kullanır):

```bash
cargo test --workspace --all-targets
```

Gerçek bir Exchange sunucusunda deneme (parolayı sorar, hiçbir yere kaydetmez; ekrana yalnız sayılar ve süreler gelir):

```bash
cargo run -p postaci-ews --example ews-check --release            # yalnız okuma
cargo run -p postaci-ews --example ews-check --release -- --yaz   # her adımda onay sorarak yazma
```

C# yöntemleriyle Rust işlevlerinin eşleşmesi: [docs/ews-eslesme.md](docs/ews-eslesme.md) (EWS) ve [docs/core-eslesme.md](docs/core-eslesme.md) (görünüm modelleri).

## Lisans

MIT. Bkz. [LICENSE](LICENSE).

Arayüz yazı tipi Plus Jakarta Sans uygulamayla birlikte gelir; SIL Open Font License 1.1 ile dağıtılır: [crates/postaci-app/assets/fonts/OFL.txt](crates/postaci-app/assets/fonts/OFL.txt).
