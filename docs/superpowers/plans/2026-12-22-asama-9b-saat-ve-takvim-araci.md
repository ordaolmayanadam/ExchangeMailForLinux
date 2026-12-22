# Aşama 9b: Saat ve takvim aracı (1.2.0) — plan

Tasarım: `docs/superpowers/specs/2026-12-22-asama-9-takvim-paylasimi-design.md`, "9b: Saat ve takvim aracı". Dal `plasma-takvimi`. Durum: tasarımın bu bölümü ve plan onay bekliyor (2026-12-22).

**Hedef:** Plasma'nın dijital saatinin yerine konabilen bir panel aracı: saat ve tarih, sıradaki toplantı, tıklayınca ay takvimi ve günün etkinlikleri. Etkinlikler açık olan Postacı'dan gelir, izin Ayarlar'dan açılana dek kapalıdır. Etkinliğe tıklamak Postacı'yı o etkinlikte açar.

Her görev TDD ile yapılır: önce test, kırmızı görülür, sonra kod. Her görevden sonra testler ve clippy temiz olur, görev kendi commit'iyle kaydedilir.

## Plasma'nın sundukları

Bu makinedeki Plasma 6.8.4'ten ve KDE'nin kaynağından (güncel ve 6.3) okundu. "Denenecek" olanlar Görev 1'de kesinleşir.

| İş | Kullanılacak | Not |
|---|---|---|
| D-Bus çağrısı | `org.kde.plasma.workspace.dbus`: `SessionBus.asyncCall`, `DBusServiceWatcher` | 6.3'te de var; yanıt `finished` ile alınır, çünkü geri çağrılı biçim 6.3'te yok |
| `Changed` sinyali | `SignalWatcher` | 6.3'te (Debian 13) yok; orada dakikada bir yeniden sorulur |
| Saat | plasma5support `time` kaynağı | `org.kde.plasma.clock` 6.8'de var, 6.3'te bulunduğu doğrulanamadı |
| Ay ızgarası | kendi ızgaramız | Plasma'nın `MonthView`'u dışarıdan etkinlik almıyor |
| Resmî tatiller | Plasma'nın tatil eklentisi: `EventPluginsManager` ve `DaysModel.eventsForDate` | Bölge seçimi kullanıcının şimdiki ayarından gelir. Denenecek |
| Postacı'yı öne getirmek | önce `ShowEvent`, sonra `org.kde.taskmanager` ile pencereyi etkinleştirmek | Wayland'de belirteçsiz istek pencereyi yalnız görev çubuğunda parlatabilir; QML'de belirteç isteyen bir yol bulunmadı. Denenecek |
| Dijital saatin yerine geçmek | `X-Plasma-Provides`: `org.kde.plasma.time`, `org.kde.plasma.date` | Saatin sağ tık menüsündeki "Alternatifler"de çıkması bekleniyor. Denenecek |

## Genel kurallar

- **İzin tek yerde:** ne verileceğine yine yalnız `postaci_core::calendar_share` karar verir.
- **Araç plasmashell'in içinde çalışır:** eşzamanlı çağrı ve sık çalışan zamanlayıcı yok; saniye gösterilmiyorsa dakikada bir uyanır.
- **Mantık QML'de değil `.mjs` dosyalarında:** ay ızgarası, günlere dağıtım, saat metinleri, sıradaki toplantı ve yanıtların sırası. Node ile sınanır; QML aynı dosyaları yükler.
- **Dışarıdan gelen her metin** `Text.PlainText` ile çizilir. Bir test, `textFormat`'ı düz olmayan etkinlik metni bulunmadığını denetler.
- **Renk ve yazı tipi** Plasma temasından (`Kirigami.Theme`); düz renk yazılmaz.
- **KDE'nin QML dosyaları kopyalanmaz:** onlar GPL, bu depo MIT.
- **Araç Postacı'yı kendiliğinden başlatmaz**, yalnız düğmeye basılınca.
- **Kullanıcının paneline ve Plasma ayarlarına dokunulmaz.** Denemeler ayrı ayar ve veri klasörüyle, ayrı pencerede yapılır.
- **Gerçek hesap:** geliştirme ve sınama yalnız `--demo` ile.
- **Yeni crate ve yeni sistem paketi yok.** Node bu makinede kurulu.

## Gözden geçirmede bakılacaklar

1. Panel kartı kapalıyken, yalnız ajan kartı açık olsa bile, araçta etkinlik görünüyor mu.
2. Yalnız panel kartı açıkken `GetEvent` ya da `postaci mcp` bir şey veriyor mu.
3. Kart, oturum ya da hesap değişince eski etkinlikler ekranda kalıyor mu; yoldaki eski bir yanıt sonradan görünüyor mu.
4. Başlıktaki ya da yerdeki HTML çiziliyor mu.
5. Postacı yokken, yanıt bozukken ya da gelmezken saat ve takvim çalışıyor mu.
6. `ShowEvent` ve `ShowDay`'e verilen değerler (bilinmeyen kimlik, bozuk tarih) zararsız mı.
7. Araç boştayken plasmashell'i ne kadar uyandırıyor, Exchange'e kaç istek gidiyor.

## Görev 1: Kısa denemeler

Kod yazmadan önce, atılacak küçük bir araçla, başsız KWin'de ve özel veri yolunda: D-Bus yanıtı, tatiller, pencereyi öne getirme, Node ile QML'in aynı `.mjs` dosyasını okuması. Sonuçlar `docs/kararlar.md`'ye yazılır.

- **Tatiller** bu yolla gelmezse 1.2.0'a girmez; kullanıcıya söylenir.
- **Öne getirme** başsız ortamda tam sınanamayabilir; o zaman kullanıcının ekranında bir kez denenir.

## Görev 2: Panel izni (`postaci-core`)

**Dosyalar:** `preferences.rs`, `calendar_share/service.rs`, `login.rs`, `settings_view.rs`.

- Tercih `share_calendar_panel`, varsayılan `false`. Eski ayar dosyası kapalı okunur.
- `list` iki izinden biri açıksa, `detail` yalnız ajan izni açıksa yanıt verir. `mailbox_changed` ikisinden birine bakar.
- İzin ajanlarınki gibi tek hesap içindir: oturum kapatılınca ve başka adresle girilince kapanır.
- Testler: iki iznin dört birleşiminde `list` ve `detail`; yanıt yoldayken izin kapanırsa verilmez; oturum kapatma ve hesap değişimi iki izni de kapatır.

## Görev 3: D-Bus (`postaci-app`)

**Dosyalar:** `desktop/calendar_dbus.rs`, `shell.rs`, `session.rs`.

- `PanelAllowed` özelliği. `follow` iki tercihi de izler, biri değişince `Changed` gider.
- `ShowEvent(id, token)` ve `ShowDay(date)`: pencereyi gösterir, takvim sayfasını açar. Yalnız panel izni açıkken; `ShowEvent` yalnız listede verilmiş kimlikler için, ötekiler `NotFound`; bozuk tarih `InvalidRange`. Bildirimden etkinlik açan var olan yol kullanılır.
- Uygulamanın yoklaması, panel izni açıkken önbelleği boşaltır ve `Changed` gönderir.
- Demo'da panel izni açık başlar.
- Testler (`zbus` p2p): özellik, sinyal, iki çağrının izinleri ve hataları, yoklama. `desktop_probe`: `ShowEvent` takvimi o etkinlikte açıyor.

## Görev 4: Ayar kartı ve metinler

**Dosyalar:** `settings_page/layout.rs`, `settings/controls.rs`, `settings/extra.rs`; `Linux.resx`, `Linux.en.resx`, `generated.rs`.

- Takvim bölümünde, ajan kartının üstünde "Panelde göster", anahtarıyla. Açıklama neyin görüneceğini, aracın panele nasıl ekleneceğini ve açıkken bu oturumdaki başka programların da okuyabildiğini söyler.
- Ajan kartındaki ve Hakkında'daki gizlilik metni yeni duruma göre gözden geçirilir.
- Testler: kart kapalı geliyor, anahtar tercihi değiştiriyor, arama buluyor, metin iki dilde var.

## Görev 5: Aracın mantığı

**Dosyalar:** `plasma/package/contents/code/{month,events,clock,source,strings}.mjs`; `plasma/tests/*.test.mjs`.

- `month`: 42 günlük ızgara, haftanın ilk günü ayarı, ISO hafta numarası, ay ve yıl gezinmesi.
- `events`: yanıttan günlere. İptal ve ret atılır. Bitiş dahil değildir: gece yarısı biten etkinlik ertesi güne taşmaz. Birkaç günlük etkinlik her gününde görünür. Bozuk JSON ve eksik alan yalnız o etkinliği düşürür.
- `events.next`: sıradaki toplantı; süren, tüm gün ve "boş" durumlu olanlar sayılmaz.
- `clock`: 12/24 saat, saniye, tarih biçimleri (kısa, uzun, ISO, özel).
- `source`: sorunun sırası ve durum. Eski yanıt atılır; aşağıdaki tablo.
- `strings`: Türkçe ve İngilizce; dil sistemden.

| Durum | Etkinlikler | Durum satırı |
|---|---|---|
| Postacı kapalı | kaldırılır | "Postacı açık değil" ve "Postacı'yı aç" |
| İzin kapalı ya da Postacı 1.1.x | kaldırılır | Nereden açılacağı |
| `SignedOut` | kaldırılır | Oturum açılmamış |
| `Offline`, yanıt yok | son bilinenler kalır | Exchange'e ulaşılamıyor |

- Testler yaz saati geçişi olan bir dilimde ve İstanbul'da koşar (`TZ`).

## Görev 6: Araç

**Dosyalar:** `plasma/package/metadata.json`, `contents/ui/{main,Compact,Full,MonthGrid,Agenda}.qml`, `contents/config/`.

- Yatay ve dikey panel; sıradaki toplantı sığmazsa kısalır.
- Klavye: oklarla gün, PageUp/PageDown ile ay, Enter ile Postacı'da aç. Ekran okuyucu için gün ve etkinlik adları.
- Ayarlar:

| Ayar | Varsayılan |
|---|---|
| Saat biçimi | Sistemin |
| Saniye | Kapalı |
| Tarih | Yanında, uzun |
| Yazı tipi, boyutu, kalınlığı | Otomatik |
| Haftanın ilk günü | Sistemin |
| Hafta numaraları | Kapalı |
| Resmî tatiller | Açık |
| Sıradaki toplantı | Başlığıyla, 30 dakika kala |

- Gizli `busName` ayarı demo'ya bağlanmak içindir; pencerede görünmez.

## Görev 7: Uçtan uca sınama

- `plasma/tests/window.sh`: demo açıkken aracı `plasmawindowed` ile başsız KWin'de, özel veri yolunda ve geçici klasörlerle açar. QML hatası ya da uyarısı çıkarsa kalır; aracın demo'dan etkinlik istediği D-Bus'tan denetlenir. Üç kez yeşil.
- Postacı kapalıyken de aynı sınama: araç açılır ve hata vermez.
- Öteki pencere sınamaları yeşil kalır.

## Görev 8: Paketler ve Actions

**Dosyalar:** `packaging/rpm/postaci.spec` ve `build.sh`, `packaging/deb/build.sh`, `packaging/plasma/build.sh`, `.github/workflows/{ci,paket}.yml`.

- Araç ana RPM ve deb'de `/usr/share/plasma/plasmoids/` altına kurulur. Bağımlılık eklenmez; Plasma olmayan masaüstünde kullanılmayan birkaç dosyadır.
- Sürüme ayrıca `Postaci-Takvim-1.2.0.plasmoid` konur (AppImage kullananlar için).
- CI'ye Node testleri eklenir. Fedora 44, 45 ve Debian 13 kaplarına Plasma kurulup Görev 7'nin sınaması çalıştırılır. Debian 13 ayrıca önemlidir: `SignalWatcher` olmayan yol yalnız orada denenir.
- Aracın sürümü `Cargo.toml` ile aynıdır; var olan sürüm testi bunu da denetler. `plasma/**` yol süzgecine girer.

## Görev 9: Belgeler ve sürüm

- `docs/panel-araci.md` (yeni): eklemek, dijital saatin yerine koymak, ayarlar, ne gösterildiği, sınırlar. README, `docs/kurulum.md` ve `docs/ajanlar.md` (yeni D-Bus üyeleri) güncellenir.
- `docs/gelistirme.md`: Aşama 9b bölümü ve kontrol listesi; 1.1.0 ve 1.1.1 paketlerinin Actions sonuçları. `docs/kararlar.md`, `CLAUDE.md`.
- Sürüm 1.2.0: `Cargo.toml`, AppStream kaydı, RPM `%changelog`.

## Görev 10: Kullanıcının bakışı, son inceleme ve PR

- PR'dan önce araç demo ile kullanıcının ekranında ayrı bir pencerede açılır (önce sorulur); görünüşe dair istekler bu turda işlenir.
- Taze bir gözden geçirici bütün dalı, yukarıdaki yedi noktayla inceler. Önemli bulgular tek turda, kırmızıdan yeşile düzeltilir.
- PR açılır; CI ve Paket yeşil olunca haber verilir. Birleştirmeyi kullanıcı yapar, `v1.2.0` etiketi onayıyla gönderilir.

## Kullanıcının denemesi (kontrol listesi)

- Saatin sağ tık menüsünden "Alternatifler" ile araç seçiliyor; saat, tarih ve yazı tipi istendiği gibi.
- Kart kapalıyken etkinlik yok, saat ve takvim çalışıyor; açınca bu ayın toplantıları görünüyor.
- Tüm gün, birkaç günlük ve özel işaretli deneme etkinlikleri doğru günlerde; özel olan yalnız "Özel etkinlik".
- Etkinliğe tıklayınca Postacı öne gelip o etkinliği açıyor; tepsideyken de.
- Yeni açılan ve silinen bir deneme etkinliği araca yansıyor.
- Sıradaki toplantı panelde zamanında çıkıyor ve başlayınca gidiyor.
