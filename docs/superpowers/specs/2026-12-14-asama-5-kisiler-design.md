# Aşama 5: Kişiler — tasarım

Durum: kapsam onaylandı, tek aşama (14 Aralık 2026). Üst belge: [2026-12-10-postaci-linux-design.md](2026-12-10-postaci-linux-design.md), bölüm 7.3 (kişi kartı), 7.6 (Kişiler), 9 (Aşama 5). Önceki aşama: [2026-12-14-asama-4b-takvim-yazma-design.md](2026-12-14-asama-4b-takvim-yazma-design.md). C# kaynağı: `ExchangeMail`, `deneme/duzen` dalı, `96d1e71`.

## Amaç

Posta ve takvimden sonra üçüncü ana bölüm. Bu aşamadan sonra Windows'ta kişilerle yapılıp Linux'ta yapılamayan iş kalmaz: kendi kişilerini görmek, aramak, eklemek, düzenlemek, silmek (geri alarak); şirket rehberinde aramak ve rehberden kişilerine eklemek; bir adın arkasındaki kişiyi (unvan, bugünkü durum, otomatik yanıt, kuruluştaki yeri) görmek ve oradan e-posta, dosya ya da toplantı göndermek.

Ağ tarafı hazır: `find_contacts`, `search_directory`, `create_contact`, `update_contact`, `get_directory_person`, `get_automatic_reply`, `expand_distribution_list`, `move_items_to`, `get_availability` ve rehber fotoğrafları (`DirectoryPhotos`) önceki aşamalarda yazıldı ve testli (`postaci-ews/src/ops/contacts.rs`, `core/session.rs`). Aşama 5'te yeni EWS işlemi yazılmaz; iş çekirdekte (`postaci-core`), demoda ve arayüzdedir.

## Kapsam

### Kişi kartı (`PersonCard.cs`, `PersonCardViewModel.cs`)

Bir ada tıklayınca adın altında, sola hizalı açılan 440 px kart (C#'ta `Flyout`, `BottomEdgeAlignedLeft`). Sayfanın üstünde süzülür; dışına tıklamak ya da Esc kapatır, odak tıklanan ada döner. Pencerenin altına sığmazsa yukarı açılır; içi uzunsa kendi içinde kayar.

- **Açıldığı yerler:**
  1. Okuma bölmesinde gönderen adı ve gönderen fotoğrafı; Kime ve Bilgi satırlarındaki her ad (her ad ayrı bir bağlantı, "; " ile ayrılmış). Uzun listede ilk adlar ve "ve {n} kişi daha" (`Mail_MoreRecipients`); ona tıklamak kalanları açar (`mail_format::shown_recipients`, zaten var).
  2. Yazma penceresindeki alıcı etiketleri (Kime, Bilgi, Gizli).
  3. Etkinlik diyaloğundaki katılımcı etiketleri.
  4. Kişiler sayfasında ayrıntının içine gömülü (aşağıda).
- **Sırası ve parçaları** (gömülü değilken):
  1. 56 px fotoğraf (rehber fotoğrafı; yoksa baş harfler, renk adresten), ad, unvan, "departman · şirket" (`ContactText.Organization`).
  2. Bugünkü durum: takvim simgesinin yanında, toplantı katılım hapları renginde bir hap. Metin bugünün meşgul bilgisinden: şimdi meşgul ya da dışarıdaysa "…, {saat}'e kadar" (art arda bloklar tek uzanım sayılır); değilse bugünkü bir sonraki toplantı ya da yokluk; Belirsiz meşgul sayılır, başka yerde çalışma müsait. Renk şimdi ne yaptığından: dışarıda gri, belirsiz blok sarı, diğer blok kırmızı, şimdi boşsa yeşil (sonra toplantı olsa da). Yüklenirken yeri soluk bir çubukla tutulur.
  3. Adres ve hemen yanında kopyala düğmesi (iki saniye onay işaretine döner, ipucu "Kopyalandı"); ofis; iş ve cep telefonları (`tel:` bağlantısı; masaüstünün açtığı uygulama).
  4. Düğmeler: E-posta gönder, Dosya gönder, Toplantı ayarla. Üçü bir satıra sığar; büyük yazıda ikinci satıra kayar. Düğmeler yalnız okuma bölmesinden açılan kartta vardır; yazma penceresinden ve etkinlik diyaloğundan açılan kartta düğme yoktur (C#'ta orada `compose`, `sendFile`, `schedule` verilmez).
  5. Otomatik yanıt şeridi: başlık (bitişi biliniyorsa "{tarih}'e kadar otomatik yanıt" türü), yanıtın düz metni (Exchange'in verdiği HTML düz metne çevrilir). Kullanıcının kendi adresiyle MailTips'ten okunur.
  6. Kuruluş: en üstteki yöneticiden aşağı, her basamak bir girinti daha, en altta kişinin kendisi; sonra doğrudan bağlı çalışanlar. Zincir yüklenirken yeri tutulur (yalnız yöneticisi olan kişide) ve bütün olarak gelir. Zincir en çok sabit bir basamak sayısında durur, rehber döngü yapıyorsa da durur (C# testleri). Bağlı çalışanlar zincirden sonra gelir.
  7. Dağıtım listesinde gün ve kuruluş yerine üyeler (`Person_Members`; sunucunun verdiğinden fazlası `Person_MoreMembers`); yüklenirken soluk ad satırları. Rehber okuması başarısızsa `Person_LoadFailed`. İç içe liste kendi üyelerini kendi kartında gösterir.
  8. Rehberde olmayan adreste "Bu adres şirket rehberinde yok." (`Person_NotInDirectory`). Kuruluş dışında başka bir şey eklenmez.
- **Adlar:** zincirdeki, bağlı çalışanlardaki ve üyelerdeki her ad 20 px baş harf (ya da grup resmi) ve adla bir bağlantıdır; tıklamak o kişinin kartını aynı kartın yerinde açar. Kartın parçaları ayrı ayrı dolar; gelen parça yerinde belirir, alttakiler itilmez (yerleri tutulur).
- **Düğmelerin işi:**
  - E-posta gönder: kişiye yeni ileti (`NewMailTo`; Kime dolu yazma penceresi).
  - Dosya gönder: dosya seçici (birden çok dosya), sonra kişiye bu eklerle yeni ileti. Okunamayan dosya `Compose_AttachFailed` ile posta sayfasının hata şeridine yazılır, okunanlarla ileti yine açılır; hiçbiri okunamazsa ileti açılmaz.
  - Toplantı ayarla: 4b'nin etkinlik diyaloğu, başlangıç şimdi (yarım saate yuvarlanır), kişi katılımcı olarak dolu. Hangi sayfada açılırsa açılsın diyalog o sayfanın üstünde açılır; kaydedince etkinlik oluşturulur. Kayıt başarısızsa diyalog 4b'deki gibi açık kalır ve hata kendi hata şeridinde görünür; girilenler kaybolmaz (karar: tasarımcının; C# diyaloğu kapatıp hatayı ayrı bir bilgi diyaloğunda gösteriyordu, 4b diyaloğu ise açık kalıyor).
  - Kart, bir düğmeye basınca kapanır.
- **Kendi kaydın:** C# `GetAccountPersonAsync` klasör bölmesinin üstündeki ad ve fotoğraf içindir; Rust'ta bunlar `load_account_name` ve `DirectoryPhotos` ile zaten gösteriliyor, bu aşamada değişmez. Hesap satırına tıklamak kart açmaz (C#'ta da açmaz).

### Kişiler sayfası (`ContactsPage.xaml`, `ContactsViewModel.cs`)

Sol çubuktaki Kişiler düğmesi etkinleşir; Ctrl+3 açar. Sayfa ilk açılışta yüklenir, sayfalar arasında gidip gelince durumunu korur (C# `NavigationCacheMode="Required"`).

- **Sütunlar:** liste 400 px (320–900, sürükleyerek değişir, `contacts_list_pane_width` ile hatırlanır), pencere zemininde; ayrıntı kalan alanda, sol üst köşesi yuvarlak kart katmanı (posta ve takvimdeki gibi).
- **Liste, yukarıdan aşağı:**
  1. "Yeni kişi" vurgulu düğme (sol üstte, sayfa başlığı yok; ipucu `Contacts_NewTooltip`; Ctrl+N), yanında yüklenirken küçük halka.
  2. [Kişilerim | Şirket rehberi] iki parçalı seçim (oturum açma sayfasındaki gibi). Değiştirmek seçimi kaldırır ve listeyi yeniden yükler.
  3. Arama kutusu: ipucu Kişilerimde `Contacts_SearchMinePlaceholder`, rehberde `Contacts_SearchDirectoryPlaceholder` ("Ad, soyad ya da e-posta"). Rehberdeyken altında `Contacts_DirectorySearchHint`.
     - Kişilerim: Enter'la arar (sunucuda, `find_contacts` sorgusu); yazarken aramaz.
     - Rehber: yazmak 400 ms durunca, en az 3 harfle arar; Enter hemen ve daha az harfle de arar. Kutu boşalınca liste boşalır, seçim kalkar, sayı satırı silinir. Daha eski ve geç gelen bir arama yenisinin üstüne yazmaz.
  4. Hata şeridi (kapatılabilir): `Contacts_LoadFailed`, `Contacts_DeleteFailed`, `Contacts_SaveFailed`, `Contacts_UpdateFailed`.
  5. Liste:
     - Kişilerimde, arama yokken, adın ilk harfine göre başlıklar (büyük harf; harfle başlamayanlar "#"); başlık vurgu renginde küçük yarı kalın harf, çizgisiz. Arama sonuçları ve rehber başlıksız tek grup. Gruplar kültürün sırasıyla, grup içi sunucunun sırasıyla.
     - Satır: 32 px avatar (rehber fotoğrafı, yoksa baş harfler; dağıtım listesinde grup resmi), ad (yoksa adres, o da yoksa `Contacts_Unnamed`), ikinci satır (Kişilerimde unvan ve şirket; rehberde unvan ve departman; ikisi de yoksa adres). İkisi de sığmazsa üç nokta. Ekran okuyucu adı ad ve ikinci satırdır.
     - Boşken soluk simge ve metin: rehberde arama yokken `Contacts_DirectoryHint`, aksi halde `Contacts_NoneFound`.
     - Kişilerimde sayfa boyutu kadar okunur; devamı varsa listenin dibinde "Daha fazla yükle" (`Common_LoadMore`).
  6. Altta: silmeden sonra geri al çubuğu (posta listesindeki gibi; Ctrl+Z da); ince çizgiyle ayrılmış sayı satırı: Kişilerimde toplam "{n} kişi" (`Contacts_Count`), rehberde "{n} sonuç" (`Common_ResultCount`), 100 ve üstünde `Contacts_First100`; metin yokken satır yok. Rehbere geçince Kişilerim'in sayısı kalmaz (C# testi `The_directory_tab_does_not_keep_the_contact_count`).
- **Ayrıntı:**
  - Seçim yokken ortada soluk simge ve `Contacts_SelectContact`.
  - Araç çubuğu (seçim varken; tek satır, taşma menüsü yok): E-posta (`Contacts_SendEmailShort`), Dosya gönder (`Person_SendFile`), Toplantı (`Contacts_Meeting`) — üçü yalnız adresi olan kişide etkin; rehberde ve adresi varken "Kişilerime ekle" (`Contacts_AddToMine`); Kişilerimde bir ayırıcıdan sonra Düzenle ve Sil.
  - Kart (en çok 640 px içerik, sola hizalı, kayar): 72 px fotoğraf, ad, unvan, "departman · şirket" (boş satırlar gizli, hepsi sarar). Sonra iletişim: adres ve yanında kopyala; iş telefonu ve cep telefonu `tel:` bağlantısı, yanlarında `Contacts_BusinessShort`/`Contacts_MobileShort`.
  - Kartın altında, kişinin adresi rehberde varsa, gömülü kişi kartı: bugünkü durum, otomatik yanıt, kuruluş ve bağlı çalışanlar ya da üyeler (fotoğraf, ad, iletişim ve düğmeler sayfanın kendisinde olduğu için gömülü kartta yok; parçalar arası 16 px). Orada bir ada tıklamak o kişiyi bu sayfada gösterir: Kişilerimde listede varsa seçilir; yoksa rehbere geçilir, arama kutusuna adres yazılır, aranır ve o kişi seçilir (C# `ShowPersonAsync`).
- **İşler:**
  - E-posta, Dosya gönder, Toplantı: kişi kartındaki düğmelerle aynı.
  - Kişilerime ekle: rehber kaydını kişisel Kişiler klasörüne kopyalar (ad ilk boşluktan ad ve soyada bölünür; adres, şirket, unvan, departman, telefonlar). Liste yeniden yüklenmez (rehberde kalınır); sayı satırında `Contacts_AddedFormat` "{ad} kişilerinize eklendi."
  - Düzenle: kişi diyaloğu düzenleme kipinde. Kaydedince liste yeniden yüklenir, aynı kişi seçili kalır, sayı satırında `Contacts_Updated`.
  - Sil: soru sormaz; kişi Silinmiş Öğeler'e taşınır, listeden çıkar, seçim kalkar; geri al çubuğu `Mail_UndoDeleted` "{ad} silindi". Geri al kişiyi Kişiler klasörüne geri taşır; Kişilerimdeysek liste yeniden yüklenir ve kişi seçili gelir.
  - Yeni kişi: kişi diyaloğu. Kaydedince Kişilerimdeysek liste yeniden yüklenir.
- **Klavye:** F6 ve Shift+F6 liste ile ayrıntı arasında (posta sayfasındaki gibi); listede ok tuşları; Ctrl+N yeni kişi; Ctrl+Z geri al. Kişiler sayfasında Ctrl+E yok (C#'ta da yok).

### Kişi diyaloğu (`ContactDialog.xaml`, `.xaml.cs`)

Kişiler sayfasının içinde kipli diyalog (`role="dialog"`, `aria-modal`), 460 px. Başlık "Yeni kişi" (`Contacts_New` başlığı) ya da "Kişiyi düzenle" (`Contacts_Edit`).

1. 48 px baş harf önizlemesi (harfler addan, renk adresten; ad yoksa adresten), Ad, Soyad.
2. E-posta, İş telefonu, Cep telefonu.
3. Şirket, Unvan, Departman.

- Gruplar arası boşluk alan arasının iki katı. Açılınca odak Ad'da.
- Önizleme ve Kaydet yazdıkça güncellenir; Kaydet ad ya da soyad girilene kadar devre dışı (C#: uyarı alta düşmesin diye). Ad yazılınca "ad gerekli" uyarısı açıksa kapanır.
- Kaydederken denetim: ad ve soyad boş → `Contacts_NameRequired`; e-posta dolu ama tek geçerli adres değil → `Common_InvalidEmail`. Hata diyaloğun hata şeridinde, diyalog açık kalır.
- Düzenlemede doldurma: ad ve soyad; ikisi de boşsa (başka yerde yalnız görünen adla oluşturulmuş kişi) görünen ad ilk boşluktan bölünür.
- Kaydet sunucuya yazarken diyalog açık kalır (Kaydet, İptal ve Esc kilitli, 4b'deki gibi); başarısızlıkta hata diyaloğun şeridinde de gösterilir.
- Kaydet ve İptal; Enter Kaydet, Esc İptal. Perdeye tıklamak kapatmaz.

### Kısayollar

Ctrl+3 (Kişiler), Kişiler sayfasında Ctrl+N, F6/Shift+F6, Ctrl+Z, Esc (kartı ya da diyaloğu kapatır). Mevcut kısayollar aynı kalır; kart ya da diyalog açıkken sayfa kısayolları dışarı geçmez.

### Demo

`--demo` kişileri dolu gelir, C# demosundaki gibi: kullanıcı dışındaki demo çalışanları ve iki kuruluş dışı kişi (Kemal Aksoy / Ethan Reed, Nazlı Erdem / Grace Collins), ada göre sıralı; harf başlıkları bunlarla görünür. Sayfa boyutu 100 olduğundan demoda "Daha fazla yükle" çıkmaz; o, çekirdekte sahte sunucuyla sınanır. Rehber araması demo kişilerinden ve demo şirket rehberinden sonuç döner; rehber kayıtlarında unvan, departman, ofis, telefon, yönetici zinciri (en az üç basamak) ve bağlı çalışanlar vardır; bir kişinin otomatik yanıtı açıktır; bir dağıtım listesinin üyeleri vardır; bugünkü durum demo takviminden gelir. Ekleme, düzenleme, silme ve geri alma demoda çalışır. Demo dışı bir adres "rehberde yok" kartını gösterir.

## Kapsam dışı

- **Kişi gruplarını (kişisel dağıtım listeleri) düzenlemek, kişi fotoğrafı yüklemek, birden çok adres ya da ev adresi:** C#'ta yok.
- **Kişileri içe/dışa aktarmak (vCard):** C#'ta yok.
- **Hesap satırına tıklayınca kendi kartın:** C#'ta yok.
- **Bildirimler, anımsatıcılar:** Aşama 7.

## Yaklaşımlar

1. **Kart sayfanın üstünde tek bir süzülen katman; kurallar çekirdekte** (seçilen). Kişi kartının durumu ve kuralları (zincir yürüyüşü ve döngü durdurma, bugünkü durum metni ve rengi, otomatik yanıt başlığı ve düz metni, üyeler) `postaci-core`'da `PersonCardViewModel` karşılığı bir yapıdadır; Kişiler sayfasının (gruplama, harf, ikinci satır, yazarken arama ve bekleme, sayfa yükleme, silme ve geri alma, ekleme, `show_person`) durumu da öyle. Arayüz kartı kabuk düzeyinde tek bir katman olarak çizer; hangi sayfadan açılırsa açılsın aynı bileşen, tıklanan öğenin ekrandaki konumuna göre yerleşir. "Toplantı ayarla" için 4b'nin etkinlik diyaloğu da kabuk düzeyinde açılabilir hale gelir. Kişi diyaloğu 4b'deki gibi sayfa içinde kipli diyalogdur.
2. **Kartı ayrı bir işletim sistemi açılır penceresi olarak açmak.** Wayland'de açılır pencerenin konumu uygulamanın elinde değil; tema, palet ve odak dönüşü ayrıca taşınmalı. Reddedildi.
3. **Kartı okuma bölmesinin içinde açılan bir bölüm olarak çizmek.** Yazma penceresi ve etkinlik diyaloğunda yeri yok; C#'ın açılır kartından ayrılır. Reddedildi.

## Kısıtlar

- Üst belgenin ve önceki aşamaların Global Constraints'i geçerli: metinler resx'ten (kişi ve kart anahtarları `generated.rs`'te; eksik olan varsa C# resx'ten eklenir), renkler paletten (durum hapları ve avatar renkleri hazır), Exchange dışında ağ yok, günlüğe ad, adres ya da gövde yazılmaz, testler ağa çıkmaz.
- Fotoğraflar yalnız kullanıcının Exchange'inden (`DirectoryPhotos`, adres başına bir kez); internetten hiçbir şey yüklenmez.
- `tel:` ve dosya seçici masaüstünün olanaklarıyla (`xdg-open`, mevcut `rfd` seçici); yeni crate gerekmez.
- Gerçek hesapta yazma yalnız bu denetim için oluşturulan kişilerle; sonunda silinir. Rehberden "Kişilerime ekle" denemesi kullanıcının kendi kaydıyla yapılır ve eklenen kişi silinir.

## Planlayana kalanlar

- `ContactsViewModel` ve `PersonCardViewModel` karşılıklarının Rust'taki durum yapıları ve imzaları; `MainViewModel::new_mail_to` (eklerle) ve kabuk düzeyinde "toplantı ayarla" için takvim görünüm modelinin hangi sayfadan erişileceği.
- Kartın yerleşimi: tıklanan öğenin konumunu almak (JS `getBoundingClientRect`), pencere kenarında çevirme, dışına tıklama ve Esc ile kapatma, odak dönüşü; yazma penceresi ayrı bir pencere olduğu için kartın orada o pencerenin kendi katmanında açılması.
- Okuma bölmesinde alıcı satırlarının ad başına bağlantıya çevrilmesi ve "ve {n} kişi daha".
- Demo taşımasına kişi verisi, rehber araması, rehber kaydı (yönetici ve bağlı çalışanlar), MailTips otomatik yanıtı, dağıtım listesi açma, kişi yazma ve taşıma; demo kişi ve rehber verisinin ayrıntısı.
- Taşınacak testler: `docs/core-eslesme.md`'de "Aşama 5" yazan bütün satırlar (`ContactActionsTests`, `ContactsListTests`, `ContactsPersonTests`, `PersonCardTests`, `PersonAndForwardTests`'in kart satırları, `CalendarContactsTests`'in kişi satırları, `Deleting_a_contact_asks_nothing_and_undo_brings_it_back_selected`). C#'ta testi olmayan kurallar (harf başlığı, ikinci satır, diyalog denetimi, ad bölme) çekirdekte yeni testlerle sabitlenir.
- Pencere sınamasına eklenecek satırlar (en az: Ctrl+3 ile sayfa, harf başlıkları, rehberde yazarken arama, kişi ekleyip düzenleyip silip geri almak, okuma bölmesinde ada tıklayınca kart, kartta zincirdeki ada tıklayınca o kişinin kartı, kartın Esc ile kapanması ve odak dönüşü, "Toplantı ayarla" ile dolu etkinlik diyaloğu), önizleme sayfaları (Kişiler açık/koyu, kişi diyaloğu, kart) ve `docs/gelistirme.md`'deki "Aşama 5 gerçek sunucu denetimi" listesi.
