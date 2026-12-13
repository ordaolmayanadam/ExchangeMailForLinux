# Postacı (Linux)

Şirket içi Exchange Server'a EWS ile bağlanan posta, takvim ve kişiler uygulaması Postacı'nın Linux sürümü. Windows sürümü (WinUI 3, .NET) Rust ve Dioxus ile yeniden yazılıyor.

- **İşlevler ve ekran yerleşimleri** Windows sürümüyle aynı.
- **Görünüm** farklı: "Buzul", yani yumuşak renk geçişli bir zemin üstünde buzlu cam paneller. Açık ve koyu tema var.
- **Masaüstleri:** GNOME, KDE Plasma, XFCE, Cinnamon, MATE; Wayland ve X11.
- **Kimlik doğrulama:** NTLM (kanal bağlamayla) ya da Basic. Kerberos ile tek oturum açma yok.

Tasarım belgesi: [docs/superpowers/specs/2026-12-10-postaci-linux-design.md](docs/superpowers/specs/2026-12-10-postaci-linux-design.md). Görsel taslak: [mockups/posta-buzul.html](mockups/posta-buzul.html).

## Durum

Uygulama henüz kullanıma hazır değil.

| Aşama | İçerik | Durum |
|---|---|---|
| 0 | Deneme: WebKitGTK arayüzü, NTLM ve kanal bağlama | Bitti |
| 1 | EWS istemci katmanı (`crates/postaci-ews`) | Bitti, gerçek sunucuda denendi |
| 2 | Arayüz: giriş, posta, takvim, kişiler | Sırada |

## Depo yapısı

```
crates/postaci-ews/   EWS istemcisi: işlemler, HTTP/NTLM taşıyıcısı, Autodiscover, testler
  examples/ews-check  Gerçek sunucu denetimi
spike/                Aşama 0 denemesi (atılabilir, ayrı çalışma alanı)
docs/                 Geliştirme ortamı, C#–Rust eşleşme tablosu, tasarım ve planlar
mockups/              Buzul görünüm taslakları
tools/                WSL kurulumu ve yardımcı betikler
```

## Geliştirme

Geliştirme Windows 11 üstünde WSL 2'de (Ubuntu 24.04) yapılıyor; pencereler WSLg ile görünür. Kurulum ve sorunlar için: [docs/gelistirme.md](docs/gelistirme.md).

Testler (ağa çıkmaz, sahte sunucu ve 127.0.0.1 kullanır):

```bash
cargo test --workspace --all-targets
```

Gerçek bir Exchange sunucusunda deneme (parolayı sorar, hiçbir yere kaydetmez; ekrana yalnız sayılar ve süreler gelir):

```bash
cargo run -p postaci-ews --example ews-check --release            # yalnız okuma
cargo run -p postaci-ews --example ews-check --release -- --yaz   # her adımda onay sorarak yazma
```

C# yöntemleriyle Rust işlevlerinin eşleşmesi: [docs/ews-eslesme.md](docs/ews-eslesme.md).

## Lisans

MIT. Bkz. [LICENSE](LICENSE).
