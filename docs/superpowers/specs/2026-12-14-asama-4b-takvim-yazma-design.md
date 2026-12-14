# Aşama 4b: Takvime yazmak — tasarım

Durum: yaklaşım onaylandı (14 Aralık 2026). Üst belge: [2026-12-10-postaci-linux-design.md](2026-12-10-postaci-linux-design.md), bölüm 7.5 (takvim, "Yeni / düzenlenen etkinlik"), 9 (Aşama 4). Önceki aşama: [2026-12-13-asama-4a-takvim-design.md](2026-12-13-asama-4a-takvim-design.md). C# kaynağı: `ExchangeMail`, `deneme/duzen` dalı, `96d1e71`.

## Amaç

4a'dan sonra takvim okunuyor ve yanıtlanıyor ama yazılamıyor. 4b bu açığı kapatır: yeni etkinlik ya da toplantı oluşturmak, kendi etkinliğini, bir tekrarını ya da tüm seriyi düzenlemek, ızgarada sürükleyerek taşımak ve alt kenarından çekip bitişini değiştirmek. Bu aşamadan sonra takvimde Windows'ta yapılıp Linux'ta yapılamayan iş kalmaz (anımsatıcılar Aşama 7, kişi kartı Aşama 5).

Ağ tarafı hazır: `create_appointment`, `update_appointment`, `move_appointment`, `get_recurring_master`, `get_availability`, `resolve_names` ve rehber araması Aşama 1'de yazıldı ve testli (`postaci-ews/src/ops/calendar.rs`, `items.rs`, `contacts.rs`). 4b'de yeni EWS kodu yazılmaz; iş çekirdekte (`postaci-core`), demoda ve arayüzdedir.

## Kapsam

### Etkinlik diyaloğu (`AppointmentDialog.xaml`, `.xaml.cs`)

Takvim sayfasının içinde açılan kipli diyalog (C#'ta `ContentDialog`; 4a'nın kapsam sorusu gibi `role="dialog"`, `aria-modal`). Form 600 px genişlikte; diyalog en çok 720 px. Diyalog yüksekliği pencereye sığmazsa form kendi içinde kayar, düğmeler her zaman görünür.

- **Başlık:** "Yeni etkinlik"; düzenlemede "Etkinliği düzenle", toplantıda "Toplantıyı düzenle", seride "Seriyi düzenle".
- **Alanlar, C#'taki sırayla ve gruplarla** (grup araları alan aralarının iki katı):
  1. Seri bilgi şeridi (yalnızca seri düzenlenirken; `Appointment_SeriesHint`). Konu. Katılımcılar: yazma penceresindeki etiketli alıcı kutusu (öneri listesi, adla etiket, geçersiz adres işareti). Etikete tıklamak bu aşamada bir şey yapmaz (kişi kartı Aşama 5).
  2. "Tüm gün" kutusu. Başlangıç ve bitiş birer satırda: etiket, tarih kutusu, saat seçimi; bitişin yanında süre ("30 dk"; tüm günde gün sayısı; bitiş başlangıçtan önceyse boş). Tüm gün seçilince saatler gizlenir (soluklaşmaz).
  3. "Uygunluğu göster" düğmesi, yüklenirken halka, yanında ipucu; yüklendikten sonra ipucu "{tarih} · 07:00–20:00" olur. Altında uygunluk çizelgesi (aşağıda).
  4. Konum. Yinele (Yinelenmez, Her gün, Her iş günü, Her hafta {gün adı}, Her ay {ayın günü}, Her yıl {gün ay}) ve yanında, yalnız yineleme seçiliyken, Son tekrar tarihi. Yineleme satırı yalnızca yeni etkinlikte görünür; seçenek adları başlangıç tarihi değişince yenilenir, seçili sıra korunur.
  5. Anımsatıcı (Yok, 5 dk, 15 dk, 30 dk, 1 sa, 1 gün; varsayılan 15 dk) ve Durumum (Boş, Belirsiz, Meşgul, Dışarıda; her seçenek ızgaradaki durum rengiyle bir kare; varsayılan Meşgul). Açıklama: 110 px yüksekliğinde düz metin kutusu.
  6. Hata şeridi (yalnız hata varken).
- **Düğmeler:** birincil düğme katılımcı yokken "Kaydet", katılımcı varken "Gönder", düzenlemede katılımcı varken "Güncellemeyi gönder". Ayrıca "İptal". Enter birincil düğmeyi, Esc İptal'i çalıştırır; yalnız Açıklama kutusunda Enter yeni satırdır (C#'ta `AcceptsReturn`). Açılınca odak Konu'dadır. Takvimde bir yazma sürerken (4a'nın `is_acting`'i) birincil düğme devre dışıdır; diyalog açık kalır, girilen hiçbir şey kaybolmaz (karar: tasarımcının; C#'ta bu koruma yoktu).
- **Saat seçimi:** 15 dakikalık adımlı açılır liste, 24 saat. Düzenlenen etkinliğin saati adıma denk düşmüyorsa (Outlook'ta 10:10'a kurulmuş gibi) o saat listeye kendi seçeneği olarak eklenir ve seçili gelir; böylece başka bir alanı değiştirip kaydetmek etkinliği kaydırmaz ve katılımcılara gereksiz güncelleme gitmez (karar: tasarımcının).
- **Başlangıç değerleri (yeni):** önerilen başlangıç bir sonraki yarım saate yuvarlanır, bitiş 30 dakika sonradır. Önerilen başlangıç: "Yeni etkinlik" düğmesi ve Ctrl+N'de gündemin günü bugünse şimdi, değilse o günün 09:00'u; boş saate çift tıklamada tıklanan yarım saat.
- **Düzenlemede doldurma:** konu, konum, tüm gün, başlangıç ve bitiş (tüm gün etkinliğinin bitişi son günü gösterir, yani Exchange'in bitişinden bir gün önce), zorunlu katılımcılar, açıklama (biçimli gövdenin düz metni), anımsatıcı (kayıtlı dakikaya eşit ya da büyük ilk seçenek; yoksa son seçenek; anımsatıcı yoksa "Yok"), durum. Seri düzenlenirken tarih kutuları kilitlidir; saat ve süre değişebilir. Yineleme satırı düzenlemede gizlidir.
- **Kaydederken denetim** (ilk hata hata şeridinde gösterilir, diyalog açık kalır): konu boş → `Appointment_SubjectRequired`; tarih yok → `AutoReply_PickDates`; geçersiz katılımcı adresi → `Appointment_InvalidAttendees` (adresler virgülle); bitiş başlangıçtan sonra değil → `Common_EndBeforeStart`; son tekrar başlangıçtan önce → `Appointment_RepeatUntilBeforeStart`. Tüm gün etkinliği yerel gece yarısından ertesi gece yarısına yazılır. Konu ve konum kırpılır. Açıklama düz metinden HTML'e çevrilir (`MailFormat.PlainTextToHtml` karşılığı).
- **Düzenlemede yazılanlar:** açıklama değişmediyse özgün biçimli gövde korunur (`body_changed`). Katılımcı listesi yalnız adresler değiştiyse yazılır, sıra ya da ad değişikliği sayılmaz (`attendees_changed`). Saatler yalnız değiştiyse yazılır; böylece bir serinin ayrı değiştirilmiş tekrarları saatlerini korur. Toplantıysa ya da katılımcı varsa güncelleme katılımcılara gider.
- **Kapatma:** İptal ya da Esc; başlıkta ✕ yok. C#'ta kaydedilmemiş değişiklik uyarısı yok, burada da yok.

### Uygunluk çizelgesi (`AvailabilityView.cs`)

- "Uygunluğu göster" o günün (başlangıç tarihi) 00:00–24:00 aralığı için kullanıcının ve katılımcıların meşgul bilgisini okur. Kullanıcı ilk satırdır ve "Siz" diye adlanır; katılımcı seçildiği adla, adsız yazılmış adres ve kullanıcının kendisi rehberdeki adla, o da yoksa adresle adlanır. Ad arama ile uygunluk okuması aynı anda yapılır.
- Çizelge 07:00–20:00'ı gösterir. Her kişi bir satır (24 px): solda 170 px'te baş harfli renkli yuvarlak ve ad (sığmazsa üç nokta; ipucu adres ya da sunucunun hatası). Sağda saat çizgileri üstünde meşgul blokları, haftadaki bloklar gibi: durumun açık tonu ve solda 3 px koyu şerit. Bilgisi alınamayan kişinin satırı soluk ve "Bilgi yok" yazar.
- Önerilen saat (formdaki başlangıç–bitiş) bütün satırları kesen tek bir bant; üstünde saatleri ("10:00–10:30"). Tüm gün etkinliğinde bant yok.
- Altında renk açıklaması: Meşgul, Belirsiz, Dışarıda; bloklar gibi çizilir.
- Çizelge bir kez açıldıktan sonra formu izler: saat değişince bant yeniden okumadan kayar; gün ya da katılımcılar değişince yeniden okunur. Daha eski ve geç gelen bir okuma yenisinin üstüne yazmaz. Hata ipucu satırında "{hata}" ile gösterilir (`Appointment_AvailabilityFailed`).
- Çizelge açılınca görünür alana kaydırılır.

### Düzenle ve seri

- Ayrıntıdaki Düzenle düğmesi kendi etkinliğinde etkin olur (4a'daki `can_edit`).
- Yinelenen etkinlikte önce 4a'nın kapsam sorusu sorulur (`Calendar_RecurringEditTitle`/`Question`): "Yalnızca bu" o tekrarı düzenler; "Tüm seri" önce seri ana öğesini okur (`get_recurring_master`; hata → `Calendar_SeriesLoadFailed`) ve diyaloğu seriyle açar; vazgeçmek hiçbir şey açmaz.
- Gün ve hafta ızgarasında bir bloğa çift tıklamak onu seçer, ayrıntısı yüklenince düzenleyiciyi açar (C# `EditWhenLoadedAsync`: en çok 5 saniye bekler; bu sırada başka etkinlik seçilirse vazgeçer; düzenlenemiyorsa yalnız seçer). Ay listesinde çift tıklamak düzenleyici açmaz (C#'taki `AgendaList`'te yok).
- Kaydedince takvim yeniden okunur, seçili etkinliğin ayrıntısı yenilenir, durum satırında `Calendar_EventUpdated` ya da `Calendar_MeetingUpdated` görünür. Hata `Calendar_UpdateFailed` ile sayfanın hata şeridine gider.

### Oluşturma

- "Yeni etkinlik" düğmesi etkinleşir; Ctrl+N takvim sayfasında aynı işi yapar.
- Gün ve hafta ızgarasında boş bir saate çift tıklamak o yarım saatte yeni etkinlik açar (gün içinde 00:00–23:30'a sıkıştırılır). Tüm gün satırına ve ay listesine çift tıklamak bir şey yapmaz (C#'taki gibi).
- Kaydedince gündem etkinliğin gününe gider, takvim yeniden okunur, durum satırında `Calendar_EventCreated` ya da `Calendar_MeetingCreated` görünür (yeniden okumadan sonra, sayı metninin yerine). Hata `Calendar_CreateFailed` ile gösterilir.

### Sürükleyerek taşıma ve bitiş değiştirme (`WeekGridView.cs`)

- Yalnız düzenlenebilen, saatli bloklar sürüklenir; tüm gün blokları yalnız seçilir.
- Basılı tutup 4 px'ten fazla kaydırınca sürükleme başlar; daha azı tıklamadır (seçer). Düzenlenemeyen blok sürüklenmez, bırakınca seçilir.
- Bloğun alt kenarındaki 6 px'lik şerit bitişi değiştirir; bu şerit yalnız etkinliğin bittiği günün bloğunda vardır (gece yarısını aşan etkinliğin ilk gün parçasında yok). Üzerine gelince imleç kuzey-güney ok olur; taşırken imleç dört yönlü oktur, yalnız sürükleme sürerken.
- Taşıma 15 dakikalık adımlarla ve günler arasında olur; blok sürüklenirken yeni yerinde gösterilir. Bitiş değiştirme 15 dakikalık adımlarla; etkinlik en az 15 dakika kalır ve bitiş bloğun gününün gece yarısını aşamaz (C# `ResizeMinutes`). Blok çizimde en az 20 px'tir.
- Takvimde bir yazma sürerken (`is_acting`) sürükleme başlamaz; blok yalnız seçilir (karar: tasarımcının).
- Bırakınca: yer ya da bitiş değişmediyse blok eski yerine döner. Toplantıda (`is_meeting`) önce sorulur (`Calendar_MoveMeetingTitle`/`Question` "{tarih saat}", `Calendar_ResizeMeetingTitle`/`Question` "{saat}"; birincil düğme "Güncellemeyi gönder"); vazgeçilirse blok eski yerine döner. Toplantı katılımcılara güncellemeyle taşınır.
- Sonra takvim yeniden okunur; başarıda durum satırında `Calendar_EventMoved` ("Etkinlik taşındı.") ya da `Calendar_EventResized` ("Etkinliğin süresi değiştirildi."); hatada `Calendar_MoveFailed`/`Calendar_ResizeFailed`.
- Sürükleme sürerken arka plan yenilemesi bekler (C# `IsBusy`); sürükleme biterken gelen değişiklik bir sonraki denetimde okunur. İşaretçi yakalaması kaybolursa (pencere odağı gider) sürükleme iptal olur ve blok eski yerine döner.
- Bu sırada 4a'nın "tek eylem" koruması geçerlidir: bir taşıma ya da kaydetme sürerken ikinci bir yazma başlamaz.

### Kısayollar

Ctrl+N (takvimde yeni etkinlik). Diyalogda Enter, Esc ve Tab sırası. 4a'nın kısayolları aynı kalır; diyalog açıkken F6 ve Ctrl+Z diyaloğun dışına geçmez.

### Demo

`--demo` takvimi yazılabilir olur: oluşturma, düzenleme (tekrar ve seri), taşıma, bitiş değiştirme ve uygunluk demo verisiyle çalışır. Demo uygunluğunda en az bir katılımcının meşgul blokları ve bir "Bilgi yok" satırı vardır.

## Kapsam dışı

- **Kişi kartı:** katılımcı etiketine ve uygunluk satırına tıklamak; kişi kartından "Toplantı" ile katılımcısı dolu diyalog. Aşama 5.
- **Anımsatıcı bildirimleri:** Aşama 7. Diyalogdaki anımsatıcı seçimi Exchange'e yazılır, bildirim gösterilmez.
- **İsteğe bağlı katılımcı alanı:** C# diyaloğunda yok; yazılmaz.
- **Klavyeyle taşıma:** C#'ta yok. Klavye kullanıcısı Düzenle diyaloğunu kullanır.
- **Mevcut serinin yineleme kalıbını değiştirmek:** C#'ta yok.

## Yaklaşımlar

1. **Sayfa içinde kipli diyalog; kurallar çekirdekte "etkinlik formu"nda** (seçilen). Formun durumu ve kuralları (yuvarlama, süre metni, birincil düğme adı, yineleme seçenek adları, denetim, `NewAppointment` kurma, `body_changed`/`attendees_changed`) `postaci-core`'da saf ve testli bir yapıdadır; arayüz yalnızca çizer ve olayları iletir. Uygunluk çizelgesinin ve sürüklemenin hesapları (yüzde konumlar, 15 dakikalık yakalama, sınırlar) da çekirdekte saf işlevlerdir. 4a'nın ızgarası ve diyalog düzeni yeniden kullanılır.
2. **Yazma penceresi gibi ayrı pencere.** Diyalog takvim sayfasının durumuna (seçili etkinlik, kapsam yanıtı, yeniden okuma) bağlı; ayrı pencere bu durumu pencereler arasında taşımayı gerektirir ve C#'ın kipli düzenine aykırı. Reddedildi.
3. **Uygunluğu `canvas` ile çizmek.** 4a'nın HTML ızgara kararıyla çelişir; palet, tema ve ekran okuyucu elle yapılır. Reddedildi.

Tarih kutuları için WebKitGTK'nin tarih seçicisi kullanılmaz (4a'daki gerekçeyle Buzul görünümüne uymaz): tarih kutusu yazılabilir bir alan ve açılır küçük ay takvimidir (4a'nın küçük ay bileşeni). Saat seçimi 15 dakikalık adımlı açılır listedir (C# `TimePicker MinuteIncrement=15`, 24 saat).

## Kısıtlar

- Üst belgenin ve önceki aşamaların Global Constraints'i geçerli: metinler resx'ten (diyalog, uygunluk ve takvim yazma anahtarları zaten `generated.rs`'te), renkler paletten (durum renkleri hazır), Exchange dışında ağ yok, günlüğe konu, adres ya da gövde yazılmaz, testler ağa çıkmaz.
- Uygunluk çizelgesi 07:00–20:00 çizer (C# kodu). Üst belgedeki "08–18" bu belgeyle düzeltilir.
- Saatler yerel saat dilimiyle girilir ve gösterilir; Exchange'e saat dilimiyle yazılır (Aşama 1'in `tz.rs`'i).
- Gerçek hesapta yazma yalnız bu denetim için oluşturulan etkinliklerle. Katılımcılı denemeler yalnız kullanıcının kendi adresiyle yapılır. Gerçek sunucu kontrol listesi oluşturulan her deneme etkinliğini sonunda siler.

## Planlayana kalanlar

- Etkinlik formunun Rust'taki durum yapısı ve `CalendarViewModel`'e eklenecek işlemlerin imzaları (`create`, `begin_edit` + kapsam, `update`, `move`, `resize`, `availability`, `find_names`, sürükleme sırasında yenilemeyi bekletme).
- Alıcı kutusunun (`compose/recipient_box.rs`) yazma penceresine bağlı olmaktan çıkarılıp katılımcılar için de kullanılması: öneri ve ad bulma kaynağının soyutlanması.
- Sürüklemenin WebKitGTK'de işaretçi olaylarıyla (`pointerdown`/`move`/`up`, yakalama) nasıl yazılacağı ve sınamada nasıl sürüleceği.
- Demo taşımasına yazma ve uygunluk eklemek; demo uygunluk verisinin ayrıntısı.
- Taşınacak testler: `CalendarEditingTests`'in düzenleme satırları, `CalendarSyncTests.Changes_wait_while_an_event_is_being_dragged`, `Moving_a_meeting_asks_with_send_update_on_the_button` ve `docs/core-eslesme.md`'de "Aşama 4b" yazan bütün satırlar (`CreateAsync`, `UpdateAsync`, `MoveAsync`, `ResizeAsync`, `EditRequested`, `IsBusy`, `GetAvailabilityAsync`, `SuggestAttendeesAsync`, `FindNameAsync`, `FindNamesAsync`). C#'ta testi olmayan diyalog kuralları (yuvarlama, denetim, anımsatıcı eşleme, tüm gün bitişi) çekirdekte yeni testlerle sabitlenir.
- Pencere sınamasına eklenecek satırlar (en az: yeni etkinlik oluşturup ızgarada görmek, Düzenle ile değiştirmek, seride kapsam sorusu, sürükleyip taşımak, toplantı taşırken soru, uygunluk çizelgesinin açılması) ve `docs/gelistirme.md`'deki "Aşama 4b gerçek sunucu denetimi" listesi.
