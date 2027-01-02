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

## Aşama 2: Kabuk, oturum açma, posta okuma

```bash
cargo run -p postaci-app --release                       # gerçek hesap: oturum açma ekranı
cargo run -p postaci-app --release -- --demo             # örnek posta kutusu, Exchange'siz
cargo run -p postaci-app --release -- --demo --demo-language=en --demo-theme=dark
cargo test --workspace --all-targets
```

`--demo` ayarlarını kendi klasöründe tutar (`~/.config/postaci/demo`), gerçek hesaba dokunmaz. Diğer seçenekler: `--demo-login` (oturum açma ekranında kalır), `--demo-offline` (8 sn sonra bağlantı kopar), `--demo-incoming=saniye` (o aralıkla yeni ileti gelir), `--demo-large` (10.000 iletilik bir Arşiv klasörü ekler), `--measure` (aşağıdaki ölçümleri yazar).

Pencere açmadan ekranların HTML'ini üretmek için (görsel denetim, tarayıcıda açılır):

```bash
cargo run -q -p postaci-app --example preview -- mail light /tmp/posta.html          # login|mail, light|dark
POSTACI_LANG=en cargo run -q -p postaci-app --example preview -- mail dark /tmp/p.html conv
# son seçenek: error|conv|search|offline|empty|multi|att|remote
```

C# görünüm modelleri ve testleriyle Rust karşılıklarının eşleşmesi: [core-eslesme.md](core-eslesme.md).

### Görsel denetim

Ekranlar `--demo` önizlemesinden Türkçe ve İngilizce, açık ve koyu temada XAML'le karşılaştırıldı. Gerçek posta kutusundan ekran görüntüsü alınmadı. Bulunan tek hata: uygulama arayüz dilini ayarlıyor ama tarih biçimi için kültürü hiç ayarlamıyordu; İngilizce arayüzde okuma bölmesindeki tarih "Cmt 12 Aralık" çıkıyordu (`an_english_interface_dates_mail_in_english` testiyle düzeltildi). WSLg penceresinde fareyle ve klavyeyle yapılan etkileşimler buradan sürülemedi: kısayolların eşlemesi ve eylemlerin kendisi (seçme, silme, taşıma, geri alma) testlerle denetlendi, ama tıklama, sürükleyip bırakma ve klavyeyle gezinme gerçek pencerede denenmedi.

### Başarım

`--measure` ilk liste ekrana geldiğinde açılış süresini, listeyi üç saniye boyunca her karede 240 piksel kaydırırken kare hızını ve uygulama ile WebKit süreçlerinin belleğini (PSS, paylaşılan sayfalar bölüştürülerek) yazar. Kaydırmadan önce bir saniye boşta kare sayılır; bu, pencerenin kendisinin ne kadar çizebildiğini gösterir.

```bash
cargo build --release -p postaci-app
BROWSER=echo ~/.cache/postaci-target/release/postaci --demo --measure
BROWSER=echo ~/.cache/postaci-target/release/postaci --demo --demo-large --measure
```

2026-12-13, WSLg (ekran kartı yok, yazılımla çizim), sürüm derlemesi:

| | Hedef (tasarım 8) | Gelen Kutusu (demo) | 10.000 iletilik klasör |
|---|---|---|---|
| Pencere ve ilk liste | 1,5 sn altı | 0,5–0,9 sn | 0,9–1,0 sn (bütün klasörün yüklenmesi ayrıca 1,3–1,5 sn) |
| Kaydırma | 60 kare/sn'ye yakın | 38–43 kare/sn (boşta 60) | 34–35 kare/sn; sayfada en çok 22 satır |
| Bellek (PSS) | 300 MB altı | yaklaşık 320 MB: uygulama 149, WebKit içerik 145, ağ 25 | yaklaşık 500 MB: uygulama 309, WebKit içerik 163, ağ 25 |

Ölçerken bulunan ve düzeltilenler:

- WSL'de WebKit'in DMA-BUF çizimi pencereyi boşta bile 6 kare/sn'ye düşürüyor, açılışı 3,3 sn'ye, belleği 740 MB'a çıkarıyordu. Uygulama `/proc/version` WSL'i gösterdiğinde ve `WEBKIT_DISABLE_DMABUF_RENDERER` önceden ayarlanmamışsa bunu kapatır. Gerçek Linux masaüstlerinde değişiklik yok.
- Her kaydırma adımında liste yeniden çizilirken WebKit bütün pencereyi yeniden diziyordu (10 kare/sn). Liste, satırlar ve gün başlıkları CSS `contain: strict` ile kendi başlarına dizilir (yaklaşık 40 kare/sn). Rust tarafındaki çizim mikro saniyeler sürüyor; kalan süre WebKit'in satırları yerleştirip boyamasında.
- 10.000 iletide uygulamanın belleğinin büyüğü demo posta kutusunun kendi kopyası; gerçek sunucuda o kopya yok.

Sayılar yaklaşık: WSLg kendi bileşimcisini ve yazılımla çizimi kullanır (tasarım 8). Kaydırmanın 60 kare/sn'ye ve belleğin 300 MB altına inip inmediği sürüm öncesi gerçek bir Linux masaüstünde ölçülür (tasarım 10, Aşama 8).

### Aşama 2 gerçek sunucu denetimi

Kullanıcı uygulamayı WSL'de açar ve kendi parolasıyla oturum açar (`cargo run -p postaci-app --release`; parolayı anahtarlığa kaydetmek isteğe bağlı). Ekran görüntüsü alınmaz; her satıra yalnızca geçti/kaldı ve süre yazılır. Bir adım kalırsa önce kırmızı bir testle gösterilip düzeltilir.

| Adım | Sonuç |
|---|---|
| Oturum açma; klasör ağacı ve okunmamış sayıları geliyor | bekliyor |
| Gelen Kutusu listesi açılıyor, aşağı kaydırınca "Daha fazla yükle" çalışıyor | bekliyor |
| Konuşma görünümü açılıyor, bir konuşma genişliyor | bekliyor |
| Bir ileti okunuyor (gövde, gönderen, tarih) | bekliyor |
| Arama sonuç veriyor (bu klasör ve tüm klasörler) | bekliyor |
| Bir ek kaydediliyor | bekliyor |
| Kendine gönderilmiş bir deneme iletisi siliniyor, Geri al ile geri geliyor | bekliyor |
| Kendine yeni bir ileti gönderilince listeye kendiliğinden düşüyor | bekliyor |

## Aşama 3: Yazma penceresi

"Yeni posta" (Ctrl+N), Yanıtla (Ctrl+R), Tümünü yanıtla (Ctrl+Shift+R), İlet (Ctrl+F) ve Taslaklar'da "Taslağı düzenle" (ya da iletiye çift tıklama) ayrı bir yazma penceresi açar. Yazdır Aşama 7'de: WebKitGTK'nin yazdırması wry'dan açılmıyor, düğme devre dışı.

```bash
cargo run -q -p postaci-app --example preview -- compose light /tmp/yazma.html            # light|dark
cargo run -q -p postaci-app --example preview -- compose dark /tmp/y.html attachments    # reply|attachments|tips|error
cargo run -q -p postaci-app --example editor_probe        # düzenleyici çerçevesi: köprü, komutlar, kötü niyetli HTML
cargo run -q -p postaci-app --example compose_probe       # yazma penceresi gerçek WebKitGTK'de, demo posta kutusuyla
cargo run -q -p postaci-app --example compose_probe -- reply    # alıntılanan özgün ileti düzenleyiciye geliyor
cargo run -q -p postaci-app --example compose_probe -- window   # ayrı pencere açılıp çalışıyor
gcc -O2 -o ~/.cache/postaci-target/xkeys tools/xkeys.c -lX11 -lXtst
GDK_BACKEND=x11 POSTACI_XKEYS=~/.cache/postaci-target/xkeys cargo run -q -p postaci-app --example compose_probe -- keys
```

`compose_probe` pencereyi açar, içinde betikle tıklar ve yazar, her denetim için bir satır basar; hepsi geçerse 0 ile çıkar. Düzenleyici ayrı kökenli bir çerçevedir (üst sayfa içine erişemez), bu yüzden çerçevenin içindeki tuşlar betikle gönderilemez: `keys` kipi uygulamayı X11'de (WSLg'de XWayland) açar ve `tools/xkeys.c` XTEST ile gerçek tuş basımı gönderir.

### Gerçek pencere denetimi (`--demo`, WSLg)

2026-12-13, WSLg, `compose_probe` ile. Ekran görüntüsü yalnızca demo önizlemelerinden alındı.

| Adım | Sonuç |
|---|---|
| Ayrı yazma penceresi açılıyor ve çalışıyor (`compose::window::open`) | geçti (`window`) |
| Ctrl+N / Ctrl+R / Ctrl+Shift+R / Ctrl+F pencereyi açıyor | kısayol eşlemesi ve karar testle (`shortcuts_open_compose_only_when_there_is_something_to_answer`); tuşa basılarak ana pencereden denenmedi |
| Kime'ye ad yazınca öneri geliyor, ↓ + Enter etiket yapıyor | geçti |
| `;` etiket yapıyor, Backspace son etiketi siliyor | geçti |
| Otomatik yanıtlı kişinin etiketi uyarı renginde, uyarı şeridi çıkıyor | geçti |
| Düzenleyicide yazı, Ctrl+A, Ctrl+B (gerçek tuşlarla) | geçti (`keys`) |
| Araç çubuğu: madde işaretli liste, renk, bağlantı kutusu, ifade kutusu | geçti |
| Ctrl+S "Taslak kaydedildi" (alanlardan ve düzenleyiciden) | geçti |
| Kapatırken soru: başlık çubuğunun ve masaüstünün kapat düğmesi; İptal yazmaya döndürüyor, pencere görünür kalıyor | geçti (masaüstü düğmesi `keys` kipinde WM_DELETE_WINDOW ile) |
| Yanıtla'da alıntı düzenleyiciye yükleniyor | geçti (`reply`) |
| Gönder ve düzenleyiciden Ctrl+Enter: ileti Gönderilmiş Öğeler'de | geçti |
| Pencerenin üstünden geçen bir sürükleme bitince bırakma alanı kapanıyor | geçti |
| Özgün ileti yüklenirken metin yazı almıyor; yüklenince alıyor ve yanıtta imleç başta | geçti (varsayılan kip ve `reply`) |
| Bir resim yapıştırma, Resim ekle düğmesi, dosya sürükleyip bırakma | denenmedi: pano resmi, masaüstünün dosya seçicisi (portal) ve dosya yöneticisinden sürükleme buradan sürülemiyor. Çekirdek tarafı testli (`a_picture_over_ten_megabytes_goes_as_a_file`, `pasted_pictures_become_inline_attachments`, `an_unreadable_file_is_reported_by_name`); kullanıcı denetimine kaldı |

### Görsel denetim

Yazma penceresinin önizlemeleri (yeni, yanıt, ekler, uyarı ve hata açık temada; ekler koyu temada; yanıt İngilizce) 920×760'ta `ComposeView.xaml` ile karşılaştırıldı: araç çubuğu, hata şeridi, Kime (sonunda "Bilgi · Gizli"), Bilgi, Gizli, uyarı şeridi, Konu, düzenleyici ve ek alanı XAML'deki sırada. Ek kartları 220 px.

### Aşama 3 gerçek sunucu denetimi

Kullanıcı uygulamayı WSL'de açar ve kendi parolasıyla oturum açar (`cargo run -p postaci-app --release`). Yalnızca kendine gönderilen iletiler ve deneme için açılan taslaklar kullanılır. Ekran görüntüsü alınmaz; her satıra yalnızca geçti/kaldı ve süre yazılır, ileti içeriği, adres ya da konu yazılmaz. Bir adım kalırsa önce kırmızı bir testle gösterilip düzeltilir.

| Adım | Sonuç |
|---|---|
| Kendine eksiz yeni ileti gönder; Gelen Kutusu'na ve Gönderilmiş Öğeler'e düşüyor | bekliyor |
| Kendine ekli yeni ileti gönder; ek açılıyor | bekliyor |
| Kendine gelen bir iletiyi yanıtla; alıntı ve imza doğru | bekliyor |
| Kendine gelen bir iletiyi ilet (ekleriyle) | bekliyor |
| Bir taslak kaydet, Taslaklar'dan "Taslağı düzenle" ile aç ve gönder | bekliyor |
| Bir yanıt açılıp gönderilmeden kapatılınca ("Kaydetme") kendiliğinden oluşan taslağı silinmiş | bekliyor |
| Kendi adresine MailTips isteği hata vermiyor (uyarı şeridi çıkmıyor ya da doğru bilgiyle çıkıyor) | bekliyor |

## Aşama 4a: Takvim

Gezinti şeridinin takvim düğmesi (Ctrl+2) takvim sayfasını açar: solda küçük ay, ortada gündem kartı (Gün, Hafta, Ay), seçili etkinlik varsa sağda ayrıntı bölmesi. Hafta ve gün, 48 px saatli bir ızgaradır ve 07:30'dan açılır; ay bir listedir. Ayrıntı bölmesinde yanıt (Kabul et, Belki, Reddet), çevrimiçi toplantıya katılma, silme ya da iptal, davetin ekleri ve davet metni (ileti çerçevesiyle aynı korumayla) vardır. Kendi etkinliğini silmek soru sormaz ve geri alınabilir; toplantıyı iptal etmek sorar; yinelenen bir etkinlikte önce "bu tekrar mı, dizinin tamamı mı" sorulur. Posta tarafında okuma bölmesi davet, iptal ve yanıt iletileri için toplantı şeridini gösterir; "Takvimde göster" takvimi o güne açıp etkinliği seçer. Etkinlik oluşturma ve değiştirme Aşama 4b'de (aşağıda), hatırlatıcılar Aşama 7'de.

Kısayollar: F5 yeniler, Escape ayrıntıyı kapatır, Ctrl+Z son silmeyi geri alır (yazı alanında değilken), F6 küçük ay → gündem → ayrıntı → gezinti arasında dolaşır.

```bash
cargo run -q -p postaci-app --example preview -- calendar light /tmp/takvim.html          # light|dark; hafta
cargo run -q -p postaci-app --example preview -- calendar dark /tmp/t.html detail         # day|month|detail|empty|error
cargo run -q -p postaci-app --example preview -- mail light /tmp/davet.html invite         # invite|cancel|reply: toplantı şeridi
cargo run -q -p postaci-app --example calendar_probe     # takvim gerçek WebKitGTK'de, demo posta kutusuyla
```

`calendar_probe` uygulamayı `--demo` ile açar, betikle tuşa basar ve tıklar, her denetim için bir satır basar; hepsi geçerse 0 ile çıkar.

### Gerçek pencere denetimi (`--demo`, WSLg)

2026-12-14, WSLg, `calendar_probe` ile. Ekran görüntüsü yalnızca demo önizlemelerinden alındı.

| Adım | Sonuç |
|---|---|
| Posta sayfası açılıyor; Ctrl+2 takvimi açıyor | geçti (`the_mail_page_opens`, `ctrl_2_opens_the_calendar`) |
| Izgara 07:30'dan açılıyor (kaydırma 360 px) | geçti (`the_grid_opens_at_half_past_seven`) |
| 09:00 toplantısı 432 px'te (9 × 48) | geçti (`a_block_sits_at_its_time`) |
| Şimdi çizgisi bugünün sütununda | geçti (`the_now_line_is_on_today`) |
| Hafta → Ay → Hafta: ızgara kaldığı yerde (00:00'a dönmüyor) | geçti (`the_grid_keeps_its_place_after_the_month`) |
| F6: küçük ay → gündem → ayrıntı → gezinti → küçük ay | geçti; önce devre dışı "Yeni etkinlik" düğmesinde takılıyordu, düzeltildi (`f6_walks_month_agenda_details`) |
| Escape ayrıntıyı kapatıyor | geçti (`esc_closes_the_details`) |
| Çevrimiçi toplantıda "Katıl" düğmesi var | geçti (`the_quick_call_offers_join`) |
| Yinelenen etkinliği silmek kapsamı soruyor; Escape hiçbir şey silmiyor | geçti (`deleting_a_recurring_event_asks_the_scope`) |
| Okuma bölmesindeki davetin şeridinden "Takvimde göster" etkinliği seçiyor | geçti (`show_in_calendar_selects_the_meeting`) |
| Kendi etkinliğini silip Ctrl+Z ile geri alma | pencerede denenmedi; çekirdek ve demo testli (`deleting_an_own_event_asks_nothing_and_undo_puts_it_back`, `undo_moves_the_event_back_by_its_new_id`) |
| Ekin "Farklı kaydet"i | denenmedi: masaüstünün dosya seçicisi buradan sürülemiyor; kullanıcı denetimine kaldı |

### Görsel denetim

Takvim önizlemeleri (hafta, gün, ay, ayrıntı, boş, hata; açık ve koyu; hafta ve ayrıntı İngilizce) ve posta şeridi önizlemeleri (davet, iptal, yanıt; açık ve koyu; davet İngilizce) 800×600'de `CalendarView.xaml`, `WeekGridView` ve `MainWindow.xaml`'in toplantı şeridiyle karşılaştırıldı. Dar bölmede ayrıntı araç çubuğu sarılıyor ve kapat düğmesi sağda kalıyor; yanıt şeridinde "Takvimde göster" alt satıra iniyor.

### Aşama 4a gerçek sunucu denetimi

Kullanıcı uygulamayı WSL'de açar ve kendi parolasıyla oturum açar (`cargo run -p postaci-app --release`). Yalnızca kullanıcının Outlook'ta ya da telefonda açtığı bir deneme etkinliği ve kendine gönderdiği bir davet kullanılır. Ekran görüntüsü alınmaz; her satıra yalnızca geçti/kaldı, sayılar, süreler ve sunucu sürümü yazılır, etkinlik adı, adres ya da konu yazılmaz. Bir adım kalırsa önce kırmızı bir testle gösterilip düzeltilir.

| Adım | Sonuç |
|---|---|
| Takvim haftası açılıyor; deneme etkinliği doğru gün ve saatte (etkinlik sayısı, açılış süresi) | bekliyor |
| Outlook'ta deneme etkinliğinde yapılan değişiklik bir dakika içinde geliyor | bekliyor |
| Kendine gönderilen davette okuma bölmesinde şerit görünüyor; "Kabul et" çalışıyor | bekliyor |
| Deneme etkinliği siliniyor ve Ctrl+Z ile geri geliyor | bekliyor |
| Davetin şeridinden "Takvimde göster" etkinliği seçiyor | bekliyor |
| Sunucu sürümü | bekliyor |

## Aşama 4b: Takvime yazmak

Etkinlik diyaloğu (`app/calendar/appointment.rs`) yeni etkinlik ve düzenleme içindir. Alanlar Windows'taki sırayla: konu, katılımcılar (yazma penceresinin alıcı kutusu), tüm gün, başlangıç ve bitiş (tarih kutusu ve 15 dakikalık saat listesi, süre), "Uygunluğu göster", konum, yineleme (yalnız yeni etkinlikte), anımsatıcı, durum, açıklama. Katılımcısız bir etkinlik "Kaydet", toplantı "Gönder", değişen toplantı "Güncellemeyi gönder" der. Yinelenen bir etkinliği düzenlemek önce "bu tekrar mı, tüm seri mi" diye sorar; serinin düzenleyicisinde tarihler kilitlidir. "Uygunluğu göster", seçili gündeki 07:00–20:00 arasını sizin ve katılımcıların meşgul bloklarıyla, önerilen saati tüm satırları kesen bir bantla çizer; gün ya da katılımcılar değişince yeniden okur, saat değişince yalnız bandı kaydırır.

Izgarada kendi saatli etkinliğinizi sürükleyerek başka saate ya da güne taşıyabilir, alt kenarından tutarak bitişini değiştirebilirsiniz (15 dakikalık adımlarla; 4 px'ten kısa sürükleme tıklamadır). Toplantıyı taşımak önce sorar, düğmede "Güncellemeyi gönder" yazar; vazgeçerseniz blok yerine döner. Sürüklerken arka plandaki yenileme bekler. Boş bir saate çift tıklamak o yarım saatte yeni etkinlik açar; bloğa çift tıklamak onu düzenler.

Kısayollar: Ctrl+N yeni etkinlik (takvim sayfasında), diyalogda Enter kaydeder (açıklamada yeni satırdır), Escape kapatır. Tab diyaloğun içinde döner.

```bash
cargo run -q -p postaci-app --example preview -- appointment light /tmp/e.html          # light|dark; yeni etkinlik
cargo run -q -p postaci-app --example preview -- appointment dark /tmp/e.html availability   # new|edit-series|availability|error
cargo run -q -p postaci-app --example calendar_probe     # 4a'nın denetimlerine ek olarak yazma denetimleri
```

### Gerçek pencere denetimi (`--demo`, WSLg)

2026-12-14, WSLg, `calendar_probe` ile; art arda üç koşuda 20/20, çıkış 0. Ekran görüntüsü yalnızca demo önizlemelerinden alındı.

| Adım | Sonuç |
|---|---|
| Ctrl+N "Yeni etkinlik"i açıyor, odak konuda | geçti (`ctrl_n_opens_a_new_event`) |
| Konu yazılıp Kaydet: diyalog kapanıyor, blok ızgarada | geçti (`a_new_event_shows_in_the_grid`) |
| Düzenle ile konu değişiyor | geçti (`edit_changes_the_event`) |
| Seriyi düzenlemek kapsamı soruyor; "Tüm seri" → "Seriyi düzenle", tarihler kilitli | geçti (`editing_a_series_asks_the_scope`) |
| Katılımcıyla "Uygunluğu göster": ilk satır "Siz", en az bir blok | geçti (`availability_opens_with_you_first`) |
| Blok 48 px aşağı sürükleniyor: bir saat sonraya taşınıyor ve yeni yerinde duruyor | geçti; önce bırakılan blok 48 px kaymış kalıyordu (Dioxus `style`'daki eski özellikleri silmiyor), düzeltildi (`dragging_moves_an_event`) |
| Toplantıyı sürüklemek "Güncellemeyi gönder" ile soruyor; İptal bloğu yerine koyuyor | geçti (`moving_a_meeting_asks_first`) |
| Boş 14:00'e çift tıklamak 14:00'te yeni etkinlik açıyor | geçti (`a_double_click_on_an_empty_hour_opens_a_new_event`) |
| Sınamanın etkinliği sonunda siliniyor | geçti (`the_probe_event_is_deleted`); önce sürüklemeden sonra gelmeyen tıklama bir sonraki tıklamayı yutuyordu, düzeltildi |
| Bitişi alt kenardan sürüklemek | pencerede denenmedi; çekirdek ve demo testli (`resizing_an_event_keeps_its_start_and_sets_the_new_end`, `drag.rs`) |

### Görsel denetim

Diyalog önizlemeleri (yeni etkinlik, seri düzenleme, uygunluk açık, hata şeridi; açık ve koyu; yeni etkinlik ve uygunluk İngilizce) 800×600'de `AppointmentDialog.xaml` ve `AvailabilityView` ile karşılaştırıldı. Uygunluk çizelgesi önce avatarın `.av` sınıfıyla çakışıp daralıyordu, sınıflar `avl-` oldu. Tarih kutusu uzun tarihi İngilizcede 150 px'e sığdıramıyordu; Windows'taki tarih seçici gibi kısa tarihi gösteriyor.

### Aşama 4b gerçek sunucu denetimi

Kullanıcı uygulamayı WSL'de kendi parolasıyla açar. Yalnızca bu denetim için oluşturulan etkinlikler ve kullanıcının kendine gönderdiği davet kullanılır; sonunda hepsi silinir. Ekran görüntüsü alınmaz; her satıra yalnızca geçti/kaldı, sayılar, süreler ve sunucu sürümü yazılır. Bir adım kalırsa önce kırmızı bir testle gösterilip düzeltilir.

| Adım | Sonuç |
|---|---|
| Yeni etkinlik oluşturuluyor ve Outlook'ta ya da telefonda doğru saatte görünüyor | bekliyor |
| Düzenleniyor (konu, saat); değişiklik Outlook'ta görünüyor | bekliyor |
| Sürüklenerek taşınıyor ve bitişi değiştiriliyor | bekliyor |
| Kullanıcının kendisini katılımcı yaptığı toplantı "Gönder" ile oluşturuluyor; davet geliyor | bekliyor |
| İş günleri serisi (son tarih iki hafta sonra) oluşturuluyor; bir tekrar ve tüm seri ayrı ayrı düzenleniyor | bekliyor |
| Uygunluk çizelgesi kullanıcının kendi meşgul bloklarını gösteriyor | bekliyor |
| Bütün deneme etkinlikleri siliniyor; yalnız sayılar, süreler ve sunucu sürümü not ediliyor | bekliyor |

## Aşama 5: Kişiler

Gezinti şeridinin kişiler düğmesi (Ctrl+3) Kişiler sayfasını açar (`app/contacts/page.rs`). Solda "Yeni kişi", Kişilerim / Şirket rehberi seçimi, arama kutusu, listesi ve altta Geri al ile sayı; sağda seçili kişi. Liste sütunu 400 px'tir (320–900), sürüklenen genişlik saklanır. Kişilerim ilk harflere göre başlıklıdır ve Enter ile aranır; rehber harfsizdir, en az üç harf yazılınca 400 ms bekleyip kendiliğinden aranır. Seçili kişinin üstünde E-posta, Dosya gönder, Toplantı; kendi kişinizde Düzenle ve Sil, rehberdekinde "Kişilerime ekle" vardır. Silmek soru sormaz ve Geri al ile seçili olarak geri gelir. Ayrıntının altında kişi kartının kendisi (durum, otomatik yanıt, kuruluş zinciri, üyeler) gömülü durur.

Kişi diyaloğu (`app/contacts/dialog.rs`) yeni kişi ve düzenleme içindir: 460 px, üç grup (ad, ulaşma yolları, iş). Kaydet ad ya da soyad yazılınca açılır; yanlış adres diyalogda kalır ve hata şeridine yazılır. Kaydederken Kaydet, İptal ve Esc kilitlidir.

Kişi kartı (`app/contacts/card.rs`) kabuğun üstünde süzülen tek bir katmandır. Okuma bölmesindeki gönderen ve alıcı adlarından, yazma penceresinin ve etkinlik diyaloğunun etiketlerinden açılır; tıklanan adın altına (yer yoksa üstüne) yerleşir. Zincirdeki ya da üyelerdeki bir ada tıklamak kartı o kişiye çevirir. Esc kartı kapatır ve odağı ada geri verir. Okuma bölmesinden açılan kartta E-posta gönder, Dosya gönder ve Toplantı ayarla vardır; toplantı, kişi katılımcı olarak dolu etkinlik diyaloğunu hangi sayfada olunursa olunsun açar.

Kısayollar: Ctrl+3 Kişiler, Kişiler sayfasında Ctrl+N yeni kişi, Ctrl+Z Geri al (yazı alanı dışında), listede ↑/↓; diyalogda Enter kaydeder, Esc kapatır.

```bash
cargo run -q -p postaci-app --example preview -- contacts light /tmp/k.html              # light|dark; contacts-directory
cargo run -q -p postaci-app --example preview -- contact-dialog dark /tmp/k.html edit    # new|edit|error
cargo run -q -p postaci-app --example preview -- person-card light /tmp/k.html group     # person|group|outside
cargo run -q -p postaci-app --example contacts_probe
```

### Gerçek pencere denetimi (`--demo`, WSLg)

2026-12-14, WSLg, `contacts_probe` ile; art arda üç koşuda 12/12, çıkış 0. Aynı ağaçta `calendar_probe` 21/21, `compose_probe` 14/14. Ekran görüntüsü yalnızca demo önizlemelerinden alındı.

| Adım | Sonuç |
|---|---|
| Ctrl+3 Kişiler sayfasını açıyor | geçti (`ctrl_3_opens_contacts`) |
| Kişilerim harf başlıklarıyla, ilk başlık "A" | geçti (`letters_head_the_list`) |
| Rehberde ipucu var; "bur" yazınca Enter'sız aranıyor, harf başlığı yok | geçti (`the_directory_is_searched_as_you_type`) |
| Ctrl+N diyaloğu açıyor, odak Ad'da, Kaydet kapalı; kaydedince kişi listede, odak listeye dönüyor | geçti (`a_new_contact_is_saved_and_listed`); odak önce sayfaya düşüyordu, düzeltildi |
| Düzenle alanları dolu açıyor; unvan değişiyor, "Kişi güncellendi.", kişi seçili kalıyor | geçti (`edit_changes_the_contact`) |
| Sil soru sormuyor; Geri al kişiyi seçili getiriyor | geçti (`delete_and_undo_bring_it_back`) |
| Okuma bölmesinde gönderen adı kartı açıyor; kart pencerenin içinde, adın altında ya da üstünde, üç düğme bir satırda | geçti (`a_name_in_the_reading_pane_opens_its_card`); düğmeler önce 440 px'e sığmıyordu, dolgu daraltıldı |
| Kartta yöneticinin adı onun kartını açıyor | geçti (`a_manager_in_the_card_opens_their_card`) |
| Zincirdeki adla açılan kartta Esc (odaklı öğeye gönderilen) kartı kapatıyor, odak gönderen adına dönüyor | geçti (`esc_closes_the_card_and_focus_returns`); tıklanan ad kaybolunca odak sayfaya düşüyordu, düzeltildi |
| "Toplantı ayarla" etkinlik diyaloğunu kişi katılımcıyken açıyor | geçti (`schedule_meeting_opens_the_event_dialog_with_the_person`) |
| Sınamanın kişisi sonunda siliniyor | geçti (`the_probe_contact_is_deleted`) |

### Görsel denetim

Önizlemeler (Kişiler açık ve koyu, rehber araması, kişi diyaloğu yeni / düzenleme / hata, kart kişi / grup / rehber dışı) 800×600'de `ContactsPage.xaml`, `ContactDialog.xaml` ve `PersonCard.xaml` ile karşılaştırıldı. Kartın düğmeleri 440 px'te ikinci satıra kayıyordu (449 px); tasarım belgesi üçünün bir satıra sığmasını istiyor, dolgu 10 px'e indi.

### Aşama 5 gerçek sunucu denetimi

Kullanıcı uygulamayı WSL'de kendi parolasıyla açar. Yalnızca bu denetim için oluşturulan kişi ve kullanıcının kendine gönderdiği ileti kullanılır; sonunda deneme kişisi silinir. Ekran görüntüsü alınmaz; her satıra yalnızca geçti/kaldı, sayılar, süreler ve sunucu sürümü yazılır. Bir adım kalırsa önce kırmızı bir testle gösterilip düzeltilir.

| Adım | Sonuç |
|---|---|
| Kişilerim yükleniyor; sayı satırı Outlook'taki kişi sayısıyla aynı | bekliyor |
| Rehberde üç harf yazınca sonuç geliyor; çok sonuçta "daraltın" uyarısı | bekliyor |
| Deneme kişisi oluşturuluyor, düzenleniyor ve Outlook'ta görünüyor | bekliyor |
| Deneme kişisi siliniyor ve Geri al ile geri geliyor; sonunda siliniyor | bekliyor |
| Kendine gönderilen iletide gönderen adı kartı açıyor: unvan, kuruluş zinciri, bugünkü durum | bekliyor |
| Otomatik yanıtı açık bir kişinin kartında yanıt başlığı ve metni görünüyor (varsa) | bekliyor |
| Bir dağıtım listesinin kartı üyelerini sayıyla gösteriyor | bekliyor |
| Yalnız sayılar, süreler ve sunucu sürümü not ediliyor | bekliyor |

## Aşama 6: Ayarlar

Gezinti şeridinin altındaki dişli Ayarlar sayfasını açar (`app/settings/`). Solda "Ayarlar" başlığı, arama kutusu ve sekiz bölüm (Posta, Takvim, Otomatik yanıtlar, Görünüm, Yazı tipleri, Uygulama, Hesap, Hakkında); sağda seçili bölümün kartları, `SettingsPage.xaml`'deki sırayla. Kart düzeni çekirdekte (`core/settings_page/layout.rs`), değerler `SettingsViewModel`'de (`core/settings_view.rs`). Her değişiklik hemen kaydedilir; kayıt hatası sayfanın üstünde bir şeritte görünür. Arayüz yazı tipi ve boyutu, dil ve başlık çubuğu yeniden başlatma ister: kartın üstünde "Yeniden başlat" şeridi çıkar, açık taslaklar önce kaydedilir.

- **Arama:** Ctrl+E ya da kutuya yazmak. Türkçe harfler katlanır ("gorunum" Görünüm'ü bulur), bütün sözcükler aranır, en çok 12 sonuç. Sonuç bölümü açar, kartı (gerekiyorsa üst kartını açarak) görünür yapar ve odaklar. Kısayollar tuşlarıyla da bulunur.
- **Otomatik yanıtlar:** sunucudan yüklenir; açma, zaman aralığı, iç ve dış yanıt, dış kitle. "Kaydet" yalnız değişiklik varken açılır; kaydedilmemiş değişiklik yazılır. Kaydedince posta sayfasındaki şerit güncellenir.
- **Görünüm:** tema, renk takımı (kendi çizdiğimiz liste kutusu) ve takım düzenleyicisi: beş grupta açık ve koyu renk kutuları, renk seçici (onaltılık, masaüstü seçicisi, Linux anahtarlarında opaklık), okunabilirlik notu, içe ve dışa aktarma, silme. Hazır bir takımı düzenlemek onun kopyasını seçer. Ayrıca saydamlık, yoğunluklar, gönderen fotoğrafları, başlık çubuğu.
- **Yazı tipleri:** arayüz, ileti okuma ve yazma için yazı tipi ve boyut, her birinin altında örnek. Liste `fc-list`'ten gelir.
- **Hesap:** oturumu kapatma (parola anahtarlıktan silinir, açık yazma pencereleri kapanır, oturum açma sayfasına dönülür), kayıtlı parolayı silme, sunucu adresini kopyalama.
- **Aşama 7'de gelenler:** oturumla başlatma kartı ve servisi; tepsiye küçültme ve tek renkli tepsi simgesinin davranışı.

```bash
cargo run -q -p postaci-app --example preview -- settings light /tmp/a.html appearance   # light|dark; mail|calendar|auto-replies|appearance|fonts|application|account|about
cargo run -q -p postaci-app --example preview -- settings-search light /tmp/a.html       # "yazdir" araması
cargo run -q -p postaci-app --example preview -- color-picker dark /tmp/a.html
POSTACI_SET="Yüksek karşıtlık" cargo run -q -p postaci-app --example preview -- mail dark /tmp/a.html   # başka bir hazır takımla
cargo run -q -p postaci-app --example settings_probe
python3 tools/gen-strings.py --source-git <C# deposu> --commit 99749a6                   # metinleri yeniden üretir
```

### Gerçek pencere denetimi (`--demo`, Fedora KDE)

2026-12-18, bu makinede başsız bir KWin (`kwin_wayland --virtual`) üstünde, `settings_probe` ile; art arda üç koşuda 12/12, çıkış 0. Sınama kendi geçici ayar klasörüyle (`POSTACI_HOME`) çalışır, kullanıcının ayarlarına dokunmaz. Aynı ağaçta `contacts_probe` 12/12, `calendar_probe` 21/21, `compose_probe` 14/14, `editor_probe` 5/5.

| Adım | Sonuç |
|---|---|
| Posta sayfası açılıyor | geçti (`the_mail_page_opens`) |
| Şeritteki dişli Ayarlar'ı Posta bölümüyle açıyor | geçti (`rail_opens_settings`) |
| Bölüm listesinden Takvim ve Hakkında'ya geçiliyor | geçti (`sections_switch`) |
| Ctrl+E arama kutusunu odaklıyor; "gorunum" sonucu Görünüm'ü açıyor | geçti (`ctrl_e_searches_and_opens_appearance`) |
| Sessiz saatler açılır kartı açılıyor, saat seçicileri görünüyor | geçti (`quiet_hours_expander_opens`); kaybolan bir JS yanıtı çift tıklayıp kartı kapatıyordu, sınama bekleme ile tıklamayı ayırdı |
| Tema Koyu olunca pencere koyulaşıyor | geçti (`dark_theme_darkens_the_window`) |
| Renk takımı seçince `--accent` değişiyor | geçti (`choosing_a_set_changes_the_accent`) |
| Hazır takımda bir rengi değiştirmek kopyasını seçiyor | geçti (`editing_a_built_in_selects_its_copy`) |
| Saydamlık kapanınca paneller düz renk | geçti (`transparency_off_makes_panels_solid`) |
| Otomatik yanıt açılıp kaydedilince posta sayfasında şerit çıkıyor | geçti (`auto_reply_save_shows_the_banner`) |
| İmza yazılınca "Kaydedildi" görünüyor | geçti (`the_signature_says_saved`) |
| Klavye kısayolları kartı bütün gruplarla açılıyor | geçti (`the_shortcut_list_opens`) |

### Görsel denetim

Önizlemeler (sekiz bölüm açık ve koyu, arama, renk seçici; Görünüm ve posta sayfası bir de Yüksek karşıtlık takımıyla) 1000 px genişlikte `SettingsPage.xaml` ve tasarım belgesiyle karşılaştırıldı. Başsız KWin ekran yakalamayı desteklemediği için önizleme HTML'leri ağ işleri kapalı, geçici profilli başsız Chrome'da PNG'ye çevrildi; WebKitGTK'deki görünümü pencere sınamaları denetler. Bulunanlar: grup başlığı olmayan bölümlerde başlıkla ilk kart arasında boşluk yoktu (düzeltildi); kısayol listesinde seçenekler arasında Windows'taki gibi "veya" kullanıldı, plana eklenen "ya da" metni kaldırıldı.

### Aşama 6 gerçek sunucu denetimi

Kullanıcı uygulamayı kendi parolasıyla açar (`cargo run -p postaci-app --release`). Otomatik yanıt yalnız bu denetim için ve kısa süreliğine açılır, sonunda kapatılır; metne kişisel bilgi yazılmaz. Ekran görüntüsü alınmaz; her satıra yalnızca geçti/kaldı ve süre yazılır. Bir adım kalırsa önce kırmızı bir testle gösterilip düzeltilir.

| Adım | Sonuç |
|---|---|
| Ayarlar > Otomatik yanıtlar sunucudaki durumu gösteriyor (Outlook'takiyle aynı) | bekliyor |
| Otomatik yanıt açılıp iç yanıt yazılarak kaydediliyor; Outlook (ya da OWA) açık görüyor | bekliyor |
| Zaman aralığı ve dış yanıt (yalnız kişilerime) kaydediliyor; yeniden açınca aynı | bekliyor |
| Posta sayfasındaki şeritten kapatılıyor; Ayarlar'da anahtar kapalı | bekliyor |
| Oturumu kapat: oturum açma sayfasına dönülüyor, yeniden açınca posta kutusu geliyor | bekliyor |
| Kayıtlı parolayı sil: KWallet'te (Cüzdan Yöneticisi) Postacı kaydı kalmıyor, sonraki açılışta parola soruluyor | bekliyor |
| Arayüz boyutunu değiştirip "Yeniden başlat": uygulama kapanıp aynı hesapla açılıyor, açık taslak kaydedilmiş | bekliyor |
| Yalnız geçti/kaldı ve süreler not ediliyor | bekliyor |

## Aşama 7: Masaüstü uyumu

Postacı artık masaüstünün bir parçası gibi davranır. Bütün parçalar freedesktop standartlarıyla yazıldı; KDE'ye özgü bir şey kullanılmadı.

- **Bildirimler:** `org.freedesktop.Notifications` üzerinden (`app/desktop/notify_dbus.rs`); içerik ve kararlar çekirdekte (`core/notifications/`).
  - Yeni posta: tek iletide başlık gönderen, gövde konu ve önizleme, düğmeler "Okundu yap" ve "Sil"; davette ne zaman ve nerede, düğmeler Kabul et, Belki, Reddet; birden çok iletide sayı ve en çok üç gönderen.
  - Sessiz saatler, hafta sonu ve toplantıdayken tutulur; izin verildiyse yalnız yüksek önemli posta geçer.
  - Başka yerde okunan postanın bildirimi kalkar.
  - Düğmeler pencere açmadan iş görür; tıklama pencereyi öne getirip iletiyi açar.
- **Anımsatıcılar:** `ReminderWatcher` (`core/reminders/watcher.rs`) dakikada bir `GetReminders` sorar. Bildirim ekranda kalır; düğmeler Katıl (toplantı adresi varsa), Ertele, Kapat, Hazırlan. Başka yerde kapatılan anımsatıcının bildirimi kalkar. Parola reddedilince sormayı bırakır.
- **Tepsi:** StatusNotifierItem (`ksni`, `app/tray.rs`).
  - Simge renkli (Windows'un uygulama simgesi, `tools/tray-icons.py`) ya da tek renkli (varsayılan): 1 px çizgili zarf, okunmamışta sağ altta dolu nokta, symbolic SVG olarak (`postacitray-symbolic`, `postacitray-unread-symbolic`; 22 ve 16 px, `tools/tray-symbolic.py`, masaüstünün tepsi simgesi standardına göre). Önbellekteki `icons` klasöründen (`IconThemePath`) verilir, panel kendi rengiyle çizer (KDE stil sayfasıyla, GNOME `-symbolic` adıyla). İpucunda okunmamış sayısı.
  - Sol tık pencereyi gösterir. Menü: Aç, Yeni posta, Yeni postaları denetle (oturum yokken soluk), Çıkış.
  - "Kapatınca tepsiye küçült" açıksa kapatma düğmesi pencereyi gizler; ilk seferinde bir bildirim bunu söyler.
  - Tepsi yoksa (eklentisiz GNOME) Ayarlar'daki iki kart kapalı ve devre dışı, nedeni yazılı; kapatmak uygulamayı kapatır.
- **Rozet:** okunmamış sayısı Unity LauncherEntry ile görev çubuğu simgesinde (KDE ve Dash to Dock gösterir).
- **Tek örnek:** oturum veri yolunda `io.github.ordaolmayanadam.Postaci` adı. İkinci açılış çalışanın penceresini öne getirip çıkar. Demo bu kurala girmez.
- **Oturum açılışında başlatma:** `~/.config/autostart/io.github.ordaolmayanadam.Postaci.desktop` (Aşama 8'e dek `postaci.desktop`), `--tray` ile (`app/desktop/autostart.rs`). Tepside başlayan uygulama kayıtlı hesapla kendiliğinden bağlanır; parola gerekirse pencere açılır.
- **Yazdırma:** Ctrl+P ya da okuma bölmesindeki "…" > Yazdır. İleti, yazdırma başlığıyla ve açık zeminde görünmez bir pencerede açılır; masaüstünün yazdırma penceresi gelir (PDF'e kaydetme de orada).
- **Demo:** bildirim ve tepsi simgesi gösterir, başlıklarında "(demo)" yazar. Rozet göndermez, oturum açılışı kartı yoktur. Hızlı görüşmenin anımsatıcısı ilk denetimde gelir; `--demo-incoming=saniye` yeni posta bildirimini denemek içindir.

```bash
cargo run -q -p postaci-app --release -- --demo --demo-incoming=30     # bildirim, anımsatıcı, tepsi
cargo run -q -p postaci-app --release -- --demo --tray                 # tepside başlama
cargo run -q -p postaci-app --example preview -- settings light /tmp/a.html application-desktop   # tepsisiz, oturum açılışı kartıyla
dbus-run-session -- cargo run -q -p postaci-app --example desktop_probe
python3 tools/tray-icons.py --source-git <C# deposu> --commit 96d1e71   # tepsi simgelerini yeniden üretir
```

Pencere sınamaları `dbus-run-session` altında, özel bir oturum veri yoluyla koşturulur: demo'nun bildirimleri ve tepsi simgesi kullanıcının masaüstüne çıkmaz. Çıktı boruya değil dosyaya yönlendirilir (özel veri yolunun başlattığı hizmetler boruyu açık tutar).

### Gerçek pencere denetimi (`--demo`, Fedora KDE, başsız KWin)

2026-12-21, başsız KWin üstünde, `dbus-run-session` altında `desktop_probe` ile; art arda üç koşuda 12/12, çıkış 0 (symbolic simge ve pencere düğmeleri denetimleri eklenince art arda üç koşuda 14/14; ortam ve köşe denetimleriyle art arda üç koşuda 16/16, başlık çubuğu hizasıyla 17/17; Aşama 8'de sahte bildirim sinyali denetimiyle 18/18). Sınama aynı süreçte sahte bir bildirim sunucusu ve sahte bir tepsi izleyicisi kurar. Aynı ağaçta `settings_probe` 12/12, `contacts_probe` 12/12, `calendar_probe` 21/21, `compose_probe` 14/14, `editor_probe` 5/5.

| Adım | Sonuç |
|---|---|
| Posta sayfası açılıyor | geçti (`the_mail_page_opens`) |
| Gelen ileti bildiriliyor: başlıkta gönderen ve "(demo)", düğmeler Okundu yap ve Sil | geçti (`new_mail_is_notified`); ilk koşuda kaldı, demo `--demo-incoming` ile bildirimleri kapatıyordu, düzeltildi |
| Bildirimdeki "Okundu yap" listedeki satırı okundu yapıyor, bildirim kalkıyor | geçti (`read_on_the_notice_marks_the_row_read`) |
| Hızlı görüşmenin anımsatıcısı Katıl, Ertele, Kapat, Hazırlan düğmeleriyle geliyor | geçti (`the_reminder_is_notified_with_its_buttons`); ilk koşuda süre üç saat kayıyordu (UTC), düzeltildi |
| Anımsatıcıya tıklamak takvimi açıyor, bildirim kalıyor | geçti (`the_reminder_opens_the_calendar`) |
| "Kapat" bildirimi kaldırıyor | geçti (`dismiss_on_the_reminder_closes_it`) |
| Sessiz saatlerde gelen ileti bildirilmiyor | geçti (`quiet_hours_hold_back_new_mail`) |
| Açık iletide "…" > Yazdır etkin (iletişim kutusu açılmaz) | geçti (`print_is_enabled_for_an_open_message`) |
| Tepsi simgesi kaydoluyor, ipucunda okunmamış sayısı ve "(demo)" | geçti (`the_tray_shows_the_icon`) |
| Simge symbolic zarf (okunmamış noktalı), dosyası `IconThemePath` altında | geçti (`the_tray_icon_is_symbolic`) |
| Pencere düğmeleri odak almıyor (sekme sırasında değiller, tıklama odağı yerinde bırakıyor) | geçti (`the_window_buttons_take_no_focus`); küçültüp geri gelince düğmede odak halkası kalıyordu, düzeltildi |
| Kapatma düğmesi pencereyi tepsiye gizliyor, ilk seferki bildirim geliyor | geçti (`closing_hides_to_the_tray_with_a_notice`); ilk koşuda gizlenen pencere bütün görevleri durduruyordu, ana pencere artık gizli oluşturuluyor |
| Tepsi simgesine tıklamak pencereyi geri getiriyor | geçti (`the_tray_click_shows_the_window`) |
| İkinci kapatmada bildirim yok | geçti (`the_tray_notice_comes_once`) |

### Görsel denetim

Ayarlar'ın Uygulama bölümü (tepsisiz, oturum açılışı açık) açık ve koyu temada önizlendi, geçici profilli başsız Chrome'da PNG'ye çevrildi. Tepsi kartları soluk ve kapalı, açıklamalarında nedeni yazıyor. Bildirimler ve tepsi masaüstünün kendi çizimi olduğu için aşağıdaki listede gerçek masaüstünde denetlenir.

### Aşama 7 gerçek masaüstü denetimi

Kullanıcının kendi ekranında, `--demo --demo-incoming=30` ile. Ekran görüntüsü gerekmez; her satıra geçti/kaldı yazılır.

| Adım | Sonuç |
|---|---|
| Tepsi simgesi ve menüsü görünüyor; renkli ve tek renkli arasında geçiş anında; okunmamış posta gelince simge değişiyor | bekliyor |
| Tek renkli simge açık ve koyu Plasma temasında panelin rengini alıyor; okunmamışta nokta sağ altta | geçti (kullanıcı, 2026-12-21, PR #16'dan sonra) |
| Yuvarlak köşeler için saydam pencere | ilk deneme kaldı: Plasma'da (Wayland) sayfa yalnız farenin geçtiği yerlerde çiziliyordu; o denemede DMA-BUF dioxus yüzünden hep kapalıydı. DMA-BUF açıkken yeniden: geçti (kullanıcı, 2026-12-21) |
| Ayarlar'da başlık çubuğu değişip "Şimdi yeniden başlat" denince uygulama Wayland'de, masaüstünün ölçeğiyle açılıyor | ilk deneme kaldı (XWayland'de, ölçeksiz açıldı: dioxus `GDK_BACKEND=x11` bırakıyordu); düzeltmeden sonra: geçti (kullanıcı, 2026-12-21) |
| `tools/fedora-kur.sh` sonrası görev çubuğunda ve menüde Postacı'nın simgesi | bekliyor (başsız KWin'de pencere `postaci` kaydıyla eşleşti, simge adı `postaci`; kayıt yokken `wayland`) |
| Kapatma düğmesi pencereyi tepsiye gizliyor, ilk seferki bilgi bildirimi geliyor; bildirime tıklamak pencereyi açıyor | bekliyor |
| Yeni posta bildirimi geliyor; Okundu yap ve Sil çalışıyor; bildirime tıklamak iletiyi açıyor | bekliyor |
| Anımsatıcı bildirimi geliyor; Katıl tarayıcıda açıyor, Ertele ve Kapat çalışıyor, Hazırlan toplantıyı takvimde açıyor | bekliyor |
| Görev çubuğu simgesinde okunmamış sayısı (rozet; demo değil, gerçek hesapla) | bekliyor |
| İkinci açılış çalışan pencereyi öne getiriyor | bekliyor |
| Ayarlar'da "Oturum açılışında başlat" açılıyor; çıkış yapıp girince Postacı tepside başlıyor ve bağlanıyor | bekliyor |
| Ctrl+P yazdırma penceresini açıyor, PDF'e kaydedilen sayfada başlık ve ileti var, pencere kapanınca gizli pencere de kapanıyor | bekliyor |

### Aşama 7 gerçek sunucu denetimi

Kullanıcı uygulamayı kendi parolasıyla açar (`cargo run -p postaci-app --release`). Yalnız kendine gönderdiği posta ve bu denetim için açtığı bir deneme etkinliği kullanılır. Ekran görüntüsü alınmaz; her satıra yalnızca geçti/kaldı ve süre yazılır.

| Adım | Sonuç |
|---|---|
| Kendine gönderilen posta bildiriliyor; "Okundu yap" Outlook'ta da okundu yapıyor | bekliyor |
| Deneme etkinliğinin anımsatıcısı geliyor; ertelenince erteleme süresi sonunda geri geliyor | bekliyor |
| Kapatılan anımsatıcı Outlook'ta da kapanıyor | bekliyor |
| Outlook'ta kapatılan anımsatıcının bildirimi bir dakika içinde kalkıyor | bekliyor |

## Aşama 8: Paketleme

Postacı'nın üç tür paketi var (RPM, deb, AppImage); hepsini GitHub Actions derler (`.github/workflows/paket.yml`). Ayrıntılı kurulum `docs/kurulum.md`'de.

- **Sürüm ve kimlik:** sürüm 1.0.0, çalışma alanının `[workspace.package]` alanında; `postaci --version` yazar. Uygulama kimliği `io.github.ordaolmayanadam.Postaci` (`postaci_core::app_info::APP_ID`).
  - Bu kimlik her yerde aynı: Wayland app_id, D-Bus adı, masaüstü kaydının adı, bildirimlerin `desktop-entry` ipucu, rozetin `application://` adresi, oturum açılışı dosyası.
  - Eski adlı oturum açılışı dosyası (`postaci.desktop`) ilk açılışta yeni ada taşınır.
- **Ortak dosyalar:** `packaging/`.
  - Masaüstü kaydı: `Exec=@EXEC@`; her paket kendi yolunu yazar.
  - AppStream kaydı.
  - Simge: `crates/postaci-app/assets/icons/postaci.svg`.
  - Uygulama bunları `desktop::package` ile içine alır; testler kimliği ve sürümü denetler.
- **RPM:** `packaging/rpm/build.sh`.
  - Programı derler, `postaci.spec` ile önceden derlenmiş ikiliyi paketler.
  - `%check` masaüstü ve AppStream kayıtlarını doğrular.
  - Bağımlılıklar ikiliden çıkar (WebKitGTK 4.1, GTK3, libsoup3, OpenSSL, libxdo).
  - Fedora 44 ve 45'in her biri için kendi kabında derlenir: ikili, derlendiği Fedora'nın kütüphane sürümlerine bağlanır (ör. OpenSSL).
  - Aynı Fedora'nın temiz kabında `dnf install` ile kurulur ve `packaging/smoke.sh` ile denenir.
- **deb:** `packaging/deb/build.sh`, `debian:12` kabında (1.0.4'ten beri).
  - Programı derler, dosyaları RPM'dekiyle aynı yerlere koyar, `dpkg-deb` ile paketler. Bağımlılıkları `dpkg-shlibdeps` ikiliden çıkarır.
  - En eski desteklenen dağıtımda derlendiği için aynı paket Debian 13 ve Ubuntu 24.04'e de kurulur; üçünün temiz kabında `apt-get install` ile kurulup `packaging/smoke.sh` ile denenir.
- **Kurulu paketin sınaması:** `packaging/smoke.sh`. `--version`, menü kaydı, simge ve AppStream kaydı; `--demo` Xvfb'de açılıyor, `WebKitWebProcess` başlıyor ve pencere ayakta kalıyor.
- **AppImage:** `packaging/appimage/build.sh`, `ubuntu:22.04` kabında.
  - linuxdeploy ve GTK eklentisi sabit sürümle indirilir ve SHA-256'ları denetlenir. GTK eklentisi Tauri'nin kopyası: `GDK_BACKEND=x11` koymaz, GIO modüllerini de alır.
  - WebKitGTK'nın yardımcı süreçleri (`WebKitWebProcess`, `WebKitNetworkProcess`, enjekte edilen paket) AppImage'a kopyalanır.
  - Kütüphanedeki derlenmiş yollarını linuxdeploy zaten aynı uzunlukta `././/lib/…` yapıyor; kendi eklentimiz (`linuxdeploy-plugin-postaci.sh`) bunu denetler ve yardımcıların kütüphane yolunu `usr/lib`'e çevirir. AppRun kancası `usr/` klasörüne geçer; WebKit onları orada bulur.
  - `packaging/appimage/smoke.sh` temiz Fedora 45 ve Ubuntu 24.04 kaplarında `--demo` ile açar. Kaplarda yalnız Xvfb, D-Bus, yazı tipi, Mesa (GLES dahil) ve linuxdeploy'un dışarıda bıraktığı, her masaüstünde bulunan temel kütüphaneler var: X11, fontconfig, FreeType, HarfBuzz, FriBidi. Sınama önce AppImage'ı çıkarıp bulunamayan kütüphaneleri `ldd` ile tek seferde sayar. Denetlediği: `WebKitWebProcess` AppImage'ın içinden başlıyor, pencere ayakta kalıyor, menü kaydı AppImage'ı gösteriyor ve `--remove-desktop-entry` onu siliyor.
- **AppImage'da çalışırken:** `desktop::appimage`.
  - Yeniden başlatma ve oturum açılışı, geçici bağlama klasörünü değil `APPIMAGE` yolunu başlatır. Bir kez çıkarılmış AppImage'da (`--appimage-extract`) `squashfs-root/AppRun`'ı başlatır.
  - İlk açılışta kullanıcının klasörüne kendi menü kaydını ve simgesini yazar. Kayıt işaretlidir (`X-Postaci-AppImage=true`); RPM'in ya da `tools/fedora-kur.sh`'ın kaydına dokunulmaz. AppImage'ın kendi `usr/share` klasörü kurulu sayılmaz. RPM kurulduktan sonra eski AppImage kaydı silinir.
  - `--remove-desktop-entry` yazdığını siler.
- **Sürüm sayfası:** `v*` etiketinde iş akışı etiketin `Cargo.toml` sürümüyle aynı olduğunu denetler. Ardından bütün paketleri ve `SHA256SUMS`'ı sürüme ekler.

```bash
packaging/rpm/build.sh                       # RPM: target/paket/
rpm -qlp target/paket/postaci-*.rpm          # içi
rpm -qp --requires target/paket/postaci-*.rpm
target/release/postaci --version
```

### Paket denetimi (bu makinede ve Actions'ta)

| Adım | Sonuç |
|---|---|
| `packaging/rpm/build.sh` bu makinede (Fedora 45): `%check` geçiyor; paket `/usr/bin/postaci`, menü kaydı, AppStream kaydı, simge ve lisansı içeriyor | geçti (2026-12-21) |
| Actions: RPM derleniyor, temiz Fedora 45'e kuruluyor, `postaci --version` | geçti (2026-12-21, ilk koşuda; paket 7 MiB) |
| Actions: AppImage derleniyor; temiz Fedora 45 ve Ubuntu 24.04'te `smoke.sh` geçiyor | geçti (2026-12-21, altıncı koşuda; paket 84 MiB). Önceki koşularda: linuxdeploy kütüphanedeki yolu zaten çeviriyordu, eklenti ikinci kez çevirmeye kalkıp duruyordu; yardımcıların rpath'i `$ORIGIN`'di; temiz kaplarda AppImage'ın sistemden beklediği HarfBuzz, FriBidi ve GLES yoktu |

### Aşama 8 kullanıcı denetimi

Kullanıcının kendi makinesinde (Fedora 45 KDE). Paketler sürüm sayfasından ya da iş akışının çıktısından indirilir. GNOME'da denenmez (kullanıcının kararı).

| Adım | Sonuç |
|---|---|
| `tools/fedora-kur.sh` ile kurulmuş sürüm kaldırılır: `~/.local/bin/postaci` ve `~/.local/share/applications/io.github.ordaolmayanadam.Postaci.desktop`, simge | bekliyor |
| RPM `sudo dnf install` ile kuruluyor; menüde Postacı simgesiyle görünüyor, görev çubuğunda simge doğru | bekliyor |
| RPM'den açılan uygulamada oturum açılıyor, KWallet parolayı hatırlıyor | bekliyor |
| Oturum açılışında başlatma açılınca autostart dosyası `/usr/bin/postaci`'yi gösteriyor | bekliyor |
| `sudo dnf remove postaci` menü kaydını ve simgeyi kaldırıyor; ayarlar kalıyor | bekliyor |
| AppImage çift tıklamayla açılıyor; menüye Postacı ekleniyor, bildirimlerde ve görev çubuğunda simge doğru | bekliyor |
| AppImage'dan başlık çubuğu değiştirilip "Şimdi yeniden başlat": yeniden AppImage'dan, Wayland'de ve ölçekle açılıyor | bekliyor |
| AppImage başka klasöre taşınıp açılınca menü kaydı yeni yeri gösteriyor | bekliyor |
| `--remove-desktop-entry` menü kaydını ve simgeyi kaldırıyor | bekliyor |

## Ertelenen bulgular (1.0.0 sonrası)

Aşama 4b, 5 ve 6'nın son incelemelerinde ertelenen küçük bulgular kapatıldı (`docs/kararlar.md`). Başsız KWin'de art arda üç koşuda `calendar_probe` 23/23 (yanlış tarihte Enter ve iptal edilen sürükleme denetimleriyle), `settings_probe` 13/13 (sayfa bırakılınca toplantı adresleri). Aynı ağaçta `contacts_probe` 12/12, `compose_probe` 14/14, `editor_probe` 5/5, `desktop_probe` 18/18.

## Kullanıcının bulduğu hatalar (1.0.2)

İletmede `ErrorInvalidAttachmentId` (kullanıcı gerçek sunucuda denedi: geçti), Çıkış'ı durduran yazma penceresinin arkada kalması ve kendi başlık çubuğuyla açılan pencerelere gölge (`docs/kararlar.md`, "1.0.1 sonrası"). Gölgenin ilk sürümü pencereyi titretiyordu; kullanıcının ekranında düzeldiği görüldü. Başsız KWin'de art arda üç koşuda `desktop_probe` 19/19 (pencere istenen boyutta kalır); aynı ağaçta `calendar_probe` 23/23, `contacts_probe` 12/12, `compose_probe` 14/14, `editor_probe` 5/5, `settings_probe` 13/13. Takvim, yazma, kişiler ve düzenleyici sınamaları artık kendi geçici ayar klasörlerini kullanır.

## Kullanıcının bulduğu hatalar (1.0.3)

Görev yöneticisi önizlemelerinde koyu kenar (gölge artık GTK'nın istemci tarafı çerçevesinde), kişi kartının parça parça büyümesi ve bir an önceki kişiyle görünmesi, zor seçilen kaydırma çubukları (`docs/kararlar.md`, "1.0.2 sonrası"). Kullanıcının ekranında: önizleme, gölge, kart ve kaydırma çubukları düzelmiş görüldü; kartın en çok 700 ms beklemesi kullanıcının seçimi. Başsız KWin'de art arda üç koşuda `contacts_probe` 13/13 (yeniden açılan kart önceki kişiyi göstermez) ve `desktop_probe` 20/20 (GTK çerçevesi, gölge pencerenin dışında); aynı ağaçta `calendar_probe` 23/23, `compose_probe` 14/14 (ayrı pencere kipi de), `editor_probe` 5/5, `settings_probe` 13/13.

## Sürüm 1.0.4

Anımsatıcı düzeltmeleri, Fedora 44 ve Debian paketleri (`docs/kararlar.md`, "1.0.3 sonrası"). Actions'ta (2026-12-22, etiket `v1.0.4`): RPM Fedora 44 ve 45'te, deb Debian 12, 13 ve Ubuntu 24.04'te, AppImage Fedora 45 ve Ubuntu 24.04'te temiz kapta kurulup açıldı; sürüm sayfasından indirilen dosyalar `SHA256SUMS` ile aynı. Kullanıcının gerçek sunucuda denediği: konumda yalnız toplantı sunucusu olan etkinlikte Katıl, bildirimde Kapat. Ertele yeni sürümle henüz denenmedi.

## Aşama 9a: Takvimi yerel ajanlarla paylaşmak

Tasarım: `docs/superpowers/specs/2026-12-22-asama-9-takvim-paylasimi-design.md`; plan: `docs/superpowers/plans/2026-12-22-asama-9a-takvim-paylasimi.md`; kullanımı ve veriyolu arayüzü: `docs/ajanlar.md`.

- **Ne verildiği tek yerde:** `postaci_core::calendar_share`. `content` JSON'u yazar ve özel etkinlikleri, bağlantı parolalarını ayıklar; `range` aralığı okur; `CalendarShare` izni, önbelleği ve Exchange'e giden tek isteği yönetir.
- **Veriyolu:** `desktop::calendar_dbus`. Nesne uygulama açıldığı sürece durur; sorular bir kanalla açık oturuma geçer, oturum yoksa `SignedOut` döner.
- **`postaci mcp`:** `mcp::protocol` (satır alır, satır döner), `mcp::tools` (iki araç), `mcp::bus` (veriyolu istemcisi). `main`'in başında ayrılır; GTK'ya, ayarlara ve tek örneğe dokunmaz.

```bash
cargo run -p postaci-app --release -- --demo          # bir terminalde
packaging/mcp-smoke.sh target/release/postaci         # ötekinde: iki protokol dönemi, demo'nun takvimi
busctl --user introspect io.github.ordaolmayanadam.Postaci.Demo /io/github/ordaolmayanadam/Postaci/Calendar
```

### Denetim (`--demo`, başsız KWin, 2026-12-22)

| Adım | Sonuç |
|---|---|
| `desktop_probe` üç koşu: `an_agent_reads_the_demo_calendar` (16 etkinlik, hepsinin ayrıntısı, özel etkinliğin başlığı hiçbir yanıtta yok), `turning_the_card_off_ends_the_access` (kartın kendi anahtarıyla) | geçti, 23/23 |
| Gerçek `postaci mcp --demo` süreci (`packaging/mcp-smoke.sh`); Postacı kapalıyken "Postacı is not running" | geçti |
| Öteki sınamalar: `contacts_probe` 13/13, `calendar_probe` 23/23, `compose_probe` 14/14, `editor_probe` 5/5, `settings_probe` 13/13 | geçti |
| Kart, açık ve koyu temada (önizleme) | geçti |
| Actions (2026-12-22, etiket `v1.1.0` ve `v1.1.1`): paketlerin hepsinde `mcp-smoke.sh`; indirilen dosyalar `SHA256SUMS` ile aynı | geçti |

### Aşama 9a kullanıcı denetimi

Kullanıcının kendi hesabıyla; buraya yalnız geçti/kaldı ve sayı yazılır.

| Adım | Sonuç |
|---|---|
| Kart kapalıyken ajan erişimin kapalı olduğunu söylüyor | bekliyor |
| Kart açılıp komut çalıştırılınca Claude Code bu haftanın toplantılarını listeliyor | bekliyor |
| Özel işaretli bir deneme etkinliği yalnız "Özel etkinlik" ve saatiyle görünüyor | bekliyor |
| Yeni açılan bir deneme etkinliği bir dakika içinde listede | bekliyor |
| Postacı kapalıyken ajan bunu söylüyor; yeniden açılınca bağlantı kendiliğinden çalışıyor | bekliyor |

## Geri bildirimle gelen hatalar (1.1.1)

Silinen iletiden sonra Delete'in tıklamadan çalışmaması ve Geri al çubuğunun panelin altına yapışması (`docs/kararlar.md`, "1.1.0 sonrası"). Başsız KWin'de üç koşuda `contacts_probe` 15/15 (art arda üç Delete, çubuğun boşlukları); öteki pencere sınamaları yeşil. Gerçek hesapla denenmedi.

## Aşama 9b: Saat ve takvim aracı

Tasarım: `docs/superpowers/specs/2026-12-22-asama-9-takvim-paylasimi-design.md` ("9b"); plan: `docs/superpowers/plans/2026-12-22-asama-9b-saat-ve-takvim-araci.md`; kullanımı ve komutlar: `docs/panel-araci.md`.

- **Uygulama tarafı:** tercih `share_calendar_panel`, `CalendarShare::shown_event` ve `shown_day`, veriyolunda `PanelAllowed`, `ShowEvent`, `ShowDay`; `shell::show_from_panel` pencereyi getirir.
- **Araç:** `plasma/package`. `source.mjs` ne zaman ne sorulacağını, `events.mjs` neyin hangi günde görüneceğini bilir.
- **`plasma/tests/window.sh`** aracı geçici klasörlerde `plasmawindowed` ile açar ve içine `Probe.qml`'i koyar; `fake.py` Postacı'nın yerine geçer. Aracın dosyalarından gelen her QML uyarısı da hatadır.

### Denetim (başsız KWin, 2026-12-22)

| Adım | Sonuç |
|---|---|
| Mantık (Node), Europe/Istanbul ve America/New_York | geçti, 31/31 |
| `window.sh` üç koşu: etkinlikler, düz metin, `Changed`, fare ve klavye, izin kapalı, oturum yok, Exchange'e ulaşılamıyor, bozuk yanıt, Postacı kapanıp açılıyor, ayar sayfaları; ayrıca Africa/Cairo'da (saat değişimi gece yarısını atlar) ve yerel saat 23.53'te | geçti, 24/24 |
| `window.sh` demo'ya karşı üç koşu: etkinlikler gelir, özel etkinliğin başlığı yok, tıklama, açık bir yazma penceresi varken de ana pencereyi öne getirir | geçti, 6/6 |
| `desktop_probe` üç koşu: `a_click_in_the_panel_opens_the_event` | geçti, 24/24 |
| Actions (2026-12-22, incelemeden önceki ağaç): kurulu paketle gerçek Plasma'da Fedora 44, 45 ve Debian 13 | geçti |
| Actions: incelemeden sonraki ağaç (PR #25) | geçti |

### Aşama 9b kullanıcı denetimi

| Adım | Sonuç |
|---|---|
| Saatin sağ tık menüsünden, Alternatifler'den araç seçiliyor; saat, tarih ve yazı tipi istendiği gibi | bekliyor |
| Açınca bu ayın toplantıları görünüyor | geçti (1.2.1) |
| Kart kapalıyken etkinlik yok, saat ve takvim çalışıyor | bekliyor |
| Tüm gün, birkaç günlük ve özel işaretli deneme etkinlikleri doğru günlerde; özel olan yalnız "Özel etkinlik" | bekliyor |
| Etkinliğe tıklayınca Postacı öne gelip o etkinliği açıyor; tepsideyken de | bekliyor |
| Yeni açılan ve silinen bir deneme etkinliği araca yansıyor | bekliyor |
| Sıradaki toplantı panelde zamanında çıkıyor ve başlayınca gidiyor | bekliyor |

## Klasörü boşalt (1.2.1)

Sağ tık menüsündeki "Klasörü boşalt" Gönderilmiş Öğeler'de ve kişinin kendi klasörlerinde de var; iletiler Silinmiş Öğeler'e taşınır (`docs/kararlar.md`, "1.2.0 sonrası"). Başsız KWin'de üç koşuda `contacts_probe` 18/18 (menü, soru, boşalan liste); öteki pencere sınamaları yeşil.

| Gerçek sunucuda, yalnız deneme için açılan bir klasörde | Sonuç |
|---|---|
| İki deneme iletisi olan klasör boşaltılıyor, iletiler Silinmiş Öğeler'de | geçti (1.2.2) |
| Boşaltılan klasörün alt klasörü duruyor | bekliyor |

## Görsel düzeltmeler (1.2.2)

Kullanıcının geri bildirimiyle (`docs/kararlar.md`, "1.2.1 sonrası"): açık temalı masaüstünde koyu iletide siyah kalan metin, Buzul'un yeşile kaçan köşesi, renk seti kutusundaki ikinci ok, panel aracında etkinlik gibi görünen özel günler. İleti belgesi gerçek WebKitGTK'da masaüstü açıkken de koyuyken de ölçüldü: metin açık renkte. `window.sh` üç koşuda 26/26; pencere sınamaları yeşil. Kullanıcı 1.2.2'yi kendi iletisinde denedi: geçti.

Konu kutusunda ortaya yazınca imlecin sona kaçması (ve hızlı yazınca harf kaybı) aynı sürümde düzeldi: `compose_probe` yavaş ve hızlı yazmayı gerçek pencerede dener, üç koşuda 17/17.

## Tasarım turu (1.2.3)

Kullanıcının geri bildirimiyle bütün sayfalar demo verisiyle çizilip gözden geçirildi (`docs/kararlar.md`, "1.2.2 sonrası"). Dar pencerede (1000 px) okuma bölmesinin düğmelerinin kaybolduğu da bu sırada bulundu. Bütün testler ve pencere sınamaları yeşil.

| Gerçek pencerede, 1.2.3 | Sonuç |
|---|---|
| Eke tıklayınca açılıyor, ▾ ve sağ tık menüsü yerinde; "Tümünü kaydet" bütün ekleri kaydediyor | bekliyor |
| Okuma bölmesi daraltılınca yanıt düğmeleri simgeye iniyor, sağdakiler görünüyor | bekliyor |
| Çok katılımcılı bir toplantıda sıra: düzenleyen, kabul, belirsiz, ret, yanıtsız | bekliyor |

## Yazma penceresi ve pencere boyutu (1.2.4)

Kullanıcının geri bildirimiyle (`docs/kararlar.md`, "1.2.3 sonrası"). Dosya sürükleme başsız KWin'de gerçek fare hareketiyle denendi (`compose_probe -- drop`); pencere boyutu uygulama iki kez açılarak.

| Gerçek pencerede, 1.2.4 | Sonuç |
|---|---|
| Dolphin'den sürüklenen dosya yazma penceresinin her yerine bırakılabiliyor (metnin üstü, alt çubuk) ve ekleniyor | kullanıcı derlemeyi denedi, sorun bildirmedi |
| Fare pencerede beklerken bırakma alanı kalıyor, pencereden çıkınca kapanıyor | kullanıcı derlemeyi denedi, sorun bildirmedi |
| Uygulama kapatılıp açılınca pencere bırakıldığı boyutta | kullanıcı derlemeyi denedi, sorun bildirmedi |

## Komut paleti (1.3.0)

Ctrl+K ya da soldaki çubuktaki büyüteç (`docs/kararlar.md`, "1.2.4 sonrası"). `palette_probe` paleti gerçek WebKitGTK'da, demo posta kutusuyla sürer: açmak (satırdan, ileti metninden, odak boştayken), kapatmak, klasör, taşıma, arama, ayar, sayfa, yeni etkinlik ve kişi, rehber.

| Gerçek pencerede, 1.3.0 | Sonuç |
|---|---|
| Ctrl+K ileti metnine tıkladıktan sonra da paleti açıyor | bekliyor |
| "taşı" ve klasörün birkaç harfiyle seçili ileti taşınıyor, Geri al geliyor | bekliyor |
| Rehberden bir ad yazınca kişi çıkıyor, Enter yeni posta açıyor | bekliyor |

## Süzülmüş liste ve kısayollar (1.3.1)

| Gerçek pencerede | Sonuç |
|---|---|
| "Okunmamış" açıkken gelen yeni posta listeye düşüyor (Gelen Kutusu; ayrıca "Tüm klasörler") | bekliyor |
| İleti metnine tıkladıktan sonra Ctrl+R, Ctrl+E, Delete ve F6 çalışıyor; Ctrl+C metni kopyalıyor | bekliyor |

## Kişi kartı ve geçmiş davetler (1.4.0)

Başsız KWin'de üç koşuda `contacts_probe` 25/25. Kartın önizlemeleri açık ve koyu temada: `preview person-card light out.html [person|outside|contact]`.

| Gerçek hesapla | Sonuç |
|---|---|
| Gönderenin kartında günün şeridi takvimiyle aynı saatleri gösteriyor | bekliyor |
| Son yazışmalar geliyor; tıklanan ileti listede açılıyor | bekliyor |
| "Tümünü göster" bütün klasörlerde arıyor; aramayı kapatınca eski kapsam geri geliyor | bekliyor |
| Kişilerde kayıtlı, şirket dışından birinin unvanı ve telefonu kartta | bekliyor |
| "Kişilerime ekle" ile eklenen kişi kartta "Kişilerinizde kayıtlı." diye görünüyor | bekliyor |
| Zamanı geçmiş bir davette "Bu toplantının zamanı geçti" yazıyor | bekliyor |

## Bağlantıları etkisizleştirme (1.5.0)

`settings_probe` ayarı açar, örnek bültendeki bağlantıyı sahte bir tarayıcıya gönderir ve aldığı adresi denetler.

| Gerçek hesapla | Sonuç |
|---|---|
| Ayar açıkken iletideki bağlantı tarayıcıda `noclick_` ile açılıyor, sayfa yüklenmiyor | bekliyor |
| Adres çubuğundan `noclick_` silinince doğru sayfa açılıyor | bekliyor |
| Yanıtta ve iletmede bağlantı özgün hâliyle gidiyor | bekliyor |
| "Toplantıya katıl" eskisi gibi çalışıyor | bekliyor |

## İleti satırı (1.6.0)

`settings_probe` önizlemeyi iki satıra alır, satırların gerçek pencerede bir satır büyüdüğünü ve üst üste binmediğini ölçer; sıkı görünümde ayarın kapalı olduğunu da denetler.

| Gerçek hesapla | Sonuç |
|---|---|
| Okunmuş ve okunmamış iletiler listede kolay ayrılıyor | bekliyor |
| İki satır önizlemede uzun bir listede kaydırma akıcı | bekliyor |
