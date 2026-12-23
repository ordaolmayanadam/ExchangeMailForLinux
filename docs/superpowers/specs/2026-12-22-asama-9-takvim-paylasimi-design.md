# Aşama 9: Takvimi masaüstüyle ve yerel ajanlarla paylaşma — tasarım

Tarih: 2026-12-22. Durum: onaylandı (2026-12-22); 9b bölümü aynı gün değişti ve yeniden onaylandı.

Windows sürümünde karşılığı yoktur. "İşlevler Windows'la aynı" kararına kullanıcının isteğiyle yapılan bir ektir ve Linux'a özgüdür.

## Amaç

- Toplantılar KDE Plasma'nın panelinde, saat ve takvimle birlikte görünsün.
- Aynı makinede çalışan ajanlar (ör. Claude Code) takvimi MCP ile okuyabilsin: "bu hafta hangi toplantılarım vardı", "yarın 14:00 boş mu".

İkisi de takvimi Postacı'dan alır. Exchange'e ikinci bir oturum açılmaz, parola başka bir programa girmez, takvim diske yazılmaz.

## Kullanıcının kararları (2026-12-22)

- `.ics` dosyası ya da Akonadi yerine kendi Plasma eklentimiz: saati ve takvimi de içeren ayrı bir panel aracı.
- Yerel ajanlar da takvime erişebilmeli.
- Ajanlar açıklamayı ve katılımcıları da görür.

## Genel yapı

```
Exchange ──EWS──> Postacı ──D-Bus (oturum veriyolu, salt okunur)──┬──> postaci mcp ──stdio──> ajan
                                                                  └──> Plasma aracı ──> panel
```

| Parça | Dil | Yeri |
|---|---|---|
| Takvim hizmeti | Rust | `postaci-core/src/calendar_share/` (ne verileceği), `postaci-app/src/desktop/calendar_dbus.rs` (D-Bus) |
| MCP sunucusu | Rust | `postaci-app/src/mcp.rs`; `postaci mcp` ile başlar |
| Saat ve takvim aracı | QML (Plasma 6) | `plasma/` |

İki dilimde yapılır; her dilim kendi PR'ı ve sürümüyle çıkar:

- **9a (1.1.0):** takvim hizmeti, ayarlar, `postaci mcp`.
- **9b (1.2.0):** saat ve takvim aracı.

## 9a: Takvim hizmeti

### D-Bus arayüzü

Tek örnek denetiminin kullandığı ad ve bağlantı kullanılır (`desktop::instance`).

- Ad: `io.github.ordaolmayanadam.Postaci`
- Nesne: `/io/github/ordaolmayanadam/Postaci/Calendar`
- Arayüz: `io.github.ordaolmayanadam.Postaci.Calendar1`

| Üye | Ne yapar |
|---|---|
| `ListEvents(s start, s end) → s` | `[start, end)` aralığıyla kesişen etkinlikler, JSON |
| `GetEvent(s id) → s` | Bir etkinliğin ayrıntısı, JSON |
| `ShowEvent(s id, s token)` | Pencereyi öne getirir ve takvimi o etkinlikte açar (9b kullanır) |
| `AgentsAllowed` özelliği (b) | Ajan kartı açık mı; `postaci mcp` her çağrıdan önce okur |
| `Changed()` sinyali | Paylaşılan etkinlikler değişti ya da paylaşım açıldı/kapandı; içerik taşımaz |

- Yanıt JSON'dur: aynı metni MCP sunucusu olduğu gibi iletir, panel aracı `JSON.parse` ile okur. Yeni alan eklemek arayüzü bozmaz.
- Zamanlar RFC 3339'dur ve saat dilimi farkını taşır. `start` ve `end` için yalnız tarih (`2026-12-22`) de kabul edilir; yerel gün başı sayılır.
- Aralık en çok 62 gündür: panel takvimi altı hafta, bir ajan en çok iki ay ister. Uzun aralık hata döner.
- Exchange tek istekte en çok 1000 etkinlik verir. Sınıra gelinirse yanıtta `"truncated": true` olur.

Hatalar kendi D-Bus adlarıyla döner; ajan ve panel aracı nedenini söyleyebilir:

| Hata (`….Error.`) | Ne zaman |
|---|---|
| `Disabled` | Ayarlar'da paylaşım kapalı |
| `SignedOut` | Oturum açılmamış |
| `Offline` | Exchange'e ulaşılamadı ya da 20 saniyede yanıt gelmedi |
| `InvalidRange` | Bozuk tarih, ters ya da çok uzun aralık |
| `NotFound` | Etkinlik yok ya da silinmiş |

### Ne verilir

**`ListEvents`**, her etkinlik için: `id`, `title`, `start`, `end`, `all_day`, `location`, `status` (free, tentative, busy, out_of_office, working_elsewhere), `my_response`, `is_meeting`, `is_recurring`, `is_cancelled`, `is_private`.

**`GetEvent`**, bunlara ek olarak: `organizer`, `required_attendees` ve `optional_attendees` (ad, adres, yanıt), `description`, `join_url`, `attachment_names`.

- Açıklama düz metindir (`message_html::html_to_plain_text`) ve en çok 20.000 karakterdir. Kesilirse `"description_truncated": true` olur.
- Eklerin yalnız adı verilir, içeriği verilmez.
- Ayrıntı ayrı bir çağrıdır: ajan bir haftayı listelerken bütün katılımcıları ve açıklamaları almaz, yalnız sorduğu etkinliğinkini alır.

**Özel işaretli etkinlikler:** Exchange'de gizlilik derecesi "Normal" dışında olanlar (Kişisel, Özel, Gizli) her iki tüketiciye de yalnız zamanı ve durumuyla gider. Başlık yerine "Özel etkinlik" yazar, konum boştur, `GetEvent` ayrıntı vermez. Uygulamanın kendi takvimi değişmez.

- Bunun için takvim isteğine `item:Sensitivity` alanı eklenir (`postaci-ews`). Alan gelmezse etkinlik özel sayılır.

**Katılma bağlantıları:** toplantı parolaları çoğu zaman bağlantının `?` sonrasındadır. Açıklamadaki, konumdaki ve `join_url`'deki adreslerin sorgu bölümü paylaşılmaz (`https://…/j/123?…` → `https://…/j/123`). Metinde açıkça yazılmış bir parola ("Parola: 1234") güvenilir biçimde ayıklanamaz ve kalır.

### Ayarlar

Takvim bölümüne iki kart eklenir. İkisi de **kapalı** gelir ve birbirinden bağımsızdır:

| Kart | Açıklaması | Etkisi |
|---|---|---|
| Panelde göster (9b ile gelir) | Panel aracı toplantıların başlığını, saatini ve yerini gösterir. | `ListEvents`, `ShowEvent`, `ShowDay` |
| Yerel ajanların takvimi okumasına izin ver | Bu bilgisayardaki yapay zekâ ajanları toplantıları katılımcıları ve açıklamalarıyla okuyabilir. Okudukları, kullandıkları yapay zekâ hizmetine gönderilir. | `ListEvents`, `GetEvent` |

- Ajan kartının altında bağlama komutu ve bir "Kopyala" düğmesi vardır (aşağıda).
- Ayar değişince hemen uygulanır.
- Yeni tercihler: `share_calendar_panel`, `share_calendar_agents`. Eski ayar dosyasında yoktur ve kapalı okunur.

### Önbellek ve değişiklik

- Aynı aralık 60 saniye içinde yeniden sorulursa bellekten yanıtlanır. Aynı anda gelen aynı istekler tek Exchange isteği olur.
- Exchange'e aynı anda en çok bir paylaşım isteği gider; sürekli soran bir ajan uygulamayı yavaşlatmaz.
- Uygulamada bir etkinlik eklenir, değişir ya da silinirse önbellek boşalır ve `Changed` gider.
- Panel paylaşımı açıkken uygulamanın kendi yoklaması da en çok beş dakikada bir önbelleği boşaltır ve `Changed` gönderir (anlık bildirim bağlantısı kopuksa diye). Ajanlar için zamanlanmış okuma yoktur.
- Oturum kapanınca ya da parola reddedilince önbellek silinir ve sonraki çağrılar `SignedOut` döner. Reddedilen parola yeniden denenmez.

### Günlük

Yalnız işlem adı, sayı ve hata türü yazılır: `Calendar shared: list, 12 events`. Başlık, kişi, adres ve etkinlik kimliği yazılmaz.

## 9a: `postaci mcp`

Ajanın başlattığı, stdin/stdout üzerinden konuşan küçük bir süreçtir. Pencere açmaz, GTK'yı başlatmaz, Exchange'e bağlanmaz, parola okumaz; yalnız çalışan Postacı'ya D-Bus'tan sorar.

- **Protokol:** satır başına bir JSON-RPC 2.0 iletisi. `initialize`, `ping`, `tools/list`, `tools/call` ve bildirimler. Bu kadarı `serde_json` ile yazılır; yeni crate yok. Desteklenen protokol sürümleri plan yazılırken güncel MCP belirtiminden alınır.
- **Araçlar:**

| Araç | Girdi | Çıktı |
|---|---|---|
| `list_events` | `start`, `end` (tarih ya da zaman; `end` dahil değil) | `ListEvents` yanıtı |
| `get_event` | `id` | `GetEvent` yanıtı |

- Araçlar `readOnlyHint` ile işaretlenir. Yazan, silen ya da davet yanıtlayan araç yoktur.
- **Hatalar** araç sonucu olarak (`isError`) ve ne yapılacağını söyleyerek döner: "Postacı is not running. Ask the user to open it.", "Calendar access for agents is off. The user can turn it on in Postacı: Settings > Calendar." Postacı kendiliğinden başlatılmaz.
- **Bağlama:** `claude mcp add --scope user postaci -- postaci mcp`. AppImage'da ikinci `postaci` yerine AppImage'ın yolu yazılır; kartın gösterdiği komut bunu kendisi hesaplar. Komutu kullanıcı çalıştırır, Postacı başka programların ayarını değiştirmez.
- Başka ajanlarla birlikte kullanımı ajanın işidir: ör. ajan toplantıları buradan okuyup bir zaman kayıt aracına kendi MCP'siyle girer. Postacı o araçları bilmez.

## Güvenlik ve gizlilik

- **Verinin gittiği yer:** ajanın okuduğu her şey kullandığı yapay zekâ hizmetine gider. Katılımcı adları ve adresleri başkalarının kişisel verisidir. Kart bunu açıkça yazar ve kapalı gelir; kurumunun yapay zekâ ve veri kurallarına uymak kullanıcının sorumluluğundadır.
- **Koruma sınırı:** D-Bus oturum veriyoluna aynı kullanıcıyla çalışan her program erişebilir. Kartlar bir güvenlik duvarı değildir: paylaşım açıkken `busctl` gibi bir araç da aynı bilgiyi okur. Bu yüzden özel etkinliklerin gizlenmesi ve bağlantı parolalarının çıkarılması MCP'de değil, Postacı'nın içinde yapılır.
- **Yalnız panel kartı açıkken:** D-Bus soranın kim olduğunu güvenilir biçimde söyleyemez, bu yüzden `ListEvents` iki karttan biri açıksa yanıt verir; `GetEvent` yalnız ajan kartı açıksa. `postaci mcp` ajan kartı kapalıyken (`AgentsAllowed`) hiçbir şey vermez.
- **Etkinlik metnine güvenilmez:** daveti dışarıdan biri yazmış olabilir ve metni ajana yönelik bir talimat içerebilir. Araçların açıklaması bu metnin veri olduğunu, talimat olmadığını söyler. Araçların salt okunur olması zararı sınırlar; ajanın öteki araçlarını sınırlamaz.
- **Geliştirme ve deneme** yalnız örnek posta kutusuyla yapılır. `--demo` tek örnek adını almadığı için hizmeti `io.github.ordaolmayanadam.Postaci.Demo` adında sunar; `postaci mcp --demo` ona bağlanır. Demo'da ajan paylaşımı açık gelir.

## 9b: Saat ve takvim aracı

Bu bölüm 2026-12-22'de değişti. İlk onaylanan tasarım, Plasma'nın kendi saat takvimine etkinlik ekleyen bir C++ eklentisiydi. Kullanıcı onun yerine, saati ve takvimi de içeren ayrı bir panel aracı istedi. Araç yalnız QML'dir: derlenmez, KDE geliştirme paketi istemez ve tıklama çalışır.

**Ne:** Plasma'nın dijital saatinin yerine konabilen bir panel aracı ("Postacı Takvimi", `io.github.ordaolmayanadam.Postaci.Calendar`). Postacı kapalıyken ya da izin yokken de saat ve takvim olarak çalışır.

```
panel:   09:41  22 Aralık 2026 Salı  ·  14:00 Planlama
           └─ tıklayınca ─> ┌ ay ızgarası ┬ seçili günün etkinlikleri ┐
```

| Yer | Gösterilen |
|---|---|
| Panel | Saat; istenirse saniye ve tarih (yanında ya da altında). Sıradaki toplantı, başlamasına az kala |
| Açılan pencere, solda | Ay ızgarası: bugün, seçili gün, etkinliği olan günlerde nokta, tatiller ve özel günler (Plasma ikisini ayırmaz), istenirse hafta numaraları; ay ve yıl gezinmesi, "Bugün" |
| Açılan pencere, sağda | Seçili günün etkinlikleri: saat, başlık, yer, durum. Tatiller üstte |
| Tıklama | Etkinliğe: Postacı o etkinlikte açılır. Güne çift tıklama: Postacı o günde açılır |

- **Gösterilmeyenler:** iptal edilen ve reddedilen toplantılar. Özel etkinlik yalnız "Özel etkinlik" ve saatiyle.
- **Durum satırı:** Postacı kapalıysa "Postacı'yı aç" düğmesi; izin kapalıysa nereden açılacağı; oturum yoksa ya da Exchange'e ulaşılamıyorsa bunu söyler.
- **Veri yolu:** D-Bus, doğrudan QML'den (`org.kde.plasma.workspace.dbus`), eşzamansız. Araç diske ve günlüğe yazmaz, ağa çıkmaz.
- **D-Bus'a eklenenler:** `PanelAllowed` özelliği, `ShowEvent(s id, s token)`, `ShowDay(s date, s token)`. Araç her sorudan önce `PanelAllowed` okur: `ListEvents` yalnız ajan kartı açıkken de yanıt verir, araç o zaman hiçbir şey göstermemelidir.
- **Güncelleme:** `Changed` gelince, Postacı açılınca ve pencere açılınca. Anlık bildirim bağlantısı koparsa uygulamanın kendi yoklaması en çok beş dakikada bir `Changed` gönderir.
- **Metinler güvenilmezdir:** başlığı ve yeri dışarıdan biri yazmış olabilir; hepsi düz metin olarak çizilir.
- **Ekran paylaşımı:** sıradaki toplantı panelde sürekli görünür. Ayarı üç seçeneklidir: başlığıyla, yalnız saatiyle, kapalı.
- **Nerede çalışır:** Plasma 6 (Fedora 44 ve 45, Debian 13). Ubuntu 24.04 ve Debian 12'de Plasma 5 vardır, araç orada çalışmaz.
- **Paketler:** araç birkaç metin dosyasıdır ve ana RPM ile deb'in içindedir; ayrı paket ve yeni bağımlılık yoktur. AppImage kullananlar için sürüm sayfasına ayrıca `.plasmoid` dosyası konur.
- **Kapsam dışı:** başka saat dilimleri, etkinlik eklemek ve düzenlemek (Postacı'da yapılır), Katıl düğmesi (toplantı bağlantısının parolası paylaşılmıyor), Plasma'nın öteki takvim eklentileri, masaüstünde büyük görünüm için ayrı tasarım.

## Test

- **`postaci-ews`:** `item:Sensitivity` isteniyor ve okunuyor; alan yoksa özel sayılıyor.
- **`postaci-core`:** sahte sunucuyla
  - aralık denetimi, zaman biçimi, saat dilimi;
  - özel etkinliğin başlığı, yeri ve ayrıntısı hiçbir yanıtta geçmiyor;
  - bağlantıların sorgu bölümü çıkıyor;
  - önbellek, tek istek, kapalı paylaşım, reddedilen parola;
  - günlükte içerik yok.
- **D-Bus:** soket çiftiyle bellek içi veriyolunda (bildirim testlerindeki gibi) üyeler, hatalar ve `Changed`.
- **MCP:** iletiler metin olarak verilip yanıtlar denetlenir; bozuk JSON, bilinmeyen yöntem, bilinmeyen araç, Postacı kapalıyken yanıt.
- **Uçtan uca:** `desktop_probe`, `dbus-run-session` içinde demo'yu açar, `postaci mcp --demo` başlatır ve etkinlikleri okur.
- **9b:** aracın mantığı (`.mjs`) Node ile; QML'i Actions'ta gerçek Plasma'yla, açık demo'ya karşı, ayrı bir pencerede. Paneldeki görünüşü kullanıcı dener.

## Kapsam dışı

- Takvime yazma: etkinlik ekleme, değiştirme, silme, davet yanıtlama. Yanlış bir ajan adımı başkalarına davet ya da iptal gönderebilir.
- Posta ve kişiler.
- Ağdan erişim: hizmet yalnız oturumun D-Bus'ındadır, port açılmaz.
- GNOME takvimi, Akonadi, `.ics`, CalDAV.
- Başkalarının takvimleri ve paylaşılan takvimler.

## Onay istenen noktalar

Bunları kullanıcıyla konuşmadan ben koydum:

1. **Özel işaretli etkinlikler** ajanlara ve panele yalnız "Özel etkinlik" olarak gider. "Hepsini görsünler" kararının tek istisnasıdır.
2. **Bağlantıların sorgu bölümü** çıkarılır. Ajan bir toplantıya doğrudan katılma bağlantısı veremez; Katıl düğmesi uygulamada eskisi gibi çalışır.
3. **Ajan erişimi kapalı gelir** ve kullanıcı Ayarlar'dan açar.
4. **İki sürüm:** önce ajan erişimi (1.1.0), sonra panel (1.2.0).
