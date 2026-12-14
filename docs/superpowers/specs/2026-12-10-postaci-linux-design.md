# Postacı Linux istemcisi (tasarım)

Durum: taslak, onay bekliyor · Tarih: 10 Aralık 2026

Görsel referans: [`mockups/posta-buzul.html`](../../../mockups/posta-buzul.html) (yayımlanmış hâli: https://claude.ai/artifact/NY796i5D5FymYpYj9MPcHK).
İşlev ve yerleşim referansı: Windows sürümünün kaynak kodu, `D:\dev\code\ExchangeMail`, `deneme/duzen` dalı, `96d1e71` işlemesi (`main` bundan bir işleme geride).

## 1. Amaç

Postacı, şirket içi Exchange Server'a EWS ile bağlanan bir posta, takvim ve kişiler uygulaması. Bugün yalnızca Windows'ta (WinUI 3) çalışıyor. Bu proje aynı uygulamayı Linux için Rust ile yeniden yazar.

Kullanıcının koyduğu kurallar:

- **İşlevler birebir aynı.** Windows sürümünde ne yapılabiliyorsa Linux sürümünde de yapılabilir.
- **Ekran yerleşimleri aynı.** Hangi bilgi nerede duruyor, hangi düğme hangi sırada, hepsi aynı.
- **Görünüm farklı olabilir ama ilgi çekici olmalı.** Seçilen görünüm "Buzul": yumuşak renk geçişli bir zemin üstünde buzlu cam paneller.
- **Windows tarzını korumak şart değil.** Yerleşim ve bilgi aynı kalır, görsel ayrıntılar Linux sürümüne göre seçilir. Örnek: seçili öğenin solundaki mavi çizgi yok, seçim arka planla belli.
- **Her masaüstünde çalışmalı.** GNOME, KDE Plasma, XFCE, Cinnamon, MATE; Wayland ve X11.
- **Pencereyi uygulama çizer**, istenirse masaüstünün başlık çubuğu kullanılır.
- **Windows oturumuyla (Kerberos) tek oturum açma gerekmez.**

## 2. Hedefler, hedef dışı, kaçınılacaklar

### Hedefler

1. Windows sürümünün bütün işlevleri (bkz. bölüm 7, ekran ekran liste).
2. Bütün ekranların yerleşimi Windows sürümünün güncel XAML'iyle aynı. Mockup bu yerleşimi gösterir.
3. Buzul görünümü; açık ve koyu tema.
4. Renklerin tamamı bir paletten gelir. Kullanıcı hazır paletlerden seçer, düzenler, JSON olarak içe ve dışa aktarır.
5. Saydamlık (buzlu cam) Ayarlar'dan kapatılabilir.
6. Uygulamanın kendi başlık çubuğu ya da masaüstünün başlık çubuğu, Ayarlar'dan seçilir.
7. Linux masaüstüne uyum: bildirimler, sistem tepsisi, oturum açılışında başlatma, sistem anahtarlığında parola, sistemin açık/koyu tercihi.
8. Türkçe ve İngilizce arayüz, metinler Windows sürümüyle aynı.

### Hedef dışı

- Kerberos ile parolasız oturum açma ("Windows oturumu" seçeneği). Oturum açma ekranından kaldırılır.
- Windows sürümünde olmayan özellikler: Görevler, S/MIME, paylaşılan posta kutuları, arşiv posta kutusu, OAuth (Hybrid Modern Authentication). Windows sürümünün bilinen sınırlamaları Linux'ta da aynen kalır.
- Linux istemcisini Windows'ta veya macOS'ta çalıştırmak. Dioxus buna izin verse de hedeflenmez, test edilmez.
- Windows sürümünün ayar dosyalarını okumak ya da o sürümle ayar eşitlemek. Yalnızca renk seti JSON'u ortaktır (bölüm 6.3).

### Kaçınılacaklar

- Yerleşimin Windows sürümünden ayrılması. Bir ekranın düzeni değişecekse önce Windows sürümünde değişir.
- Exchange sunucusu dışında herhangi bir yere ağ isteği. Telemetri yok; yazı tipleri ve simgeler uygulamayla gelir, internetten yüklenmez.
- TLS sertifika doğrulamasını kapatmak.
- Parolayı düz metin olarak diske yazmak.
- İleti gövdesindeki betikleri çalıştırmak; izin verilmeden uzak resim yüklemek.
- Windows'ta bilerek eklenmiş davranışları ve hazır bileşenlerin getirdiği davranışları sessizce düşürmek. Örnek: alıcı etiketlerinin ✕ düğmesi ve Backspace ile silinmesi; XAML'de yazmaz ama Windows'ta vardır.

## 3. Kısıtlar

- **Dil ve arayüz kütüphanesi:** Rust ve Dioxus (masaüstü). Kullanıcının seçimi.
- **Arayüz motoru:** Dioxus masaüstü Linux'ta WebKitGTK (wry) ile çizer. En düşük sürüm WebKitGTK 2.40 (`color-mix()`, `backdrop-filter`, `:has()` için). Bu, Ubuntu 22.04 (güncellemelerle), Debian 12, Fedora 39 ve sonrasına denk gelir.
- **Exchange:** Şirket içi Exchange Server 2016, 2019 ve SE; yalnızca EWS (`/EWS/Exchange.asmx`) ve Autodiscover. Rust'ta hazır bir EWS kütüphanesi yok; istemci ham SOAP ile yazılır. Windows sürümü de ham SOAP kullanıyor, isteklerin yapısı oradan alınır.
- **Kimlik doğrulama:** NTLM ve Basic. Negotiate/Kerberos yok.
- **Saat dilimi:** EWS istekleri Windows saat dilimi kimliği ister (`TimeZoneContext`). Linux'un IANA saat dilimi (`/etc/localtime`) CLDR `windowsZones` eşlemesiyle Windows kimliğine çevrilir.
- **Lisans:** Windows sürümüyle aynı, MIT.
- **Gizlilik:** Windows sürümünün `PRIVACY.md`'sindeki sözler Linux'ta da geçerli.
- **Depo:** Ayrı bir depo (`D:\dev\code\ExchangeMailForLinux`). Kullanıcının seçimi. Windows deposundan metinler (`Strings.resx`, `Strings.en.resx`), test fikstürleri ve demo verisi bir kez alınır; sonra iki depo ayrı yaşar. Metinler bir araçla (`tools/`) Windows deposundaki resx dosyalarından yeniden üretilebilir, böylece Windows'ta eklenen metinler elle kopyalanmaz.
- **Geliştirme ortamı:** Windows 11 üstünde WSL 2 (WSLg ile pencere gösterimi). Kullanıcının seçimi. Derleme, testler ve arayüz denemeleri WSL'de yapılır (bölüm 10'daki sınırlarla).
- **Gerçek Exchange:** Kullanıcının Windows sürümünde kullandığı ofis hesabı. Kullanıcının seçimi. Parolayı her zaman kullanıcı kendisi girer. Bu hesapla yapılan denemeler bağlantıyı ve istekleri doğrular; ileti içeriği günlüğe yazılmaz, ekran görüntüsüne alınmaz, test fikstürüne dönüştürülmez.
- **Sürüm:** İlk sürüm bölüm 7'nin tamamı bitince çıkar; yalnızca Posta içeren ara sürüm yok. Kullanıcının seçimi.

## 4. Yaklaşımlar

### 4.1 Arayüz kütüphanesi

| | Yaklaşım | Değerlendirme |
|---|---|---|
| A | **Dioxus (masaüstü, WebKitGTK)** | **Kullanıcının seçimi.** HTML/CSS ile çizdiği için mockup neredeyse doğrudan uygulamaya geçer; buzlu cam, renk geçişleri ve palet değişkenleri CSS ile kolay. İleti gövdesi zaten HTML, aynı motor gösterir. Bedeli: GTK'ya göre daha çok bellek (150–250 MB) ve biraz daha yavaş açılış; WebKitGTK'nın bazı ekran kartlarında (NVIDIA + Wayland) çizim sorunları. |
| B | GTK4 + libadwaita (gtk-rs) | En "yerli" görünüm ve en az bellek. Ama GNOME görünümüne bağlı; Buzul gibi özgür bir görünüm zor. İleti gövdesi için yine WebKitGTK gerekir. |
| C | Slint | Hafif, kendi çizer. HTML ileti gövdesi gösteremez; ayrıca bir web görünümü gömmek gerekir. Zengin metin düzenleyici yok. |
| D | Tauri | Dioxus'a benzer motor; arayüz JavaScript/TypeScript ile yazılır. Kullanıcı Rust istedi. |

### 4.2 Kod yapısı

| | Yaklaşım | Değerlendirme |
|---|---|---|
| A | **Windows sürümünün üç katmanını korumak: EWS istemcisi, arayüzden bağımsız durum ve mantık, arayüz** | **Seçilen.** Windows sürümü `Core` (EWS), `ViewModels` (mantık) ve `App` (arayüz) olarak ayrılmış; testlerin çoğu ilk ikisinde. Aynı ayrımla her C# sınıfının Rust karşılığı bulunur, işlev eşleşmesi denetlenebilir, mantık arayüz olmadan test edilir. |
| B | Mantığı Dioxus bileşenlerinin içine yazmak | Başta hızlı ama test edilemez; Windows sürümüyle eşleştirmek zorlaşır. |

### 4.3 HTTP ve NTLM

| | Yaklaşım | Değerlendirme |
|---|---|---|
| A | **reqwest (rustls, sistem sertifika deposu) + NTLM el sıkışmasını uygulamanın yapması (`sspi` crate)** | **Benim önerim.** Saf Rust, tek bağımlılık zinciri; akış (streaming) bildirimleri için uzun süren isteklere uygun. NTLM bağlantıya bağlı olduğundan el sıkışma ve istek aynı HTTP/1.1 bağlantısında yapılmalı. Exchange 2019 CU14 ve SE'de Genişletilmiş Koruma (kanal bağlama) varsayılan olarak açık: Windows'ta .NET bunu kendisi yapıyor, burada TLS oturumundan kanal bağlama değeri hesaplanıp NTLM'e verilmeli. İlk denemede (bölüm 9, Aşama 0) gerçek bir Exchange'e karşı doğrulanır. |
| B | libcurl (`curl` crate) | NTLM'i kendisi bilir. Ama asenkron kullanım zahmetli, bir C kütüphanesi daha gelir. A denemede tutmazsa yedek plan. |

## 5. Mimari

### 5.1 Crate'ler (Cargo çalışma alanı)

| Crate | Windows karşılığı | Sorumluluk |
|---|---|---|
| `postaci-ews` | `ExchangeMail.Core/Ews` | EWS SOAP istemcisi, Autodiscover, NTLM/Basic, `ErrorServerBusy` için bekleyip yeniden deneme, `X-AnchorMailbox`, akış aboneliği. Modeller. Arayüzden habersiz. |
| `postaci-core` | `ExchangeMail.ViewModels` + `Localization` | Sayfaların durumu ve davranışı (posta, takvim, kişiler, yazma, ayarlar, otomatik yanıt), tercihler, biçimlendirme (`MailFormat`), arama sorgusu, sessiz saatler, anımsatıcı ve posta izleyicileri, geri alma, renk setleri, metinler (TR/EN). Dioxus'a bağımlı değil. |
| `postaci-app` | `ExchangeMail.App` | Dioxus arayüzü: kabuk, sayfalar, pencereler, diyaloglar, kendi bileşenleri (hafta ızgarası, uygunluk çizelgesi, sanal liste, zengin metin düzenleyici, ileti gövdesi görüntüleyici). Masaüstü servisleri: anahtarlık, bildirim, tepsi, başlangıç, tek örnek. |
| `postaci-demo` | `ExchangeMail.Demo` | Örnek posta kutusu ve sahte EWS sunucusu: `--demo` ile Exchange'siz çalıştırma, ekran görüntüleri ve arayüz testleri için. |
| `tests/` | `tests/ExchangeMail.Core.Tests` | Sahte EWS sunucusuna karşı testler; gönderilen SOAP isteklerinin yapısı ve sırası da denetlenir. |

Bu katmanlar Windows'ta olduğu gibi tek yönlüdür: `app → core → ews`.

### 5.2 Windows'a bağlı parçaların Linux karşılıkları

| Windows | Linux | Not |
|---|---|---|
| Kimlik Bilgisi Yöneticisi | Secret Service (GNOME Anahtarlığı, KWallet 5.97+, KeePassXC), `keyring` crate | Anahtarlık yoksa "Parolamı hatırla" devre dışı ve neden olduğu yazılı. |
| Windows bildirimleri | freedesktop bildirimleri (`notify-rust`), eylem düğmeleriyle | Anımsatıcıda *Ertele* ve *Kapat*, yeni postada tıklayınca iletiyi açma. Eylem desteklemeyen sunucularda yalnızca metin. |
| Sistem tepsisi | StatusNotifierItem (`ksni`) | KDE, XFCE, Cinnamon, MATE'de çalışır. GNOME'da AppIndicator eklentisi gerekir; tepsi yoksa "Kapatınca tepsiye küçült" kapalı ve açıklamasıyla gösterilir. |
| Görev çubuğu rozeti | `com.canonical.Unity.LauncherEntry` (KDE, Dash to Dock, Plank) | Desteklemeyen masaüstünde sayı tepside kalır. |
| Windows açılışında başlatma | XDG autostart (`~/.config/autostart/*.desktop`); Flatpak'ta Background portalı | Ayar adı: "Oturum açılışında başlat". |
| WebView2 | WebKitGTK (Dioxus'un kendi motoru) | İleti gövdesi ayrı, betiksiz bir çerçevede (bölüm 5.4). |
| Windows tema ve vurgu rengi | XDG Settings portalı `color-scheme` (`ashpd`) | "Sistem ayarını kullan" bunu izler; vurgu paletten gelir. |
| Dosya seçici | XDG Desktop Portal (`rfd`, portal arka ucu) | Ek kaydetme, ek ekleme, renk seti içe/dışa aktarma. |
| Bağlantı açma | `xdg-open` / OpenURI portalı | İletideki bağlantılar ve "Toplantıya katıl". |
| `%LOCALAPPDATA%` | `$XDG_CONFIG_HOME/postaci` (ayarlar, tercihler, renk setleri), `$XDG_STATE_HOME/postaci` (tanılama günlüğü), `$XDG_CACHE_HOME/postaci` (geçici dosyalar, açılışta temizlenir) | Dosya biçimleri Windows'takiyle aynı JSON. |
| Tek örnek | D-Bus adı (`io.github.postaci.Postaci`, kesin kimlik paketlemede belirlenir) | İkinci açılış var olan pencereyi öne getirir. |

### 5.3 Pencere ve başlık çubuğu

- Varsayılan: kenarlıksız pencere, başlık çubuğunu uygulama çizer (40 px; simge, "Postacı", küçült, ekranı kapla, kapat). Sürükleme, çift tıklayıp büyütme ve kenarlardan boyutlandırma pencere kütüphanesinin (`tao`) işlevleriyle yapılır.
- GNOME'da düğmelerin yeri ve hangilerinin görüneceği `org.gnome.desktop.wm.preferences button-layout` ayarından okunur; okunamıyorsa sağda küçült, büyüt, kapat.
- "Pencere başlığı: Masaüstünün" seçilince sistem başlık çubuğu kullanılır, uygulamanın başlık satırı gizlenir. Yeniden başlatınca uygulanır.
- Yazma penceresi ayrı bir penceredir (920×760), ana pencereyle aynı başlık çubuğu kuralıyla.

### 5.4 İleti gövdesi, yazma düzenleyicisi

- **Okuma.** Gövde, uygulama sayfasının içinde `sandbox` özniteliği betiklere izin vermeyen bir `<iframe srcdoc>` ile gösterilir. Gövdeye bir Content-Security-Policy eklenir: betik yok; uzak resimler yalnızca kullanıcı izin verince. Gömülü resimler (`cid:`) ve ekler Dioxus'un özel protokolüyle (`postaci://`) uygulamadan verilir. Exchange'in `FilterHtmlContent` süzgeci Windows'taki gibi açık. Bağlantı tıklamaları yakalanır ve varsayılan tarayıcıda açılır. Koyu temada ileti renkleri Windows'taki `DarkMessageColors` kurallarıyla koyulaştırılır; "Açık arka plan" düğmesi aynı.
- **Yazma.** Windows'taki `HtmlEditor` gibi: araç çubuğu ve `contenteditable` alan tek bir çerçeve. Araç çubuğunda kalın, italik, altı çizili, renk, boyut, madde işaretleri, numaralı liste, bağlantı, resim, ifade, biçimlendirmeyi temizle. Yapıştırılan ve eklenen resimler gömülü ek olur (`data:` → kaydederken `cid:`); 10 MB üstü dosya olarak eklenir.
- **Yazdırma.** Gövde yazdırılabilir ayrı bir sayfada açılıp WebKitGTK'nın yazdırma iletişim kutusuyla basılır.

## 6. Görsel tasarım

Görsel referans mockup'tır. Mockup HTML/CSS'i uygulamaya taşınacak biçimde yazıldı; ölçüler oradan alınır.

### 6.1 Buzul

- **Zemin:** üç yumuşak radyal renk geçişi ve taban rengi (`bgA`, `bgB`, `bgC`, `bgBase`).
- **Paneller:** yarı saydam (`panel`), `backdrop-filter: blur(22px) saturate(1.4)`, 16 px köşe, ince açık kenar (`panelEdge`), yumuşak gölge. Paneller arası 10 px.
- **Klasör, ay takvimi, kişi listesi ve ayar bölümleri** pencere zeminindedir, kart değildir (Windows'taki gibi). Liste, okuma bölmesi, hafta ve ayrıntılar karttır.
- **Seçim:** vurgu renginin hafif tonu (`accentSoft`) ile arka plan; solda çizgi yok. Seçili klasör ve ayar bölümü adı kalın.
- **Okunmamış:** satırın solunda 8 px nokta ve kalın yazı.
- **Simgeler:** Lucide (ISC lisansı), uygulamanın içine gömülü SVG.
- **Yazı tipi:** Plus Jakarta Sans (OFL), uygulamayla birlikte gelir. "Arayüz yazı tipi" ayarından sistem yazı tipi seçilebilir.
- **Hareket:** yalnızca `transform` ve `opacity` canlandırılır; `prefers-reduced-motion`'a uyulur.

### 6.2 Saydamlık ayarı

"Saydam paneller" kapalıyken paneller `panelSolid` ile düz boyanır, bulanıklık yok. Bulanıklığın yavaş olduğu ekran kartları için. İlk açılışta açıktır.

### 6.3 Renk paleti (renk seti)

Her renk bir palet anahtarından gelir. Bir palet bir JSON dosyasıdır:

```json
{
  "name": "Buzul",
  "light": { "accent": "#2F6BFF", "bgBase": "#EEF2F8", "panel": "#FFFFFFB8", "...": "..." },
  "dark":  { "accent": "#4F86FF", "bgBase": "#0A0F1A", "panel": "#121A2BB0", "...": "..." }
}
```

**Anahtarlar.** Windows sürümünün dokuz anahtarı aynen kalır: `accent`, `statusBusy`, `statusTentative`, `statusAway`, `statusFree`, `statusCancelled`, `importance`, `nowLine`, `messageBackground`. Linux sürümünün eklediği anahtarlar:

- Zemin ve panel: `bgBase`, `bgA`, `bgB`, `bgC`, `panel`, `panelSolid`, `panelEdge`, `field`.
- Yazı ve çizgi: `text`, `muted`, `icon`, `line`.
- Vurgu: `onAccent`, `accentSoft`, `accentText`.
- Durum: `hover`, `selection`, `unread`, `unreadSoft`, `messageText`, `success`, `warningBackground`, `warningText`.

Mockup'taki kısa adlar (`msgBg` vb.) bu adlarla değiştirilir.

**Biçim.** Yeni anahtarlar `#RRGGBB` ya da `#RRGGBBAA` alır. Ortak dokuz anahtar `#RRGGBB` kalır, çünkü Windows sürümü onlarda saydamlık kabul etmiyor.

**Uyumluluk.**

- Eksik anahtar varsayılan paletten (Buzul) gelir; bilinmeyen anahtar yok sayılır. Böylece Windows'tan dışa aktarılmış bir set Linux'ta açılır.
- Linux'tan dışa aktarılan set de Windows'ta açılır; Windows yalnızca ortak dokuz anahtarı okur.

**Hazır paletler.** Buzul, Lagün, Kehribar, Grafit (mockup'takiler). Ayrıca yüksek karşıtlıklı bir palet ("Yüksek karşıtlık"); bu benim kararım, bkz. bölüm 11.

**Ayarlar > Görünüm > Renk seti:**

- Palet kartları önizlemeli; seçim tüm uygulamayı anında değiştirir.
- Altında bütün renkler değerleriyle listelenir.
- Düğmeler: Yeni set, Düzenle (her renk açık ve koyu için ayrı, renk seçiciyle, okunabilirlik notuyla), İçe aktar, Dışa aktar, Sil.

## 7. Ekranlar ve işlevler

Her ekranın düzeni Windows sürümündeki XAML dosyasından alınır. Aşağıdaki liste o dosyaların ve README'nin özetidir; ayrıntıda (sıra, metin, kısayol) kaynak dosya geçerlidir. Metinler `Strings.resx` / `Strings.en.resx`'ten aynı anahtarlarla gelir.

### 7.1 Kabuk (`ShellPage.xaml`)

- Solda simgeli gezinme çubuğu: ☰ (220 px'e açılır, etiketli), Posta (Ctrl+1), Takvim (Ctrl+2), Kişiler (Ctrl+3); altta Ayarlar.
- Otomatik yanıt açıkken içeriğin üstünde uyarı şeridi ("Otomatik yanıtlar … tarihine kadar gönderiliyor.") ve "Kapat".
- F6 / Shift+F6 sayfanın bölmeleri arasında dolaşır. Ctrl+Shift+I Gelen Kutusu'na gider.

### 7.2 Oturum açma (`LoginPage.xaml`)

- 460 px kart: logo ve "Postacı", tanıtım satırı.
- Alanlar: e-posta adresi; kullanıcı adı (isteğe bağlı, ŞİRKET\kullanıcı ipucu); parola, altında Caps Lock uyarısı ve alanın kendi hatası.
- "Parolamı hatırla"; altındaki açıklama sistem anahtarlığını anlatır.
- "Sunucu adresini elle gir" linki ile EWS adresi alanı ve ipucu açılır.
- Alana bağlı olmayan hatalar için hata şeridi. Bağlanırken ilerleme, alanlar kilitli. Bağlan, ve gerektiğinde Vazgeç.
- Autodiscover ile sunucu bulma.
- **Linux farkı:** "Oturum açma yolu" seçimi (Windows oturumu) yok.

### 7.3 Posta (`MailPage.xaml`)

**Sütunlar.** Klasörler 260 px (180–480), liste 400 px (280–900), okuma bölmesi kalan alan; ayırıcılarla boyutlandırılır, genişlikler hatırlanır.

**Klasör bölmesi:**

- Üstte "Yeni posta" (Ctrl+N) ve "Gönder/Al" (F9).
- Hesap: 32 px fotoğraf veya baş harfler, ad ve adres.
- Klasör ağacı:
  - Derinliğe göre girintili; alt klasörü olanın sağ ucunda açma oku.
  - Okunmamış sayısı mavi balonda, ad kalın; Taslaklar'da sayı gri.
  - Klasörler iletilerin bırakılabileceği hedeflerdir.
  - Sıkı/rahat yoğunluk.
  - Gizli sistem klasörleri gösterilmez.
- Bağlantı yokken altta "Bağlantı yok" şeridi, ayrıntısı ve yeniden bağlan düğmesi.

**İleti listesi:**

- Arama kutusu ("Ara: sözcük, kişi ya da konu", Ctrl+E). Arama sunucu tarafında yapılır, AQS destekli. Ararken [bu klasör | Tüm klasörler] seçimi; tüm klasör sonuçlarında satırda klasör etiketi var.
- Süzgeç düğmeleri: Okunmamış, Ekli, Önemli.
- Başlık satırı: klasör adı (aramada ayrıntıyla), ilerleme halkası, "Birden çok ileti seç" ve "Konuşmaya göre grupla" düğmeleri.
- Gün başlıkları: Bugün, Dün, Bu hafta, Geçen hafta, Bu ay, sonra "Ekim 2026" gibi aylar.
- Satır:
  - Solda okunmamış noktası; konuşma görünümünde açma oku; 32 px avatar.
  - Birinci satır: gönderen (Gönderilmiş Öğeler'de alıcı), ileti sayısı balonu, saat.
  - İkinci satır: konu; sağ ucunda, saatin altında toplantı, yüksek önem ve ek simgeleri.
  - Üçüncü satır: önizleme. Sıkı görünümde önizleme yok.
  - Saat biçimi `MailFormat` ile: bugün ve "Dün" başlığında yalnızca saat, 7 gün içinde gün ve saat, sonrası kısa tarih.
- Konuşma görünümü: ok ya da → / ← konuşmayı altında girintili açar ve kapatır; her ileti tek başına açılabilir.
- Çoklu seçim: Ctrl/Shift tıklama, Ctrl+A, seçme kipi (Esc ile çıkılır). Sürükleyip klasöre bırakma.
- Liste 50'şer yüklenir; altta "Daha fazla yükle". Uzun listede sanal kaydırma.
- Yüklenirken iskelet satırlar. Boş durumda simge, metin, ayrıntı ve "süzgeçleri temizle".
- Hata şeridi.
- Silme onay sormaz; listenin altında birkaç saniye "Geri al" çubuğu çıkar (Ctrl+Z da çalışır). Silinmiş Öğeler'de kalıcı silme onaylıdır.
- Altta "{n} öğe" / "{n} konuşma" durum satırı, aramada gizli.

**Okuma bölmesi:**

- Araç çubuğu:
  - Etiketli düğmeler: Yanıtla (Ctrl+R), Tümünü yanıtla (Ctrl+Shift+R), İlet (Ctrl+F); Taslaklar'da "Taslağı düzenle".
  - Ayırıcıdan sonra yalnızca simgeli: Sil (Ctrl+D, Del), Taşı (klasör seçici, Ctrl+Shift+V), Okundu/Okunmadı (Ctrl+Q / Ctrl+U).
  - "…" altında Yazdır (Ctrl+P).
- Boş durum: simge, "Okumak için bir ileti seçin", okunmamış sayısı ya da "Hepsini okudun.", "İlk okunmamışı aç".
- Çoklu seçimde: Okundu yap, Okunmadı yap, Taşı, Sil.
- İçerik:
  - Konu (önem simgesiyle); koyu gösterimde "Açık arka plan" düğmesi.
  - Tek ileti: 40 px avatar; gönderen adı link (kişi kartını açar), adres, sağda tarih; Kime ve varsa Bilgi satırları; bu satırlardaki adlar da kişi kartını açar.
  - Konuşma: "Bu konuşmada n ileti", "Tümünü aç"; iletiler yeniden eskiye, alıntılar tekrarlanmadan.
  - Ekler:
    - 240 px kartlar; açılır ok ile Aç / Farklı kaydet.
    - Birden çoksa özet ve "Tümünü kaydet".
    - Ekli e-postalar `.eml` olarak kaydedilir.
  - Toplantı daveti kartı:
    - Takvim sayfası, saat ve süre, yer; boş/çakışma durumu.
    - Kabul et / Belki / Reddet; "Takvimde göster".
    - Yanıtlanmış hâli ve "Yanıtı değiştir"; iptal hâli ve "Takvimden kaldır".
  - Uzak resim şeridi ve "Resimleri göster".
  - Gövde.
  - Ctrl + fare tekerleği yakınlaştırır.
- Okundu sayma: seçince, birkaç saniye sonra ya da hiçbir zaman (Ayarlar). Okundu bilgisi istenen iletiye sessizce bilgi gönderilmez.

**Kişi kartı** (`PersonCard.cs`), adın altında açılan 440 px kart:

- 56 px fotoğraf, ad, unvan, "departman · şirket".
- Bugünkü durum.
- Adres ve kopyala; ofis; telefonlar (tıklayınca arama bağlantısı, `tel:`).
- Düğmeler: E-posta gönder, Dosya gönder, Toplantı ayarla.
- Otomatik yanıt şeridi.
- Kuruluş zinciri (en üstten, girintili) ve doğrudan bağlı çalışanlar; adlara tıklamak o kişinin kartını açar.
- Dağıtım listesinde üyeler.
- Rehberde olmayan adreste "Bu adres şirket rehberinde yok."
- Yüklenirken soluk yer tutucu çubuklar.

### 7.4 Yazma penceresi (`ComposeView.xaml`, `HtmlEditor.cs`, `RecipientBox`)

- Ayrı pencere, 920×760, başlığı konu.
- Araç çubuğu: Gönder (vurgu, Ctrl+Enter), ayırıcı, Dosya ekle, Taslak kaydet (Ctrl+S), Yüksek önem; sağda "Taslak kaydedildi · 17:52".
- Alıcı alanları (Kime, Bilgi, Gizli):
  - Kişi etiketleri. Her etikette baş harf (kuruluş dışında küre simgesi) ve ✕ ile kaldırma; Backspace son etiketi siler; etikete tıklamak kişi kartını açar.
  - Otomatik yanıt gibi MailTips uyarısı olan alıcının etiketi uyarı renginde.
  - Rehberden otomatik tamamlama; `;` ya da Enter ile adres etiketi olur.
  - "Bilgi · Gizli" Kime kutusunun sağ ucunda; tıklanınca o satır açılır.
- Konu.
- "Alıcılar hakkında" (MailTips) bilgi şeridi; göndermeyi engellemez.
- Düzenleyici (bölüm 5.4). Dosyalar sürüklenince "Eklemek için bırakın" katmanı.
- Yanıt ve iletmede özgün ileti, pencere açılırken oluşturulan taslaktan düzenleyiciye yüklenir. "Özgün ileti gönderilince eklenecek" satırı Windows'taki koşullarla.
- Ek alanı yalnızca ek varken: başlık ("2 ek · 1,1 MB"), "Dosyaları buraya sürükleyip bırakabilirsiniz", 220 px kartlar ve "Taslaktan kaldır".
- Ek hatırlatması: metin bir eke değiniyor ama ek yoksa göndermeden önce sorulur.
- İmza otomatik eklenir.
- Kaydedilmemiş değişiklikle kapatırken uyarı. Gönderilmeden kapatılan pencerenin otomatik taslağı silinir.
- Gönderme akışı Windows'takiyle aynı: `GetItem` → `CreateItem(SaveOnly)` + `ReplyToItem`/`ForwardItem` → `UpdateItem` → `CreateAttachment`/`DeleteAttachment` → `SendItem`. Eksiz yeni ileti tek `CreateItem(SendAndSaveCopy)` ile gider.

### 7.5 Takvim (`CalendarPage.xaml`, `WeekGridView.cs`)

**Sütunlar.** Ay 316 px (264–480), hafta kalan alan (en az 360), ayrıntılar 400 px (280–900). Ayrıntılar yalnızca bir etkinlik seçiliyken görünür.

**Sol sütun:**

- "Yeni etkinlik".
- Ay takvimi: kısaltılmış gün adları; etkinliği olan günün altında nokta; bugün vurgulu; önceki ve sonraki ayın günleri soluk.

**Gündem kartı:**

- Başlık: aralık metni ("7–13 Aralık 2026") ve ilerleme halkası.
- Satır: Bugün, ‹ ›, Gün/Hafta/Ay seçimi, Yenile.
- Gün ve hafta saat ızgarasıdır:
  - Gün başlıklarında bugün vurgu etiketinde.
  - "Tüm gün" satırı.
  - Çakışan etkinlikler yan yana.
  - Etkinlik bloğu, durum renginin açık tonu ve solda koyu şerit.
  - Bitmiş ve iptal edilmiş etkinlikler soluk.
  - Bugün ve hafta sonu hafif renkli.
  - Bugün sütununda başında nokta olan "şimdi" çizgisi.
  - Sürükleyerek taşıma (15 dakikalık adımlarla, günler arasında); alt kenardan çekerek bitiş değiştirme; boş saate çift tıklayınca o saatte yeni etkinlik.
- Ay görünümü gün başlıklı ajanda listesidir: renk şeridi, saat, konu, yer, yanıt satırı ya da yanıt rozeti; boşsa "Bu aralıkta etkinlik yok".
- Geri al çubuğu ve "{n} etkinlik" durum satırı.

**Ayrıntılar:**

- Araç çubuğu:
  - Çevrimiçi toplantıysa "Toplantıya katıl".
  - Kendi etkinliğinde Düzenle; davette "Yanıtınız:" Kabul et / Belki / Reddet, verilen yanıt basılı.
  - Ayırıcı; "Sil / iptal et".
  - Sağda ✕ (Esc).
- İçerik:
  - Konu.
  - Takvim sayfası, saat, "Bugün"/"Yarın" rozeti, yer ve düzenleyen.
  - Yanıt bekleyen davette boş/çakışma durumu.
  - Hazırlık kartı: Katılım sayıları (kabul, belirsiz, yanıt yok, reddetti), yanıt vermeyenler, katılımcılar renkli noktayla (önce düzenleyen), isteğe bağlılar, davetteki ekler.
  - Davet metni.
- Yinelenen etkinlikte düzenleme ve silmede "yalnızca bu tekrar mı, tüm seri mi" sorusu.
- Düzenlediğiniz toplantı iptal edilince katılımcılara bildirim gider.

**Yeni / düzenlenen etkinlik** (`AppointmentDialog.xaml`), 600 px form:

- Başlık: Yeni etkinlik, Etkinliği düzenle, Toplantıyı düzenle ya da Seriyi düzenle.
- Seri bilgisi şeridi.
- Konu; Katılımcılar (yazma penceresindeki etiketli kutu).
- Tüm gün.
- Başlangıç ve bitiş (tarih ve 15 dakikalık saat), bitişin yanında süre.
- "Uygunluğu göster": sizin ve katılımcıların 07–20 meşgul blokları, önerilen saat tüm satırları kesen bant, altında renk açıklaması.
- Konum; Yinele (Yinelenmez, Her gün, Her iş günü, Her hafta, Her ay, Her yıl) ve Son tekrar.
- Anımsatıcı; Durumum (renk karesiyle); Açıklama.
- Düğme: katılımcı varsa "Gönder" (düzenlemede "Güncellemeyi gönder"), yoksa "Kaydet"; ayrıca İptal.

**Anımsatıcılar.** Dakikada bir `GetReminders` okunur, ekranda kalan bildirim gösterilir. *Ertele* (5 dk–1 sa) ve *Kapat* Exchange'e yazılır; başka yerde kapatılanın bildirimi kaldırılır. Toplantı bağlantısı varsa bildirimde "Toplantıya katıl" düğmesi. Teams, Zoom, Google Meet, Webex ve Jitsi tanınır; kurum sunucuları Ayarlar'dan eklenir.

### 7.6 Kişiler (`ContactsPage.xaml`, `ContactDialog.xaml`)

**Sütunlar.** Liste 400 px (320–900, pencere zemininde), ayrıntı kartı kalan alan.

**Liste:**

- "Yeni kişi".
- [Kişilerim | Şirket rehberi] seçimi.
- Arama; rehberde yazdıkça arar, "Ad, soyad ya da e-posta" ipucu var.
- Kişilerimde harf başlıkları; rehber sonuçları başlıksız.
- Satırda 32 px avatar (rehber fotoğrafı), ad, ikinci satır.
- "Daha fazla yükle"; geri al çubuğu; "{n} kişi" / "{n} sonuç".

**Ayrıntı:**

- Araç çubuğu: E-posta, Dosya gönder, Toplantı; rehberde "Kişilerime ekle"; kendi kişilerinde ayırıcı, Düzenle ve Sil.
- Kart:
  - 72 px fotoğraf, ad, unvan, "departman · şirket".
  - Adres ve kopyala; İş ve Cep telefonları.
  - Rehberden gelen bölümler: kişi kartının bugünkü durum, ofis, kuruluş ve bağlı çalışanlar kısımları.

**Kişi diyaloğu** (460 px): üç grup.

1. 48 px baş harf önizlemesi (harfler addan, renk adresten), Ad, Soyad.
2. E-posta, İş telefonu, Cep telefonu.
3. Şirket, Unvan, Departman.

Kaydet ve İptal. Başlık "Yeni kişi" ya da "Kişiyi düzenle".

### 7.7 Ayarlar (`SettingsPage.xaml`)

Solda "Ayarlar" başlığı, "Ayar ara" kutusu (Ctrl+E, sonuçta simge, ad, yol, kısayol tuşları) ve bölüm listesi. Sağda seçili bölümün kartları. Kartlar ve açılır bölümler Windows'taki sırayla; kapalı açılır bölüm güncel değerini gösterir.

| Bölüm | İçerik |
|---|---|
| Posta | **Okuma:** okundu işaretleme zamanı (saniyeyle), uzak resimler. **Yeni posta:** denetim aralığı, bildirimler, Sessiz saatler (saat aralığı, hafta sonu, toplantıdayken, yüksek önemliler yine bildirilsin). **Yazma:** ek hatırlatması, imza (biçimli düzenleyici, yazarken kaydedilir, "Kaydedildi"). |
| Takvim | Etkinlik anımsatıcıları; kurumun toplantı adresleri. |
| Otomatik yanıtlar | Gönder aç/kapa; yalnızca bu zaman aralığında (başlangıç, bitiş); kuruluş içine metin; kuruluş dışına (aç/kapa, Yalnızca kişilerime / Herkese, iç yanıtı kopyala, metin); "Otomatik yanıtları kaydet" ve kaydedilmemiş değişiklik uyarısı. |
| Görünüm | **Tema ve renkler:** Tema (Sistem ayarını kullan, Açık, Koyu); Renk seti (bölüm 6.3); *Saydam paneller* (Linux); *Pencere başlığı* (Linux); Koyu temada iletiler de koyu. **Listeler:** ileti listesi yoğunluğu, kişi fotoğrafları, klasör listesi yoğunluğu. **Dil:** Sistem ayarını kullan, Türkçe, English; "Şimdi yeniden başlat". |
| Yazı tipleri | Arayüz (yazı tipi, boyut, örnek satır; yeniden başlatma); İleti okuma (varsayılan yazı tipi, yakınlaştırma, iletilerin yazı tiplerini değiştir, örnek); Yeni ileti yazma (yazı tipi, boyut, örnek). Yazı tipi listesi fontconfig'den. |
| Uygulama | Kapatınca sistem tepsisine küçült; tek renkli tepsi simgesi; *Oturum açılışında başlat* (Linux adı); klavye kısayolları listesi. |
| Hesap | Ad, adres ve "Oturumu kapat"; kayıtlı parola (anahtarlıkta) ve Sil; sunucu adresi ve kopyala. |
| Hakkında | Sürüm; gizlilik notu; tanılama günlüğünü aç. |

### 7.8 Klavye kısayolları

Windows'taki `Helpers/Shortcuts.cs` listesi aynen geçerli:

- **Gezinme:** Ctrl+1/2/3, Ctrl+Shift+I, F6, Shift+F6.
- **Posta:** Ctrl+N, Ctrl+R, Ctrl+Shift+R, Ctrl+F, Ctrl+D / Del, Ctrl+Shift+V, Ctrl+Q, Ctrl+U, Ctrl+P, Ctrl+E, Ctrl+A, → / ←, Esc, F9, F5.
- **Yazma:** Ctrl+Enter, Ctrl+S, Ctrl+B/I/U.
- **Takvim:** Ctrl+N.
- **Ayarlar:** Ctrl+E.
- **Her yerde:** Ctrl+Z (geri al).

### 7.9 Arka plan davranışları

- **Anında yeni posta:** Bütün klasörlere EWS akış aboneliği (`Subscribe` + `GetStreamingEvents`). Bağlantı 10 dakikada bir yenilenir; düşerse 15 sn'den 5 dk'ya artan aralıklarla yeniden denenir. Yedek olarak ayardaki aralıkla yoklama yapılır.
- **Bildirim:** daha önce görülmemiş okunmamış ileti için bildirim gösterilir; sessiz saatlere uyulur.
- **Sunucu meşgulse:** `ErrorServerBusy` alınınca sunucunun söylediği kadar (en fazla 30 sn) beklenir, iki kez yeniden denenir.
- **Bağlantı kopukken:** klasör bölmesinde "Bağlantı yok" şeridi; bağlantı dönünce kendiliğinden yeniden bağlanılır.
- **Tepsi:** okunmamış sayısı; menüde Aç, Yeni posta, Yeni postaları denetle, Çıkış.

## 8. Başarım hedefleri

| Ölçü | Hedef |
|---|---|
| Pencerenin görünmesi | Soğuk açılışta 1,5 sn altı |
| 10.000 iletilik klasörde kaydırma | Takılmadan (60 kare/sn'ye yakın); sanal liste |
| Bellek | Posta sayfası açık, tek pencere: 300 MB altı |
| Saydam paneller | Tümleşik ekran kartında takılma olursa "Saydam paneller"i kapatmak yeterli olmalı |

Ölçümler Aşama 0'daki denemede ve her aşamanın sonunda WSLg'de yapılır. WSLg kendi Wayland bileşimcisini (Weston) ve sanal ekran kartını kullandığı için sayılar gerçek bir Linux masaüstüne göre yaklaşıktır; bulanıklık başarımının kesin ölçümü sürüm öncesi gerçek bir Linux bilgisayarında yapılır (bölüm 10).

## 9. Yapım sırası

Planı yazarken başlangıç noktası olarak önerilir:

Her aşama bir öncekinin üstüne kurulur; aşamaların sonunda kullanıcıya ara sürüm verilmez, ilk sürüm Aşama 8'in sonunda çıkar.

0. **Deneme (atılabilir), WSL'de.**
   - Geliştirme ortamının kurulumu: WSL'de Rust, WebKitGTK 4.1 ve GTK geliştirme paketleri, Dioxus CLI.
   - Dioxus penceresi, kendi başlık çubuğu (sürükleme, boyutlandırma), buzlu cam, 10.000 satırlık sanal liste, betiksiz iframe'de ileti gövdesi.
   - Kullanıcının ofis hesabıyla NTLM bağlantısı: `GetFolder` (Gelen Kutusu) ve tek bir `FindItem`. Kullanıcı parolayı kendisi girer; çıktıda yalnızca sayılar ve sunucu sürümü (`ServerVersionInfo`) görünür. Bu deneme sunucunun sürümünü, Genişletilmiş Koruma'nın açık olup olmadığını ve sertifikanın WSL'de güvenilir sayılıp sayılmadığını da ortaya çıkarır (kurum içi bir sertifika yetkilisiyse kök sertifikanın WSL'e eklenmesi gerekir).
   - Başarım ölçümleri.
   - Sonuçlar 4.3'teki seçimi doğrular ya da yedek planı (libcurl) açar.
1. **`postaci-ews` ve sahte sunucu testleri.** Windows testlerindeki istek ve yanıt örnekleri fikstür olarak kullanılır.
2. **Kabuk, oturum açma, posta okuma.** Klasörler, liste, konuşmalar, okuma bölmesi, arama, ekler.
3. **Yazma penceresi.**
4. **Takvim** ve etkinlik diyaloğu.
5. **Kişiler** ve kişi diyaloğu, kişi kartı.
6. **Ayarlar**, renk setleri, otomatik yanıtlar.
7. **Masaüstü uyumu:** bildirimler, anımsatıcılar, tepsi, başlangıç, tek örnek.
8. **Paketleme.**

## 10. Doğrulama

- **Mantık:** `postaci-ews` ve `postaci-core` sahte EWS sunucusuna karşı test edilir; Windows sürümündeki test senaryoları Rust'a taşınır.
- **Arayüz:** `--demo` ile örnek posta kutusunda her ekran mockup'la ve Windows sürümünün güncel XAML'iyle karşılaştırılır. Windows sürümü bu iş için çalıştırılmaz (tek örnekli, açıksa gerçek posta kutusunu gösterir); kullanıcı demo kipinde ekran görüntüsü verirse onlar da kullanılır. Kullanıcının gerçek posta kutusu bu iş için kullanılmaz.
- **Eşleşme listesi:** Bölüm 7'deki her madde bir denetim satırıdır. Windows sürümünde `96d1e71` sonrasında yapılan değişiklikler de bu listeye eklenir.
- **Gerçek sunucu:** Her aşamanın sonunda o aşamanın EWS işlemleri kullanıcının ofis hesabında bir kez denenir (kullanıcı oturum açar). Yazan işlemler (gönderme, silme, takvim, kişi, otomatik yanıt) yalnızca bu deneme için oluşturulmuş öğeler üstünde ve kullanıcının kendisine gönderilen iletilerle yapılır.
- **WSL'de neler denetlenebilir:** Pencere, başlık çubuğu, bütün ekranlar, renkler, klavye, yazma, ileti gövdesi, anahtarlık (WSL'de `gnome-keyring` çalıştırılarak), bildirimler (bir bildirim sunucusu çalıştırılarak, ör. `dunst`), tek örnek (D-Bus). Tepsi, görev çubuğu rozeti ve oturum açılışında başlatma için WSLg'de bir masaüstü yok: bunlar D-Bus düzeyinde test edilir (SNI ve LauncherEntry iletilerinin doğru gittiği; autostart dosyasının doğru yazıldığı).
- **Sürüm öncesi gerçek masaüstü denetimi:** GNOME (Wayland) ve KDE Plasma 6 (Wayland ve X11) gerçek bir Linux bilgisayarında ya da tam masaüstlü bir sanal makinede bir kez baştan sona denenir: başlık çubuğu düğmeleri, tepsi, rozet, bildirim eylemleri, başlangıç, bulanıklık başarımı. Bu, Aşama 8'in parçasıdır.

## 11. Benim verdiğim kararlar (kontrol için)

Bunlar kullanıcıyla konuşulmadı; kurucu ya da kullanıcı değiştirebilir.

1. Üç katmanlı crate yapısı (4.2, 5.1).
2. HTTP için reqwest + rustls + sistem sertifika deposu; NTLM için `sspi`; yedek plan libcurl (4.3).
3. Tepsi için StatusNotifierItem; GNOME'da eklenti yoksa tepsi ayarı kapalı (5.2).
4. Plus Jakarta Sans uygulamayla gelir; sistem yazı tipine geçilebilir (6.1).
5. Palet anahtar adları ve ortak dokuz anahtarın `#RRGGBB` kalması (6.3).
6. Hazır paletlere bir "Yüksek karşıtlık" paleti eklenmesi. Windows sürümü yüksek karşıtlık temalarını destekliyor; Linux'ta bunun karşılığı bu palet.
7. Ayar dosyalarının XDG klasörlerinde, Windows'takiyle aynı JSON biçiminde olması (5.2).
8. Metinlerin `Strings.resx`'ten aynı anahtarlarla alınması ve yeniden üretme aracı (bölüm 3); biçim (resx'ten üretilen Fluent ya da JSON) kurucunun seçimi.
9. Desteklenen en eski dağıtımlar (bölüm 3).
10. Ekranlar Windows sürümü çalıştırılmadan, mockup ve XAML ile denetlenir (bölüm 10).
11. WSL'de denetlenemeyen masaüstü parçalarının D-Bus düzeyinde test edilip sürüm öncesi gerçek masaüstünde bir kez denenmesi (bölüm 10).

## 12. Kurucuya bırakılanlar

- Dioxus içinde durum yönetiminin biçimi (sinyaller, bağlam), bileşen bölümlemesi.
- Sanal liste, hafta ızgarası ve uygunluk çizelgesinin iç yapısı (davranışları bölüm 7'de).
- XML ayrıştırıcı (`quick-xml` önerilir) ve SOAP şablonlarının yazılışı.
- Windows saat dilimi eşleme tablosunun nasıl gömüleceği.
- Paketleme biçimi (Flatpak, AppImage, .deb/.rpm) ve uygulama kimliği; Aşama 8'e gelince kullanıcıya seçenekler sunulur.

## 13. Kurucu denetiminden sonra kullanıcının verdiği cevaplar

- Depo ayrı olacak (bölüm 3).
- Geliştirme ve deneme WSL'de (bölüm 3, 8, 10).
- Gerçek sunucu denemeleri kullanıcının Windows'ta kullandığı ofis hesabıyla (bölüm 3, 9, 10).
- Önce her şey uçtan uca yazılır, ilk sürüm hepsi bitince çıkar (bölüm 3, 9).

Açık soru kalmadı.
