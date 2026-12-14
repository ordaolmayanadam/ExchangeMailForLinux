# Aşama 4a: Takvimi okumak ve yanıtlamak — kısa tasarım

Durum: onaylandı (14 Aralık 2026). Plan: [2026-12-14-asama-4a-takvim.md](../plans/2026-12-14-asama-4a-takvim.md). Üst belge: [2026-12-10-postaci-linux-design.md](2026-12-10-postaci-linux-design.md), bölüm 6, 7.3 (toplantı daveti kartı), 7.5, 7.8, 9 (Aşama 4). Aşama 4 ikiye bölündü: 4a takvimi okur ve yanıtlar, 4b takvime yazar.

## Amaç

Takvim sayfası Linux'ta açılır ve Windows'taki takvim gibi kullanılır: hafta görülür, bir etkinliğin ayrıntısı okunur, davete yanıt verilir, etkinlik silinir ya da toplantı iptal edilir. Posta sayfasında açılan bir davet, iptal ya da yanıt iletisi kendi toplantı şeridini gösterir. Bu aşamadan sonra takvimde yapılamayan tek şey etkinlik oluşturmak ve değiştirmektir (4b).

Kaynak: `CalendarPage.xaml` ve `.xaml.cs`, `CalendarPage.BusyDays.cs`, `WeekGridView.cs`, `CalendarViewModel.cs`, `MeetingInvitationViewModel.cs`, `MeetingPrep.cs`, `MeetingText.cs`, `MeetingLink.cs`, `StatusKind.cs`, `MainViewModel.cs`'in toplantı üyeleri (C# deposu, `96d1e71`). Yerleşim ve davranış XAML'den ve görünüm modelinden gelir; görünüm Buzul.

## Kapsam

- **Gezinme:** Takvim düğmesi ve Ctrl+2 açılır (şimdi devre dışı). Takvim ilk açıldığında yüklenir; açılmadan hiçbir şey okunmaz.
- **Sütunlar:** ay 316 px (264–480), gündem kalan alan (en az 360), ayrıntılar 400 px (280–900), aralarında sürükleyici. Ayrıntılar yalnızca bir etkinlik seçiliyken görünür. Genişlikler tercihlerdeki `calendar_sidebar_width` ve `calendar_detail_pane_width`'te tutulur. F6 / Shift+F6 ay, gündem ve ayrıntılar arasında dolaşır.
- **Sol sütun** (pencere zemininde, kart değil):
  - "Yeni etkinlik" düğmesi; 4b'ye kadar devre dışı.
  - Küçük ay takvimi: kısaltılmış gün adları ("Pzt"), haftanın ilk günü dile göre, bugün vurgulu, önceki ve sonraki ayın günleri soluk, ‹ › ile ay değişir.
  - Bir güne tıklamak gündemi o güne götürür.
  - Etkinliği olan günün altında nokta. Görünen haftalar için ayrıca okunur. İptal edilmiş ve yinelenen etkinlikler nokta koymaz (her haftaya aynı nokta düşerdi). Gece yarısı biten etkinlik bittiği günü kapsamaz.
- **Gündem kartı:**
  - Başlık: aralık metni. Günde "14 Aralık 2026 Pazartesi" (Windows'un `D` biçimi); haftada "14–20 Aralık 2026"; ayda "Aralık 2026". Sağda yüklenirken ilerleme halkası.
  - Satır: Bugün, ‹ ›, Gün/Hafta/Ay seçimi, Yenile (F5).
  - Hata şeridi kapatılabilir ("Takvim yüklenemedi: …").
  - Altta geri al çubuğu (Ctrl+Z da çalışır) ve "{n} etkinlik" satırı (etkinlik yoksa satır yok).
- **Gün ve hafta ızgarası:**
  - Saat yüksekliği 48 px, saat sütunu 60 px. 01:00–23:00 etiketleri. Açılınca 07:30'a kaydırılır.
  - Gün başlıkları: haftada "Pzt 14", günde "Pazartesi, 14 Aralık". Bugünün adı vurgu renginde bir etiket içinde.
  - "Tüm gün" satırı yalnızca tüm gün etkinliği varken görünür. 24 saat ve daha uzun süren etkinlikler de oraya gider; tüm gün etkinliği yerel gece yarısından gece yarısına sayılır.
  - Bugün sütunu vurgunun, hafta sonu nötr dolgunun çok hafif tonunda.
  - Bugün sütununda "şimdi" çizgisi, başında sütun kenarına ortalanmış 10 px nokta (`nowLine` rengi). Çizgi dakikada bir ilerler (benim kararım: Windows'ta yalnızca takvim yeniden çizilince yer değiştiriyordu).
  - Çakışan etkinlikler yan yana. C#'taki küme algoritması aynen: başlangıca, sonra uzunluğa göre sıralanır; bir küme bitene dek sütun boşalınca yeniden kullanılır. Süresiz etkinlik 15 dakikalık yer kaplar. Blok en az 20 px.
  - Blok: durum renginin açık tonu ve solda koyu şerit. Önce konu (sığdığı kadar satır), altta başlangıç saati. Sığmazsa yalnızca konu. Seçili blok çerçeveli ve tonu daha koyu.
  - Bitmiş etkinlik 0,65, iptal edilmiş 0,55 saydamlıkta. İptal edilmişin konusu "İptal edildi: " ile başlar.
- **Ay görünümü:** ızgara değil, gün başlıklı ajanda listesi.
  - Satır: 4 px durum şeridi, 96 px saat sütunu ("Tüm gün" ya da başlangıç–bitiş), konu (kalın), yer.
  - Toplantıda ya yanıt satırı ("Düzenleyen sizsiniz") ya da yanıt rozeti (renkli nokta, "Kabul edildi"…).
  - Gün başlıkları seçilemez. Seçili satır arka planıyla belli olur, yanında çizgi yok.
  - Aralığın başından önce başlayan etkinlik ilk günün altında listelenir.
  - Boşsa soluk takvim simgesi ve "Bu aralıkta etkinlik yok".
- **Seçim ve ayrıntılar:**
  - Bloğa ya da satıra tıklamak seçer ve ayrıntıyı (`GetItem`) okur. ✕ ya da Esc seçimi bırakır.
  - Seçilmemişken soluk simge ve "Ayrıntıları görmek için bir etkinlik seçin".
  - Araç çubuğu:
    - "Toplantıya katıl", yalnızca bağlantı varken; ipucunda sunucunun adı. Bağlantı sistem tarayıcısında açılır.
    - Düzenle: kendi etkinliğinde görünür, 4b'ye kadar devre dışı.
    - Davette "Yanıtınız:" ve Kabul et / Belki / Reddet geçiş düğmeleri; verilen yanıt basılı.
    - Ayırıcı; "Sil / iptal et"; sağda ✕.
  - İçerik:
    - Konu.
    - 44 px takvim sayfası (ay kısaltması vurgu şeridinde, gün numarası).
    - "Perşembe 3 Aralık · 14:00 – 15:00" ve süre "(1 sa 30 dk)". Tüm gün etkinliğinde "Tüm gün", tek günlükte süre yok.
    - "Bugün"/"Yarın" rozeti; "Yer · Düzenleyen: Ad".
  - Yanıt bekleyen davette boş/çakışma satırı. Toplantının kendisi ve "boş" gösterilen zaman sayılmaz. Boşsa "Bu saatte takviminiz boş"; çakışmada "Çakışıyor:", ilk etkinliğin adı ve "ve {n} etkinlik daha".
  - Hazırlık kartı:
    - Başlık "Katılımcılar" ve yanında sayı hapları (kabul, belirsiz, yanıt yok, reddetti; düzenleyen ve sıfırlar sayılmaz).
    - "Reddeden: …", "Yanıt yok: …".
    - Katılımcılar yanıt renginde noktayla: önce düzenleyen bir kez, kendiniz "(siz)" ile işaretli.
    - "İsteğe bağlı" katılımcılar.
    - Ayırıcı ve davetteki ekler. Tıklayınca Windows'taki gibi "Farklı kaydet" sorulur (posta sayfasının kaydetme yolu).
    - Ek yoksa kart yalnızca kişileri, kişi yoksa yalnızca ekleri gösterir. Düz randevuda kart yok.
  - Davet metni: okuma bölmesindeki ileti gövdesi çerçevesi ve kuralları; uzak resimler tercihe göre.
- **Yanıt verme** (ayrıntılardan): zaten verilmiş yanıt yeniden gönderilmez. Başarıda takvim yeniden okunur, durum satırında "Toplantı kabul edildi.", "Belki yanıtı gönderildi." ya da "Toplantı reddedildi.". Hatada şerit gösterilir ve düğmeler hâlâ geçerli yanıtı gösterir.
- **Silme ve iptal:**
  - "Sil / iptal et" yalnızca kendi etkinliğinizde, düzenlediğiniz toplantıda ve iptal edilmiş toplantıda görünür. Katıldığınız, iptal edilmemiş bir toplantı silinmez, reddedilir (Windows'taki gibi; düzenleyen gelmediğinizi bilir).
  - Kendi etkinliği ve iptal edilmiş toplantı sorusuz Silinmiş Öğeler'e taşınır, geri alınabilir.
  - Düzenlediğiniz toplantıyı iptal etmek önce sorar (düğmede eylemin adı), katılımcılara iptal gider, geri alınamaz.
  - Yinelenen etkinlikte "yalnızca bu tekrar mı, tüm seri mi" sorusu aynı zamanda onaydır. Seri seçilirse seri asıl kaydı (`get_recurring_master`) silinir. Vazgeçilirse hiçbir şey silinmez.
- **Eşitleme:**
  - Başka yerde yapılan değişiklikler posta sayfasının düzenli denetimi ve Exchange bildirimleriyle gelir. Bildirimde yalnızca takvim klasörünü ilgilendirenler dikkate alınır; yeniden bağlanmadan sonraki boş grup her zaman ilgilendirir.
  - Hiçbir şey değişmediyse yeniden çizilmez. Seçili etkinlik seçili kalır; değişmediyse ayrıntısı yeniden okunmaz.
  - Kullanıcı bu sırada başka haftaya geçtiyse onunki kazanır. Hata bir sonraki denetimi bekler.
- **Posta sayfasındaki toplantı şeridi** (`MeetingInvitationViewModel`):
  - Davet (`IPM.Schedule.Meeting.Request`): takvim sayfası, ne zaman, süre, yer ve düzenleyen, boş/çakışma.
    - Kabul et / Belki / Reddet. Exchange yanıtlanan daveti Silinmiş Öğeler'e taşır: düz satır listeden çıkar, konuşma satırı yeniden okunur.
    - Başka yerde verilmiş yanıt düğmeler yerine "Kabul ettiniz, takviminizde" ya da "Belki dediniz, takviminizde" olarak görünür, yanında "Yanıtı değiştir".
    - "Takvimde göster" takvime geçer, toplantının gününe gider ve onu seçer.
  - İptal (`…Canceled`): "Toplantı iptal edildi", saat üstü çizili, sayfa soluk.
    - Toplantı takvimdeyse "Takvimden kaldır" (`remove_meeting_from_calendar`; düzenleyene bir şey gitmez); kaldırılınca "Takvimden kaldırıldı".
    - Toplantının saatleri iptal iletisinde yoksa takvimdeki kaydından alınır.
  - Yanıt (`…Resp.Pos/Tent/Neg`): "Burak Şahin kabul etti" (yeşil tik, sarı soru, kırmızı çarpı), ne zaman ve yer; yapılacak bir şey yok.
  - Toplantının takvimdeki kaydı kimliğiyle bulunur. Yinelenende ise aynı saat ve düzenleyenle eşleşen toplantı alınır.
- **Demo:** demo posta kutusuna takvim gelir:
  - bu haftaya yayılmış etkinlikler: çakışan iki toplantı, bir tüm gün etkinliği, bir iptal edilmiş toplantı, katılma bağlantısı olan bir çevrimiçi toplantı (Windows demosundaki gibi şirketin Jitsi sunucusunda; Teams yalnızca yer adı), haftalık yinelenen bir toplantı;
  - Gelen Kutusu'nda bir davet, bir iptal ve bir katılımcı yanıtı.
  - Yanıt, silme, geri alma ve "Takvimden kaldır" demoda çalışır.
- **Kısayollar:** Ctrl+2, F5, F6/Shift+F6, Esc, Ctrl+Z. Ctrl+N 4b'de.

## Kapsam dışı

- **4b'ye kalanlar:** Etkinlik diyaloğu (yeni, düzenle, seriyi düzenle), uygunluk görünümü, yineleme seçimi, sürükleyerek taşıma ve boyutlandırma, boş saate çift tıklayınca yeni etkinlik, Ctrl+N. Bu aşamada "Yeni etkinlik" ve Düzenle devre dışı; ızgarada sürükleme ve çift tıklama hiçbir şey yapmaz.
- **Hatırlatıcılar Aşama 7'ye** (`ReminderWatcher`, `ReminderTiming`, `RemindersTests`'in hatırlatıcı satırları). Eşleşme tablosu onları Aşama 4'e koymuştu, ama gösterilecekleri masaüstü bildirimi Aşama 7'de geliyor. Toplantı bağlantısını bulan `MeetingLink` 4a'da: "Toplantıya katıl" onu kullanır.
- **Kişi kartı** (katılımcıya tıklamak): Aşama 5.
- **Takvim ayarları** (hatırlatıcılar, kurumun toplantı adresleri): Aşama 6. Bu aşamada `meeting_hosts` tercihi yalnızca okunur.

## Yaklaşımlar

1. **Izgara HTML öğeleriyle; yerleşim çekirdekte hesaplanır** (seçilen). Her blok mutlak konumlu bir `div`. Üst ve yükseklik dakikadan, sol ve genişlik küme sütunundan yüzde olarak. Konumu `postaci-core`'daki saf bir işlev hesaplar (C#'ta görünümün içindeydi, testi yoktu); böylece çakışma ve tüm gün kuralları testle sabitlenir. Renkler palet değişkenlerinden gelir, ekran okuyucu blokları okur, 4b'nin sürüklemesi aynı öğelere eklenir.
2. **SVG ile çizmek.** Çizgiler ve yerleşim kolay. Ama metin kaydırma ve kırpma elle yapılır, odak ve erişilebilirlik zayıf. Reddedildi.
3. **Tuval (`canvas`) ile çizmek.** En hızlısı, ama tıklama, ekran okuyucu, yüksek karşıtlık ve tema her şeyi elle yapılır; palet değişkenleri doğrudan kullanılamaz. Reddedildi.

Küçük ay takvimi de bileşen olarak yazılır; WebKitGTK'nin tarih seçicisi Buzul görünümüne uymaz ve nokta gösteremez.

## Kısıtlar

- Üst belgenin ve önceki aşamaların Global Constraints'i geçerli: metinler resx'ten (takvim anahtarları zaten `generated.rs`'te), renkler paletten (durum renkleri ve `nowLine` hazır), Exchange dışında ağ yok, günlüğe konu/adres/gövde yazılmaz, testler ağa çıkmaz.
- Saatler yerel saat dilimine göre gösterilir; Exchange UTC döndürür. Tüm gün etkinlikleri yerel gece yarısına çekilir (C#'taki gibi).
- Gerçek hesapta yazma yalnızca deneme için oluşturulan etkinliklerle ve kendine gönderilen davetlerle. 4b'den önce etkinlik oluşturamadığımız için gerçek sunucu denetimi kullanıcının Outlook'ta ya da telefonda açtığı bir deneme etkinliğiyle yapılır.

## Planlayana kalanlar

- `CalendarViewModel`'in Rust'taki durum yapısı (aralık, seçili etkinlik, ayrıntı, yükleme ve eşitleme bayrakları), ızgara yerleşim işlevinin imzası, küçük ayın nokta sorgusunun ne zaman yapılacağı.
- Posta sayfasıyla takvim arasındaki "Takvimde göster" geçişinin kabukta nasıl yapılacağı.
- Eşitlemenin posta sayfasının mevcut denetim ve bildirim döngüsüne nasıl bağlanacağı.
- Demo takvim verisinin ayrıntısı (tarihler "bugün"e göre).
- Taşınacak testler: `CalendarSyncTests`, `MeetingInvitationTests`, `MeetingCancellationTests`, `MeetingReplyTests`, `MeetingPrepTests`, `EventDetailCardTests`, `CalendarEditingTests`'in silme/iptal satırları, `RemindersTests`'in toplantı bağlantısı satırları, `DeleteUndoTests` ve `DemoMailboxTests`'in takvim satırları. Eşleşme tablosunda 4b'ye ve Aşama 7'ye kalanlar gerekçesiyle işaretlenir.
