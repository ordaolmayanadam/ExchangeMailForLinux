# Postacı (Linux): Claude Code çalışma notu

Bu proje 2026-12-18'de Windows'taki geliştirme makinesinden (WSL 2) ofisteki Fedora 45 KDE makinesine devredildi. Önceki oturumların kalıcı belleği yanında gelmedi; bilinmesi gerekenler burada. Ayrıntı için önce README, sonra aşağıda adı geçen belgeler okunur.

## Proje

- **Ne:** Postacı'nın Linux sürümü. Postacı, şirket içi Exchange Server'a EWS ile bağlanan bir posta, takvim ve kişiler uygulaması; Windows sürümü WinUI 3 ve .NET ile yazılmış. Bu depo onu Rust ve Dioxus 0.7 (masaüstü, WebKitGTK) ile yeniden yazıyor.
- **Yapı:** Cargo çalışma alanı, edition 2024. Crate'ler:
  - `postaci-ews`: EWS istemcisi.
  - `postaci-core`: görünüm modelleri ve metinler; Dioxus'a bağlı değil.
  - `postaci-demo`: Exchange'siz örnek posta kutusu (`--demo`).
  - `postaci-app`: arayüz.
- **1.0.0'a kadar doğruluk kaynağı Windows sürümüydü** (taşınan ekranların davranışı için hâlâ bakılır): C# deposu `ExchangeMail`, dal `deneme/duzen`, commit `96d1e71`.
  - Ekranlar için `.xaml` ve ViewModel'ler, metinler için `ExchangeMail.Core/Localization/Strings.resx` okunur, örneğin `git -C <yol> show 96d1e71:<dosya>`.
  - Bu makinede C# deposunun nerede olduğu bilinmiyor; gerekince kullanıcıya sorulur.
  - Mağaza görüntüleri ve README resimleri eskidir, kullanılmaz.
  - WinUI denetimlerinin XAML'de yazmayan yerleşik davranışları da taşınır (ör. jeton kutusundaki ✕ ve Backspace ile silme).
- **Kullanıcının kararları:**
  - **Windows'a bağlılık bitti (2026-12-24):** Linux sürümü kendi yolundan gider; yeni işlevler Windows'ta olmasa da eklenir, `Strings.resx` yalnız ortak metinlerin kaynağıdır. Aşağıdakiler 1.0.0'a kadarki kararlardı.
  - İşlevler ve ekran yerleşimleri Windows'la aynı; görünüm farklı ("Buzul": yumuşak geçişli zemin üstünde buzlu cam paneller).
  - Seçili öğenin solunda vurgu çizgisi yok; seçim yalnız zeminle gösterilir.
  - Bütün renk paleti değiştirilebilir, açık ve koyu temada.
  - Uygulama kendi başlık çubuğunu çizer; sistem başlık çubuğu bir seçenektir.
  - Kerberos ve tek oturum açma yok; NTLM (kanal bağlamayla) ya da Basic.
  - İlk sürüm ancak Windows'la tam eşlikte çıkar; arada yalnız posta içeren bir sürüm yok.

## Durum

- **Aşama 0–5 bitti** (posta, yazma, takvim, kişiler) ve main'e birleşti (PR #10, #11).
- **Aşama 6 (Ayarlar) bitti** ve main'e birleşti (PR #12).
- **Aşama 7 (masaüstü uyumu) bitti** ve main'e birleşti (PR #13). Bildirimler, anımsatıcılar, tepsi, rozet, tek örnek, oturum açılışında başlatma, yazdırma.
- **Aşama 8 (paketleme) bitti** ve main'e birleşti (PR #17). RPM ve AppImage GitHub Actions'ta derlenir (`.github/workflows/paket.yml`); uygulama kimliği `io.github.ordaolmayanadam.Postaci`. **v1.0.0** 2026-12-21'de yayımlandı (etiket `v1.0.0`, sürüm sayfasında RPM, AppImage, SHA256SUMS). Etiketi kullanıcının onayıyla Claude gönderir. Depo herkese açık.
- **Küçük bulgular** bitti ve main'e birleşti (PR #18): son incelemelerde ertelenen bulgular kapatıldı (`docs/kararlar.md`, "Ertelenen bulgular"). **v1.0.1** 2026-12-22'de bunlarla yayımlandı.
- **1.0.2** (`golge-ve-iletme`, 2026-12-22): kullanıcının bulduğu hatalar: iletmede `ErrorInvalidAttachmentId`, Çıkış'ı durduran yazma penceresinin arkada kalması, açılır pencerelerde gölge yok. Gölge sayfada, saydam payda çizilir; pay masaüstüne bildirilmez (`docs/kararlar.md`, "1.0.1 sonrası"). Günlük sunucu hatasının EWS kodunu yazar.
- **1.0.3** (`kart-ve-cerceve`, 2026-12-22): kendi başlık çubuğuyla pencere GTK'nın istemci tarafı çerçevesinde; gölgeyi tema çizer (1.0.2'nin sayfada çizdiği gölge görev yöneticisi önizlemelerinde koyu kenar bırakıyordu). Kişi kartı parçaları gelince ya da en çok 700 ms sonra açılır, önceki kişiyi göstermez (kullanıcı 700 ms'de kalmasını seçti). Kaydırma çubukları kenardan içeride.
- **1.0.4** (`animsaticilar`, 2026-12-22): konumda yalnız toplantı sunucusu da Katıl düğmesini getirir; ertele ve kapat Exchange'e ChangeKey'le gider; testler gerçek günlüğe yazmaz; Fedora 44 RPM'i ve deb (Debian 12'de derlenir, Debian 13 ve Ubuntu 24.04'te de denenir). Anımsatıcılar sistem bildirimi olarak kalıyor (kullanıcının kararı).
- **Aşama 9a / 1.1.0** (`takvim-paylasimi`, 2026-12-22): yerel ajanlar takvimi okuyabilir: `postaci mcp` (MCP, stdio) → oturum veriyolu → açık Postacı. Kapalı gelir, salt okunur; ne verildiğine yalnız `postaci_core::calendar_share` karar verir (`docs/ajanlar.md`). Kullanıcı ajanların katılımcı ve açıklamaları da görmesini istedi. 
- **1.1.1** (`silme-ve-bosluk`, 2026-12-22): geri bildirimden: silinen ya da taşınan iletiden sonra klavye odağı sıradaki iletiye geçer (Delete tıklamadan yine çalışır); Geri al çubuğunun alt boşluğu.
- **Aşama 9b / 1.2.1** (`plasma-takvimi`, 2026-12-22; `v1.2.0` etiketi var ama sürümü yayımlanmadı: sınama günün saatine takıldı, kullanıcı 1.2.1 ile çıkmayı seçti): Plasma 6 için panel aracı (`plasma/`, yalnız QML): saat, ay takvimi, günün etkinlikleri, sıradaki toplantı; tıklayınca Postacı'da açılır. İzin `share_calendar_panel`, kapalı gelir (`docs/panel-araci.md`). Kullanıcı saatin eklentisi yerine saati de içeren ayrı bir araç istedi.
- **1.2.1** (`klasoru-bosalt`, 2026-12-23): "Klasörü boşalt" Gönderilmiş Öğeler'de ve kişinin klasörlerinde de; Silinmiş Öğeler'e taşır. Gelen Kutusu, Taslaklar ve Giden Kutusu'nda yok.
- **1.2.2** (`koyu-govde-ve-renkler`, 2026-12-23): koyu ileti masaüstünün temasına bakmaz (açık masaüstünde siyah metin); Buzul'un sağ alt köşesi buz mavisi; panel aracında özel günler tarihin altında not; konunun ortasına yazınca imleç sona kaçmaz (`use_model` modelin kendi sayacına bakar). Kullanıcı 1.2.1'i kurdu, etkinlikler panelinde göründü.
- **1.2.3** (`hizalama-ve-ayraclar`, 2026-12-24): tasarım turu: bölmelerde tek sol kenar (`--edge`), ekler tek satırlık kutular (kullanıcı dört taslaktan D'yi seçti), silik konuşma ayraçları, dar okuma bölmesinde yalnız simgeli yanıt düğmeleri, katılımcılar yanıtlarına göre sıralı (kullanıcının sırası: kabul, ret, yanıtsız). Kullanıcı 1.2.2'yi denedi, hepsi çalıştı.
- **1.2.4** (`yazma-ekleri`, 2026-12-24): geri bildirimden: dosyalar yazma penceresinin her yerine bırakılabilir (önce hiç çalışmıyordu), ek alanı hep görünür, ana pencere bırakıldığı boyutta açılır, alıcı hapındaki ad ortada. Kullanıcı derlemeyi denedi.
- **1.3.0** (`degisiklik-gunlugu`, 2026-12-24): komut paleti (Ctrl+K): komut, klasör, taşıma, ayar, rehberden kişi, iletilerde arama; mantığı `postaci_core::palette`. Windows'ta olmayan ilk büyük işlev. Sürüm notları `CHANGELOG.md`'den; README'de ekran görüntüsü.
- **1.3.1** (`filtre-ve-kisayollar`, 2026-12-25): geri bildirimden: süzgeç açıkken gelen yeni posta listeye düşer (kelimeyle aramada düşmez); bütün kısayollar ileti metnindeyken de çalışır.
- **1.4.0** (`kisi-karti`, 2026-12-28): Windows'un 0.9.2'sinden: kişi kartında günün şeridi ve kişiden gelen son üç ileti (kullanıcı yalnız gelenleri seçti), şirket dışından kişiler kişilerden tamamlanır ya da eklenir; geçmiş davette "Bu toplantının zamanı geçti".
- **1.5.0** (`noclick`, 2026-12-28): kullanıcının isteği: iletideki bağlantılar tarayıcıda `noclick_` eklenmiş adresle açılır (`…com.noclick_tr`), sayfa yüklenmez. Ayar kapalı gelir (`disarm_links`); `postaci_core::message_html::links`.
- **1.6.0** (`ileti-satiri`, 2027-01-02): kullanıcının isteği: ileti satırında gönderen → konu → ileti sırası Apple Mail'deki gibi belirgin; önizleme 1 ya da 2 satır (`message_preview_lines`, 1 gelir; kullanıcının seçimi).
- **Sürüm çıkarmak:** `[workspace.package]` sürümü, `plasma/package/metadata.json` sürümü, AppStream kaydına yeni `<release>` (en üste), RPM `%changelog`'a yeni satır ve `CHANGELOG.md`'ye yeni bölüm (en üste, Türkçe, kullanıcının göreceği değişiklikler; sürüm sayfasının notları buradan gelir, `packaging/release-notes.sh`); testler beşinin aynı sürümde olduğunu denetler. Bir PR ile main'e, sonra `vX.Y.Z` etiketi.
- **Sırada:** paketlerin kullanıcı denetimi (`docs/gelistirme.md`, Aşama 8) ve kullanıcının bulduğu hatalar (1.0.x). GNOME'da denetim yapılmaz (kullanıcının kararı).
- **Gerçek masaüstü ve sunucu denetimi:** Aşama 7'nin iki kontrol listesi `docs/gelistirme.md`'de "bekliyor"; tepsi, bildirim ve yazdırma pencereleri kullanıcının ekranında denenir.
- **Gerçek sunucu denetimi:** Aşama 2–7'nin kontrol listeleri `docs/gelistirme.md`'de "bekliyor" duruyor. Bunları kullanıcı kendi hesabıyla, kendi parolasıyla yapar; satırlara yalnız geçti/kaldı, süre, sayı ve sunucu sürümü yazılır.
- **Gerçek masaüstü:** uygulama önce yalnız WSLg'de çalıştı. Bu makine ilk gerçek masaüstü (KDE Plasma, Wayland; derleyici rustup `stable`). 2026-12-18'de burada `--demo` penceresi açıldı ve gerçek hesapla oturum açılıp posta kutusu yüklendi; ayrıntılı deneme yapılmadı. Fareyle ve klavyeyle yapılan etkileşimler, sürükleyip bırakma, pencere düğmeleri, KWallet ve yazı tipleri burada ilk kez denenecek. Bulunan her hata önce kırmızı bir testle gösterilir.
- **Kurulum:** RPM (Fedora 44, 45), deb (Debian, Ubuntu 24.04) ya da AppImage; geliştirici kurulumu `tools/fedora-kur.sh` kaynaktan derleyip `~/.local/bin` altına kurar (`docs/kurulum.md`).
- **Kararlar:** planı uygularken verilen kararlar ve ertelenen küçük bulgular `docs/kararlar.md`'de.

## Belgeler

| Belge | İçerik |
|---|---|
| `docs/superpowers/specs/2026-12-10-postaci-linux-design.md` | Ana tasarım; aşamalar, mimari, görünüm |
| `docs/superpowers/specs/*-design.md` | Aşama tasarımları |
| `docs/superpowers/plans/*.md` | Aşama planları |
| `docs/core-eslesme.md`, `docs/ews-eslesme.md` | C# üye ve testlerinin Rust karşılıkları |
| `docs/gelistirme.md` | Ortam; her aşamanın pencere denetimi tablosu ve sunucu kontrol listesi |
| `docs/panel-araci.md` | Panel aracı: kurmak, ne gösterdiği, sınırlar, sınamaları |
| `docs/ajanlar.md` | Ajan erişimi: açmak, ne verildiği, veriyolu arayüzü, sınırlar |
| `mockups/posta-buzul.html` | Onaylanmış görsel taslak |

## Çalışma biçimi

- **Dil ve kapanış:**
  - Kullanıcıyla Türkçe konuşulur.
  - Kullanıcı çoğu zaman uzaktan izler. Kapanış mesajı ne yapıldığını ve neyin kaldığını ya da denenmediğini açıkça söyler.
  - Soru varsa en sonda, seçenekleriyle birlikte tek kısa cümleyle sorulur.
- **Her aşamada aynı yol:**
  1. Tasarım konuşması.
  2. `docs/superpowers/specs/` altına tasarım belgesi, kullanıcının onayı.
  3. `docs/superpowers/plans/` altına plan, kullanıcının onayı.
  4. Uygulama. Kullanıcı şimdiye dek "tek oturumda uygula" seçti: görevler bu oturumda, her biri TDD ile.
  5. Taze bir gözden geçirici ile bütün dalın son incelemesi.
  6. Önemli bulgular için tek düzeltme turu; her düzeltme kırmızıdan yeşile.
  7. Belgeler: `core-eslesme.md` satırları, `gelistirme.md` aşama bölümü, README satırı.
  8. PR.
- **Testler:**
  - Öteki crate'lerin testleri günlüğü yalnız kendi `POSTACI_HOME` klasörlerine yazar (postaci-core `test-log` özelliği, geliştirme bağımlılıklarında); gerçek günlükte test satırı olmaz.
  - Önce test yazılır ve kırmızı görülür.
  - Testler ağa hiç çıkmaz: sahte taşıyıcı ya da 127.0.0.1.
  - Her PR'dan önce `cargo test --workspace --all-targets` ve `cargo clippy --workspace --all-targets -- -D warnings` temiz olmalı. CI de bu ikisini çalıştırır.
- **Git ve GitHub:**
  - Her aşama kendi dalında (`asama-N`); main'e doğrudan commit yok.
  - Commit mesajları ve PR açıklamaları Türkçe; Co-Authored-By ya da araç adı satırı eklenmez.
  - PR'ları kullanıcı birleştirir; Claude birleştirmez, otomatik birleştirmeyi açmaz.
  - `.github/workflows/` altındaki bir dosyayı göndermek için `gh` belirtecinde `workflow` kapsamı gerekir. Kapsamı kullanıcı kendisi verir: `gh auth refresh -h github.com -s workflow`.
- **İzin gerekenler:**
  - Yeni crate ya da herhangi bir dosya indirmek.
  - Kabukla dosya silmek (`rm -rf` yok).
- **Süreç durdurma:** yalnız Claude'un başlattığı süreçler, PID ile durdurulur.

## Güvenlik ve gizlilik

- **Parolalar:** kullanıcı kendisi girer: sudo, Exchange, `gh auth login`. Claude parola girmez.
- **Kilitlenme:** parola reddedilirse yeniden denenmez; hesap kilitlenebilir.
- **Gerçek hesapla çalışırken:**
  - İleti içeriği, adres ya da konu günlüğe yazılmaz.
  - Ekran görüntüsü alınmaz, fikstür yapılmaz.
  - Görsel denetim yalnız `--demo` ile yapılır.
- **Gerçek hesaba yazma:** yalnız denetim için açılan öğelerde ve kişinin kendine gönderdiği postada. `ews-check` içinde `set_auto_reply` yazılmaz.
- **Günlük:** yalnız işlem adı, HTTP durumu ve süre ya da hata türü yazılır.
- **Ağ:** TLS doğrulaması hiç kapatılmaz. Telemetri yok; çalışırken internetten bir şey yüklenmez.
- **Kişisel bilgiler:** kullanıcının adresi, şirketin alan adı ve kullanıcı adı belgelere, commit'lere ya da dış hizmetlere yazılmaz.
- **Gerçek Postacı:** Windows'taki gerçek Postacı ya da "Postacı Dev" açılmaz, ekran görüntüsü alınmaz. Tek örnekli çalışır ve gerçek posta kutusunu gösterir.

## Kod kuralları

- **Renkler:**
  - Her renk bir palet anahtarından gelir (CSS'te `var(--anahtar)`); uygulama kodunda ya da CSS'te düz renk yazılmaz.
  - Tek istisna `compose::html::TEXT_COLORS`.
  - Bir kütüphane testi stil dosyasında renk olmadığını denetler.
- **Görünüm modelleri:**
  - `postaci-core`'da `Model<S>` (oku / güncelle / abone ol) kullanılır.
  - Görünüm modelleri `Arc<Inner>` üstünde `Clone`'dur.
  - Arayüzdeki `Shared<T>` işaretçiyle karşılaştırılır.
- **Metinler:** `crates/postaci-core/src/strings/generated.rs` elle düzenlenmez. Windows'un `Strings.resx` dosyalarından `tools/gen-strings.py` ile üretilir: `python3 tools/gen-strings.py --source-git <C# deposu> --commit 99749a6` (Windows 0.9.2). Linux'a özgü metinler `crates/postaci-core/strings/Linux*.resx`'te.
- **Dioxus tuzakları:**
  - rsx'te `&'static str` beklenen bir özelliğe verilen `if` ifadesi String olur; değer önce bir değişkende hesaplanır.
  - Seçimli öznitelik `Option` ile verilir; `None` olunca hiç yazılmaz.
- **SSR testleri:**
  - Biçim: `VirtualDom::new_with_props(...)`, ardından `dom.rebuild_in_place()` ve `dioxus_ssr::render(&dom)`, `#[tokio::test]` içinde.
  - Çoğu `crates/postaci-app/src/lib.rs` altındaki test modüllerinde.

## Komutlar

```bash
cargo test --workspace --all-targets
cargo clippy --workspace --all-targets -- -D warnings
cargo run -p postaci-app --release -- --demo                 # örnek posta kutusu
cargo run -p postaci-app --release                           # gerçek hesap (kullanıcı açar)
dbus-run-session -- cargo run -q -p postaci-app --example contacts_probe         # 25 denetim
dbus-run-session -- cargo run -q -p postaci-app --example calendar_probe         # 23 denetim
dbus-run-session -- cargo run -q -p postaci-app --example compose_probe          # 21 denetim
dbus-run-session -- cargo run -q -p postaci-app --example editor_probe
dbus-run-session -- cargo run -q -p postaci-app --example settings_probe         # 15 denetim; kendi geçici ayar klasörüyle
dbus-run-session -- cargo run -q -p postaci-app --example palette_probe          # 21 denetim; komut paleti, ileti metnindeyken kısayollar
dbus-run-session -- cargo run -q -p postaci-app --example desktop_probe   # 26 denetim; sahte bildirim sunucusu ve tepsi
cargo run -q -p postaci-app --example preview -- contacts light out.html   # sayfayı durağan HTML'e çizer
cargo run -q -p postaci-app --example preview -- settings dark out.html fonts   # Ayarlar'ın bir bölümü
cargo run -p postaci-ews --example ews-check --release       # gerçek sunucu, yalnız okuma (kullanıcı çalıştırır)
packaging/mcp-smoke.sh target/release/postaci                # açık demo'nun takvimini ajan gibi okur
plasma/tests/run.sh                                          # panel aracının mantığı (Node)
dbus-run-session -- plasma/tests/window.sh                   # panel aracı gerçek Plasma'da; ekran ister (başsız KWin olur)
packaging/rpm/build.sh                                       # RPM: target/paket/ (deb ve AppImage yalnız Actions'ta)
```

- **Pencere sınamaları (`*_probe`):** gerçek WebKitGTK penceresini demo posta kutusuyla açar, her denetim için bir satır yazar ve hepsi geçerse 0 ile çıkar. Bir ekran ister. Açılan pencere ekranda görünür; kullanıcı o sırada başka işle meşgulse önce sorulur.
- **Kararsız sınama:** pencere sınamalarında JS yanıtı ara sıra kaybolabilir. Bir denetim kararsızsa sınama sağlamlaştırılır (ör. durumu ikinci kez sormak), uygulama kodu değil. Değişiklikten sonra sınama art arda üç kez yeşil olmalı.
- **Özel veri yolu:** pencere sınamaları `dbus-run-session --` altında koşturulur; demo'nun bildirimleri ve tepsi simgesi kullanıcının masaüstüne çıkmaz. Çıktı boruya değil dosyaya yönlendirilir (`> out.txt`): özel veri yolunun başlattığı hizmetler boruyu açık tutar, `$(...)` takılır.
- **Başsız pencere:** sınamalar kullanıcının ekranını kullanmadan başsız bir KWin'de koşturulabilir: `kwin_wayland --virtual --no-lockscreen --socket wayland-postaci-probe --width 1440 --height 900` arka planda, sınama `WAYLAND_DISPLAY=wayland-postaci-probe GDK_BACKEND=wayland` ile. Bu KWin ekran yakalamayı desteklemez; önizleme HTML'leri gerekirse geçici profilli başsız Chrome'la PNG'ye çevrilir.
- **`tools/wsl-*.sh`:** yalnız eski Windows/WSL ortamı içindi; bu makinede gerekmez.
- **WebKit DMA-BUF:** uygulama DMA-BUF çizimini yalnız WSL'de kendiliğinden kapatır. Her pencerenin ayarı `window::web_config()` ile başlar: dioxus'un varsayılanı Wayland'de ortama `GDK_BACKEND=x11` yazıyor ve uygulamanın başlattığı her şey (yeniden başlatma dahil) XWayland'de açılıyordu.
