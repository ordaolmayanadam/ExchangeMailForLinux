# Aşama 9b: Plasma panel takvimi (1.2.0) — plan

Tasarım: `docs/superpowers/specs/2026-12-22-asama-9-takvim-paylasimi-design.md`, "9b" (onaylandı 2026-12-22). Dal `plasma-takvimi`. Bu planın durumu: onay bekliyor.

**Hedef:** Postacı'daki etkinlikler Plasma'nın panel takviminde (dijital saat) başlığı, saati ve yeriyle görünsün. Ayarlar'dan açılana dek kapalı olsun. Eklenti ayrı bir pakettir; ana paket KDE kitaplıklarını istemez.

Her görev TDD ile yapılır: önce test, kırmızı görülür, sonra kod. Her görevden sonra testler ve clippy temiz olur, görev kendi commit'iyle kaydedilir.

## Plasma'nın davranışı

KDE'nin güncel kaynağından ve bu makinedeki sürümden (Plasma 6.8.4, KDE Frameworks 6.33) okundu; plan bunlara dayanır.

| Bulgu | Plandaki karşılığı |
|---|---|
| Panelde bir etkinliğe tıklamak yalnız açıklamasını açar. `ShowEventInterface` kitaplıkta var, ama bu makinedeki Plasma'da onu kullanan bir parça bulunmadı. | Tıklama yapılmaz ("Tasarımdan farklar", 1). |
| `dataReady` eskilerin yerine geçmez, üstüne ekler. | Yenilemede önce verilmiş her etkinlik için `eventRemoved`, sonra `dataReady`. |
| Plasma altı haftalık (42 gün) aralık ister; ay değişince modeli boşaltıp yeniden sorar. | Her istek yanıtlanır, içerik değişmemiş olsa da. |
| Aynı süreçteki birden çok saat aynı eklenti nesnesini paylaşıyor görünüyor. | Eklenti son istenen birkaç aralığı birlikte tutar ve birlikte verir; bir saatin ay değiştirmesi ötekinin etkinliklerini silmez. |
| Etkinlik yalnız anahtarındaki günde görünür. | Birkaç güne yayılan etkinlik her günü için eklenir. |
| Başlık düz metin, açıklama zengin metin olarak çizilir. | Açıklamaya giren her metin kaçırılır (aşağıda). |
| Panel `location` alanını göstermiyor; alan KDE Frameworks 6.27 ile geldi, Debian 13'te yok (6.13). | Yer, açıklamaya yazılır; `setLocation` kullanılmaz. |

## Genel kurallar

- **İzin tek yerde:** ne verileceğine yine yalnız `postaci_core::calendar_share` karar verir. Eklenti ham etkinlik görmez.
- **Eklenti plasmashell'in içinde çalışır:** eşzamanlı D-Bus çağrısı, bekleme ve çökme olmaz. `QDBusInterface` kullanılmaz, çünkü kurulurken eşzamanlı soru sorar; yalnız `QDBusMessage` ve `asyncCall`.
- **Eklenti Postacı'yı başlatmaz**, ağa çıkmaz, diske ve günlüğe yazmaz.
- **Davet metnine güvenilmez:** yeri dışarıdan biri yazmış olabilir. Kaçırılmazsa panel onu HTML olarak çizer; içindeki bir resim ya da bağlantı Plasma'nın içinde işlenir.
- **Gerçek hesap:** geliştirme ve sınama yalnız sahte hizmet ve `--demo` ile. Gerçek takvimi yalnız kullanıcı dener.
- **Yeni Rust crate'i yok.** C++ tarafı yalnız Qt 6 (Core, DBus, Test) ve `KF6::CalendarEvents` kullanır.

## Gözden geçirmede bakılacaklar

1. Panel kartı kapalıyken, yalnız ajan kartı açık olsa bile, panelde bir şey görünüyor mu.
2. Yalnız panel kartı açıkken `GetEvent` ya da `postaci mcp` bir şey veriyor mu.
3. Kart, oturum ya da hesap değişince eski etkinlikler panelde kalıyor mu; yoldaki eski bir yanıt sonradan eklenir mi.
4. Yer ya da başlıktaki HTML panelde çiziliyor mu.
5. plasmashell'i bekleten ya da çökerten bir yol var mı: bozuk JSON, çok büyük yanıt, hizmet yok, nesne yanıt gelmeden silinmiş.
6. Yenileme Exchange'e gereksiz istek gönderiyor mu.

## Görev 1: Panel izni (`postaci-core`)

**Dosyalar:** `preferences.rs`, `calendar_share/service.rs`, `login.rs`, `settings_view.rs`.

- Tercih `share_calendar_panel`, varsayılan `false`. Eski ayar dosyası kapalı okunur.
- `list` iki izinden biri açıksa, `detail` yalnız ajan izni açıksa yanıt verir. `mailbox_changed` ikisinden birine bakar.
- İzin ajanlarınki gibi tek hesap içindir: oturum kapatılınca ve başka adresle girilince kapanır.
- Testler:
  - iki iznin dört birleşiminde `list` ve `detail`
  - yanıt yoldayken izin kapanırsa verilmez
  - oturum kapatma ve hesap değişimi iki izni de kapatır.

## Görev 2: D-Bus ve yenileme (`postaci-app`)

**Dosyalar:** `desktop/calendar_dbus.rs`, `shell.rs`, `session.rs`.

- Yeni özellik `PanelAllowed` (b). Hizmet soranın kim olduğunu bilemez; eklenti her sorudan önce bunu okur ve kapalıysa hiçbir şey göstermez.
- `follow` iki tercihi de izler; biri değişince `Changed` gider.
- **Yenileme:** anlık bildirimler zaten `Changed` gönderiyor. Bağlantı kopuksa diye uygulamanın kendi yoklaması (Ayarlar'daki aralıkla) panel açıkken paylaşımın önbelleğini boşaltır ve `Changed` gönderir.
- Demo'da panel izni de açık başlar.
- Testler (`zbus` p2p):
  - `PanelAllowed` tercihle değişiyor, oturum yokken de okunuyor
  - `Changed` iki tercihte de geliyor
  - yoklama yalnız panel açıkken haber veriyor.

## Görev 3: Ayar kartı ve metinler

**Dosyalar:** `settings_page/layout.rs`, `settings/controls.rs`, `settings/extra.rs`; `Linux.resx`, `Linux.en.resx`, `generated.rs`.

- Takvim bölümünde, ajan kartının üstünde: "Panel takviminde göster", anahtarıyla.
- Açıklama: Plasma'nın panel takvimi etkinliklerin başlığını, saatini ve yerini gösterir; `postaci-plasma` paketi gerekir; saatin ayarlarında Takvim altından Postacı işaretlenir. Açıkken bu oturumdaki başka programların da okuyabildiğini söyler.
- Ajan kartındaki ve Hakkında'daki gizlilik metni yeni duruma göre gözden geçirilir.
- Testler: kart kapalı geliyor, anahtar tercihi değiştiriyor, arama buluyor, metin iki dilde var.

## Görev 4: Eklentinin mantığı (C++)

**Dosyalar:** `plasma/CMakeLists.txt`, `plasma/src/answer.{h,cpp}`, `plasma/tests/answertest.cpp`.

D-Bus ve Plasma olmadan sınanan kısım: JSON'dan panel etkinliklerine.

- İptal edilen (`is_cancelled`) ve reddedilen (`my_response: "declined"`) etkinlikler atılır.
- Günlere dağıtım yerel saat dilimiyle yapılır. Bitiş dahil değildir: gece yarısı biten etkinlik ertesi güne, bir günlük tüm gün etkinliği iki güne taşmaz.
- Kimlik `postaci:` önekiyle yazılır; bütün günlerdeki kopyalar aynı kimliği taşır.
- Açıklama yalnız yerdir: `toHtmlEscaped`, `<span>` içinde (Qt düz metni kendisi ayırt etmeye çalışmasın diye). Yer yoksa boştur.
- Renk boş bırakılır, Plasma'nın teması belirler.
- Bozuk JSON, eksik alan ve beklenmeyen tür: o etkinlik atlanır.
- Testler: yukarıdaki her madde; üç güne yayılan etkinlik; yaz saati geçişi; `<img src=…>` ve `&` içeren yer.

## Görev 5: Eklenti

**Dosyalar:** `plasma/src/postacievents.{h,cpp,json}`, `plasma/tests/plugintest.cpp`.

- `CalendarEvents::CalendarEventsPlugin`; ad `postacievents`, klasör `plasmacalendarplugins`. Tanıtım metinleri (Name, Description) Türkçe ve İngilizce.
- `loadEventsForDateRange`: aralık kaydedilir (son üç aralık), önce `PanelAllowed`, sonra `ListEvents` sorulur. Plasma'ya hemen dönülür.
- Her soru sıra numarası taşır; izin, oturum ya da aralık değiştikten sonra gelen eski yanıt atılır.
- `Changed` gelince ve Postacı açılınca aralıklar yeniden sorulur; içerik aynıysa Plasma'ya hiçbir şey gönderilmez.

| Durum | Panelde |
|---|---|
| `PanelAllowed` kapalı ya da yok (1.1.x), `Disabled`, `SignedOut` | Etkinlikler kaldırılır |
| `Offline`, zaman aşımı | Son bilinenler kalır |
| Postacı kapandı | Son bilinenler, Plasma yeniden sorana dek kalır |
| Postacı hiç açık değil | Boş |

- `POSTACI_PLASMA_DEMO=1` ortam değişkeniyle demo'nun adına sorar; yalnız sınama ve deneme içindir.
- Testler (QtTest, özel veri yolunda sahte hizmet): tablonun her satırı; yenilemede çift kayıt yok; iki aralık birbirini silmiyor; geç gelen eski yanıt; yanıt gelmeden silinen eklenti; `QPluginLoader` ile yükleme ve tanıtım bilgisi.

## Görev 6: Uçtan uca sınama

- `plasma/tests/probe.cpp`: kurulu eklentiyi `QPluginLoader` ile yükler, açık demo'dan 42 günü ister ve sayıyı yazar; demo'nun özel etkinliğinin başlığı hiçbir alanda geçmez.
- Bu makinede dijital saat ayrı bir pencerede (`plasmawindowed`), ayrı ayar klasörüyle, başsız KWin ve özel veri yolunda açılır: eklenti yüklenip Plasma'yı çökertmiyor mu. Kullanıcının paneline dokunulmaz.
- Öteki pencere sınamaları yeşil kalır.

## Görev 7: Paketler ve Actions

**Dosyalar:** `packaging/rpm/postaci.spec`, `packaging/rpm/build.sh`, `packaging/plasma/build-deb.sh`, `packaging/plasma/smoke.sh`, `.github/workflows/paket.yml`.

| | RPM | deb |
|---|---|---|
| Derlendiği yer | Fedora 44 ve 45 | Debian 13 |
| Paket | `postaci-plasma`, aynı tarifin alt paketi | `postaci-plasma_1.2.0-1_amd64.deb` |
| Bağımlılık | yalnız kitaplıklar; `Supplements: (postaci and plasma-workspace)` | yalnız kitaplıklar; `Enhances: plasma-workspace` |

- `postaci`'yi zorunlu kılmaz; AppImage kullanan da eklentiyi kurabilir.
- Eklentinin testleri paketlemeden önce, derlendiği kapta çalışır.
- Temiz kaplarda iki deneme: ana paket tek başına (KDE kitaplığı gelmediği denetlenir) ve eklentiyle birlikte `probe`.
- `postaci-*.rpm` kalıbını kullanan adımlar iki paketi ayırır. "Sürüme ekle" yeni denemeleri de bekler. `plasma/**` iş akışının yol süzgecine girer.
- Ubuntu 24.04 ve Debian 12'de Plasma 5 vardır; eklenti sunulmaz.

## Görev 8: Belgeler ve sürüm

- `docs/panel-takvimi.md` (yeni): kurmak, açmak, ne gösterildiği, sınırlar. README, `docs/kurulum.md` ve `docs/ajanlar.md` (`PanelAllowed`) güncellenir.
- `docs/gelistirme.md`: eklentiyi derlemek, Aşama 9b bölümü ve kontrol listesi; 1.1.0 ve 1.1.1 paketlerinin Actions sonuçları.
- `docs/kararlar.md`, `CLAUDE.md`. Tasarım belgesine tıklama kararı işlenir.
- Sürüm 1.2.0: `Cargo.toml`, AppStream kaydı, RPM `%changelog`.

## Görev 9: Son inceleme ve PR

- Taze bir gözden geçirici bütün dalı, yukarıdaki altı noktayla inceler. Önemli bulgular tek turda, kırmızıdan yeşile düzeltilir.
- PR açılır; CI ve Paket yeşil olunca haber verilir. Birleştirmeyi kullanıcı yapar, `v1.2.0` etiketi onayıyla gönderilir.

## Gereken izin

Eklentiyi bu makinede derlemek için iki geliştirme paketi ve bağımlılıkları kurulmalı. Parolayı kullanıcı girer:

```bash
sudo dnf install kf6-kdeclarative-devel qt6-qtbase-devel
```

Kurulmazsa Görev 4 ve 5'in testleri yalnız Actions'ta koşar; her deneme bir gönderim ve bekleme ister, Görev 6'nın bu makinedeki kısmı yapılamaz.

## Kullanıcının denemesi (kontrol listesi)

- İki paketi kurup Plasma'yı yeniden başlatınca (ya da oturumu kapatıp açınca) saatin ayarlarında, Takvim altında Postacı görünüyor.
- Kart kapalıyken panelde etkinlik yok; açınca bu ayın toplantıları görünüyor.
- Tüm gün, birkaç günlük ve özel işaretli deneme etkinlikleri doğru günlerde; özel olan yalnız "Özel etkinlik".
- Yeni açılan ve silinen bir deneme etkinliği panele yansıyor.
- Kart kapatılınca ve oturum kapatılınca etkinlikler panelden gidiyor.

## Tasarımdan farklar

1. **Tıklama yok.** Tasarım, etkinliğe tıklayınca Postacı'nın açılacağını söylüyordu; Plasma tıklamayı eklentiye iletmiyor. `ShowEvent` bu yüzden eklenmez. Olası yol, açıklamaya "Postacı'da aç" bağlantısı koymaktır: etkinliği önce açmak, sonra bağlantıya basmak gerekir ve Postacı'nın bir `postaci:` adres türünü sisteme kaydetmesi gerekir; o adresi web sayfaları da çağırabilir. Bu sürüme konmadı.
2. **Beş dakikalık ayrı okuma yok.** Anlık bildirimler ve uygulamanın kendi yoklaması aynı işi görür.
3. **`PanelAllowed` özelliği eklendi.** Yalnız ajan kartı açıkken `ListEvents` yanıt verdiği için, bu olmadan panel kapalı kartla da dolardı.
4. **Yer, açıklama alanında** gösterilir; panel yer alanını çizmiyor.
