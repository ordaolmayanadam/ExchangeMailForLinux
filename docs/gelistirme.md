# Geliştirme ortamı

Postacı Linux, Windows 11 üstünde **WSL 2** (Ubuntu 24.04) içinde derlenir ve denenir. Pencereler WSLg ile Windows masaüstünde görünür.

## Kurulum

PowerShell'den bir kez (gerekirse sonra yeniden) çalıştırın:

```powershell
wsl -d Ubuntu -- bash /mnt/d/dev/code/ExchangeMailForLinux/tools/wsl-setup.sh
```

Betik şunları yapar:

- WebKitGTK 4.1, GTK 3 ve diğer geliştirme paketlerini kurar. `sudo` parolası sorulur.
- Rust'ı kurar ya da günceller.
- Dioxus CLI'yi (`dx`) kurar.
- `~/.profile`'a (`~/.zshrc` varsa oraya da) `CARGO_TARGET_DIR` ve `~/.cargo/bin` yolunu ekler. zsh `~/.profile`'ı okumaz.

Sonunda sürümleri yazar. WebKitGTK 2.40'tan eskiyse hata verir.

## Depo ve derleme çıktısı

Depo Windows diskinde durur; WSL'den yolu `/mnt/d/dev/code/ExchangeMailForLinux`.

`/mnt/d` üstünde derleme çok yavaştır. Bu yüzden derleme çıktısı WSL'in kendi diskinde tutulur: `CARGO_TARGET_DIR=$HOME/.cache/postaci-target`. Kurulum betiği bunu `~/.profile`'a yazar, yani `bash -l` ile açılan kabuklarda geçerlidir.

## Deneme (Aşama 0)

```bash
cd /mnt/d/dev/code/ExchangeMailForLinux/spike
cargo test                               # bütün deneme testleri
cargo run -p ui-spike --release          # arayüz denemesi (pencere WSLg'de açılır)
cargo run -p ews-probe --release -- --check-epa   # Exchange bağlantı denemesi
```

`ews-probe` EWS adresini, e-postayı, kullanıcı adını ve parolayı sorar. Parola ekranda görünmez, hiçbir yere yazılmaz. Program yalnızca sayıları ve sunucu sürümünü gösterir. Parola reddedilirse yeniden denemez.

Sonuçlar (2026-12-11, WSL):

- `cargo test`: geçti. Arayüz denemesi WSLg'de açıldı ve çizildi.
- `ews-probe --check-epa`: Exchange 15.2.2562.58 (`V2017_07_11`), NTLM, durum sırası 401 → 401 → 200. Kanal bağlaması gönderildi. Genişletilmiş Koruma kapalı: kanal bağlamasız istek de kabul edildi. FindItem aynı bağlantıda, kimlik yeniden sorulmadan çalıştı.
- Süreler: el sıkışma 37 / 33 / 99 ms, FindItem 80 ms.

### Sorunlar

- **Pencere açılmıyor ya da boş kalıyor:** önce `WEBKIT_DISABLE_DMABUF_RENDERER=1`, olmazsa ek olarak `WEBKIT_DISABLE_COMPOSITING_MODE=1` ile çalıştırın.
- **Sunucu sertifikası güvenilmiyor:** kurumun kök sertifikasını (`.crt`, PEM) `/usr/local/share/ca-certificates/` içine kopyalayın, sonra `sudo update-ca-certificates` çalıştırın.

## WSL hazır değilken Windows'ta derleme

Arayüz denemesi Windows'ta da derlenir (Visual Studio C++ araçları ve WebView2 gerekir):

```powershell
cd spike; cargo test -p ui-spike; cargo run -p ui-spike --release -- --liste --kaydir
```

Seçenekler: `--liste`, `--govde` (açılış sekmesi), `--koyu`, `--duz`, `--kaydir` (listeyi kendiliğinden kaydırır, kare/sn için).
Windows görüntüsü yalnızca ön denetimdir; ölçümler ve son karar WSLg'deki WebKitGTK ile verilir.
Gömülü (`cid:`) resimler Windows'ta görünmez: WebView2 `postaci://cid/...` biçimini eşlemez.

WSL'de bağlantı işleyicisini denemek için tarayıcı yerine `echo` kullanın; açılan adres terminale yazılır:

```bash
BROWSER=echo cargo run -p ui-spike --release -- --govde
```

## Aşama 1: EWS istemcisi

Aşama 1 komutları depo kökünden çalışır. `spike/` ayrı bir çalışma alanıdır; orada `postaci-ews` bulunmaz.

```bash
cd /mnt/d/dev/code/ExchangeMailForLinux
cargo test -p postaci-ews                 # sahte sunucu ve 127.0.0.1 testleri; ağa çıkmaz
```

C# yöntemleriyle Rust işlevlerinin ve testlerin eşleşmesi: [ews-eslesme.md](ews-eslesme.md).

Windows'ta `ring` (TLS) C derleyicisi ister. Visual Studio 18 kurulumunda MSVC başlık dosyaları eksikse komutları VS 2022 Build Tools ortamında çalıştırın:

```powershell
cmd /c '"C:\Program Files (x86)\Microsoft Visual Studio\2022\BuildTools\Common7\Tools\VsDevCmd.bat" -arch=x64 -host_arch=x64 && cargo test -p postaci-ews'
```

### Aşama 1 gerçek sunucu denetimi

```bash
cargo run -p postaci-ews --example ews-check --release            # yalnız okuma
cargo run -p postaci-ews --example ews-check --release -- --yaz   # her adımda onay sorarak yazma
```

Program e-postayı, kullanıcı adını ve parolayı sorar. Parola ekranda görünmez ve hiçbir yere yazılmaz; reddedilirse yeniden denenmez. Sunucu yanıt verdiğinde e-posta, kullanıcı adı ve EWS adresi `~/.config/postaci/ews-check.conf` dosyasına (yalnız sizin okuyabileceğiniz biçimde) kaydedilir; sonraki çalıştırmada köşeli parantez içinde önerilir, Enter ile kabul edilir. Parola kaydedilmez. Önce Autodiscover denenir, bulunamazsa EWS adresi sorulur. Ekrana her adımın yalnızca süresi, sayılar ve hata türü gelir. `--yaz` yalnızca kendi oluşturduğu öğelere dokunur: kendinize bir ileti, bir taslak, katılımcısız bir randevu ve bir kişi. Otomatik yanıt yalnızca okunur.

Sonuçlar (adres, ad, konu yazılmaz):

Yalnız okuma, 2026-12-11, WSL, Exchange 15.2:

- İlk denemede iki hata çıktı, ikisi de düzeltildi. Biri aktarımdaydı: gövdesiz el sıkışma adımlarında `Content-Length` yoktu, IIS 411 verip bağlantıyı kapattı. Öbürü denetim programındaydı: `get_folder_counts` gerçek klasör kimlikleri yerine sabit adlarla çağrılmıştı, boş döndü.
- Sonra bütün adımlar geçti. Autodiscover 229 ms, klasör ağacı 342 ms; okuma işlemleri çoğunlukla 60–85 ms; arama (`"test"`) 530 ms, dizin araması 440 ms.
- Akış aboneliği kuruldu, bir dakika bağlantı kopmadan dinlendi.

Yazma adımları (`--yaz`), aynı gün: hepsi geçti. Kendine ileti gönderme 218 ms; taslak kaydetme ve kalıcı silme 87 / 72 ms; randevu oluşturma, taşıma, silme 164 / 88 / 111 ms; kişi oluşturma, değiştirme, silme 269 / 98 / 56 ms. Gönderilen deneme iletisi dışında oluşturulan her şey silindi.
