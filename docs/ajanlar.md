# Yerel ajanlar takvimi okuyabilir

Bu bilgisayardaki bir yapay zekâ ajanı (Claude Code gibi) takvimi açık olan Postacı'dan okuyabilir. Erişim **kapalı gelir** ve yalnız okumadır: ajan etkinlik açamaz, değiştiremez, silemez, davet yanıtlayamaz. Postaya ve kişilere erişim yoktur.

## Açmak ve bağlamak

1. Postacı'da **Ayarlar › Takvim › Yerel ajanların takvimi okumasına izin ver** açılır.
2. Kartın altında çıkan komut terminalde bir kez çalıştırılır. RPM ve deb kurulumunda:

   ```bash
   claude mcp add --scope user postaci -- postaci mcp
   ```

   AppImage'da ve kaynaktan kurulumda kart, programın tam yolunu yazar. AppImage taşınırsa komut yeniden çalıştırılır.
3. Başka bir ajanda, ayarlarına stdio sunucusu olarak `postaci mcp` eklenir.

Postacı açık ve oturum açılmış olmalıdır; tepside durması yeter. Kapatılıp açılınca ajanın bir şey yapması gerekmez.

İzin tek hesap içindir: oturum kapatılınca ya da başka bir adresle girilince kapanır.

Bağlantıyı kaldırmak için kart kapatılır (hemen geçerli olur) ve `claude mcp remove --scope user postaci` çalıştırılır.

Exchange'siz denemek için `postaci --demo` açıkken `postaci mcp --demo` kullanılır.

## Ne verilir, ne verilmez

| Araç | Verdiği |
|---|---|
| `list_events(start, end)` | Aralıktaki etkinlikler: başlık, başlangıç, bitiş, yer, meşgul durumu, sizin yanıtınız; toplantı, yinelenen, iptal ya da özel olduğu |
| `get_event(id)` | Listelenen bir etkinliğin ayrıntısı: düzenleyen, katılımcılar ve yanıtları, açıklama, toplantı bağlantısı, eklerin adları |

- **Aralık:** `YYYY-MM-DD` ya da RFC 3339 zamanı. `end` dahil değildir; aralık en çok 62 gündür.
- **Özel etkinlikler:** Exchange'de "Normal" dışında işaretli etkinliklerin (özel, kişisel, gizli) yalnız saati, durumu ve "Özel etkinlik" yazısı verilir. Başlık, yer, katılımcı ve açıklama verilmez.
- **Bağlantılar** `?` ve `#` sonrası olmadan verilir: toplantı hizmetleri parolayı orada taşır. `kullanıcı:parola@` kısmı da çıkarılır. Açıklamaya düz yazıyla yazılmış ya da bağlantıdan sonraki satıra düşmüş bir parola ayıklanmaz.
- **Ekler:** yalnız adları verilir.
- **Uzun açıklama** 20.000 karakterde kesilir (`description_truncated`).

## Bilinmesi gerekenler

- **Veri nereye gider:** ajanın okuduğu her şey, kullandığı yapay zekâ hizmetine gider. Katılımcı adları ve adresleri başka insanların kişisel verisidir. Açmadan önce kurumun yapay zekâ ve veri kurallarına bakılmalıdır.
- **Kart bir güvenlik duvarı değildir:** açıkken aynı oturumda çalışan her program takvimi oturum veriyolundan okuyabilir. Kapalıyken `GetEvent` hiçbirine yanıt vermez; `ListEvents` yalnız [panel aracının](panel-araci.md) izni açıksa verir, çünkü veriyolu soranları ayırt edemez. `postaci mcp` bu kart kapalıyken hiçbir şey vermez.
- **Davet metni başkasının yazısıdır:** içine ajana yönelik bir talimat konmuş olabilir. Araçların açıklaması ajana bu metnin veri olduğunu söyler; bu bir güvence değildir. Ajanın öteki araçlarına izin verirken bu akılda tutulmalıdır.
- **Günlük:** yalnız kaç etkinlik verildiği ya da hata türü yazılır (`Calendar shared: list, 12 events`).

## Nasıl çalışır

`postaci mcp` pencere açmaz, hesabı ve parolayı bilmez, bir şey saklamaz. Standart girdi ve çıktıda MCP konuşur; hem 2026-07-28 sürümünü hem `initialize` ile başlayan eskileri (2025-11-25, 2025-06-18) bilir. Her soruyu oturum veriyolundan açık Postacı'ya sorar:

| | |
|---|---|
| Ad | `io.github.ordaolmayanadam.Postaci` (örnek posta kutusunda `….Postaci.Demo`) |
| Nesne | `/io/github/ordaolmayanadam/Postaci/Calendar` |
| Arayüz | `io.github.ordaolmayanadam.Postaci.Calendar1` |
| Yöntemler | `ListEvents(s start, s end) → s`, `GetEvent(s id) → s` (JSON); `ShowEvent(s id, s token)`, `ShowDay(s date, s token)`: pencerede açar |
| Özellikler | `AgentsAllowed` (b), `PanelAllowed` (b) |
| Sinyal | `Changed()`: takvim, izin ya da oturum değişti; içerik taşımaz |
| Hatalar | `io.github.ordaolmayanadam.Postaci.Error.` + `Disabled`, `SignedOut`, `Offline`, `InvalidRange`, `NotFound` |

Aynı aralığın yanıtı bir dakika tutulur; Exchange bir değişiklik bildirince hemen bırakılır. Exchange'e aynı anda tek istek gider ve en çok 20 saniye beklenir. `ShowEvent` ve `ShowDay` yalnız panel aracının izniyle çalışır.
