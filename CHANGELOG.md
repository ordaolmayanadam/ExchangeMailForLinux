# Değişiklikler

Her sürümde kullanıcının göreceği değişiklikler, en yenisi üstte. Sürüm sayfasındaki notlar buradan gelir (`packaging/release-notes.sh`).

## 1.6.0 (2027-01-02)

### Yeni

- **İleti listesinde gönderen öne çıkar:** gönderen konudan büyük ve kalınca yazılır, okunmuş iletide de. Okunmamış iletide gönderen ve konu bir kademe daha kalındır.
- **İki satır önizleme:** Ayarlar › Görünüm › "İleti önizlemesi" ile rahat görünümde iletinin bir ya da iki satırı görünür. Bir satır gelir.

### Düzeltmeler

- Büyük yazı boyutlarında ileti listesinin satır aralığı da büyür, "y", "ş" ve "İ" gibi harfler kesilmez.

## 1.5.0 (2026-12-28)

### Yeni

- **Bağlantıları etkisizleştir:** açıkken iletideki bir bağlantı tarayıcıda `noclick_` eklenmiş adresle açılır (`https://ornek.com.noclick_tr` gibi) ve sayfa yüklenmez. Gitmek istediğiniz adresse adres çubuğundan `noclick_` yazısını silin. Etkinlik açıklamalarında da geçerlidir. "Toplantıya katıl" düğmesi, yanıtlar ve iletme etkilenmez.
- Ayar kapalı gelir: Ayarlar › Posta › "Bağlantıları etkisizleştir".

## 1.4.0 (2026-12-28)

### Yeni

- **Kişi kartında günün şeridi:** kişinin bugün 08 ile 18 arasındaki dolu saatleri, durumunun altında bir şeritte görünür.
- **Kişi kartında son yazışmalar:** kişiden gelen son üç ileti kartta listelenir, tıklayınca ileti açılır. "Tümünü göster" o kişiden gelen iletileri bütün klasörlerde arar. Kişiler sayfasında da var.
- **Şirket dışından kişiler:** rehberde olmayan biri kişilerinizde kayıtlıysa kartında unvanı, şirketi ve telefonları görünür. Kayıtlı değilse "Kişilerime ekle" adı ve adresi dolu yeni kişi penceresini açar.

### Düzeltmeler

- **Zamanı geçmiş davetler:** biten bir toplantının davetinde "Bu saatte takviminiz boş" yerine "Bu toplantının zamanı geçti" yazar. Davet yine yanıtlanabilir.
- **Kişi kartı:** aynı kişinin kartı yeniden açılınca bir an eski içeriğiyle görünmez.
- **Bildirimden açılan ileti** listede görünmeyen bir yerdeyse liste oraya kayar.

## 1.3.1 (2026-12-25)

### Düzeltmeler

- **Süzgeç açıkken yeni posta:** Okunmamış, Ekli ya da Önemli seçiliyken gelen ve süzgece uyan posta listeye kendiliğinden düşer; "Tüm klasörler"de de. Önceki sürümlerde süzgeç kapatılıp açılana kadar görünmüyordu.
- **Kısayollar ileti metninde de çalışır:** iletinin metnine tıkladıktan sonra Ctrl+R, Ctrl+E, F6 ve ötekiler çalışmıyordu. Delete de artık orada açık iletiyi siler; Geri al her zamanki gibi çıkar.

## 1.3.0 (2026-12-24)

### Yeni

- **Komut paleti (Ctrl+K):** birkaç harfle istediğiniz işe gidin. Türkçe harfleri yazmanız gerekmez ("gonderilmis" de bulur).
  - **Komutlar:** yeni posta, etkinlik ya da kişi; açık iletiyi yanıtlamak, iletmek, silmek, yazdırmak.
  - **Klasörler:** adını yazıp açın ya da "taşı fatura" gibi yazıp seçili iletiyi oraya taşıyın.
  - **Kişiler:** rehberden bir ad ya da bir adres yazıp yeni posta başlatın.
  - **Ayarlar:** ayarın adını yazın, kartı açılsın.
  - Son satır yazdığınızı iletilerde arar.
- Palet, soldaki çubukta Ayarlar'ın üstündeki büyüteçten de açılır.

## 1.2.4 (2026-12-24)

### Yeni

- **Dosya sürükleyip bırakmak:** dosyalar yazma penceresinin her yerine bırakılıp eklenebilir. Önceki sürümlerde bırakılan dosya eklenmiyordu.
- **Ek alanı** yeni iletide de hep görünür.
- **Pencere boyutu:** ana pencere bırakıldığı boyutta, ekranı kaplıyorsa öyle açılır.

### Düzeltmeler

- Alıcı kutusunda kişinin adı yukarı kayık durmuyor.

## 1.2.3 (2026-12-24)

### Görünüm

- **Tek sol kenar:** okuma bölmesinde konu, avatar, ekler ve ileti aynı çizgiden başlar; takvim ayrıntısı ve Kişiler de öyle.
- **Ekler** tek satırlık kutularda; "Tümünü kaydet" son ekten sonra.
- **Ayraçlar:** konuşmada iletilerin arasındaki çizgiler daha silik.
- **Katılımcılar** yanıtlarına göre sıralı: düzenleyen, kabul, belirsiz, ret, yanıtsız. Yanıt vermeyenler iki kez yazılmıyor.

### Düzeltmeler

- Dar okuma bölmesinde sil, taşı ve "…" düğmeleri kaybolmuyor; yanıt düğmeleri yalnız simgeye iniyor.
- Kişiyi düzenle penceresinde Soyad kutusu taşmıyor.

## 1.2.2 (2026-12-23)

### Düzeltmeler

- Masaüstü açık, Postacı koyu temadayken ileti metni siyah kalmıyor.
- Konunun ortasına yazınca imleç sona kaçmıyor, hızlı yazınca harf kaybolmuyor.
- Ayarlar'daki renk seti kutusunda tek ok var.

### Görünüm

- Buzul renk setinin sağ alt köşesi yeşil yerine buz mavisi.
- Panel aracında tatiller ve özel günler, etkinliklerin arasında değil, tarihin altında küçük bir not.

## 1.2.1 (2026-12-23)

1.2.0 yayımlanmadı; içindekiler bu sürümde.

### Yeni

- **KDE Plasma 6 için panel aracı:** saat, sıradaki toplantı, ay takvimi ve günün etkinlikleri. Etkinliğe tıklayınca Postacı'da açılır. Ayarlar › Takvim › "Panelde göster" ile açılır, kapalı gelir. RPM ve deb'in içindedir; AppImage kullananlar için `.plasmoid` dosyası var.
- **Klasörü boşalt**, Gönderilmiş Öğeler'de ve kendi klasörlerinizde de var. İletiler Silinmiş Öğeler'e taşınır.

## 1.1.1 (2026-12-22)

### Düzeltmeler

- Bir ileti silinince ya da taşınınca klavye sıradaki iletiye geçiyor; Delete tıklamadan yeniden çalışıyor.
- Geri al çubuğunun altındaki boşluk yanlardakiyle eşit.

## 1.1.0 (2026-12-22)

### Yeni

- **Yerel yapay zekâ ajanları takvimi okuyabilir** (`postaci mcp`). Ayarlar › Takvim'den izin verilir, kapalı gelir. Yalnız okur; özel etkinliklerin yalnız saatini ve durumunu verir.

## 1.0.4 (2026-12-22)

### Yeni

- **Paketler:** Fedora 44 için RPM; Debian 12 ve 13 ile Ubuntu 24.04 için deb.

### Düzeltmeler

- Konumda yalnız toplantı sunucusunun adı yazsa da **Katıl** düğmesi çıkıyor.
- Anımsatıcıyı ertelemek ve kapatmak, Exchange'e etkinliğin güncel sürümüyle gönderiliyor.

## 1.0.3 (2026-12-22)

### Düzeltmeler

- Pencerenin gölgesini masaüstünün teması çiziyor; görev yöneticisi önizlemelerinde koyu kenar kalmıyor.
- Kişi kartı bilgileri gelince açılıyor, önceki kişiyi göstermiyor.
- Kaydırma çubukları daha kolay görünüyor.

## 1.0.2 (2026-12-22)

### Düzeltmeler

- Bazı iletiler iletilirken çıkan "ErrorInvalidAttachmentId" hatası.
- **Çıkış**'ı bekleten yazma penceresi arkada kalmıyor, öne geliyor.
- Üst üste gelen pencerelerin gölgesi var.

## 1.0.1 (2026-12-22)

### Düzeltmeler

- Yanlış yazılmış tarihte Enter, etkinliği eski tarihle kaydetmiyor.
- Takvimde yarıda kesilen sürükleme etkinliği eski yerine döndürüyor.
- Oturumu kapatmak, yeniden başlatmak ve Çıkış, gönderilmekte olan iletiyi bekliyor.
- Anahtarlık parolayı silemezse uygulama bunu söylüyor.
- Ayarlar'daki toplantı adresleri sayfadan çıkınca da kaydediliyor.

## 1.0.0 (2026-12-21)

İlk sürüm: posta, yazma, takvim, kişiler ve ayarlar; masaüstü bildirimleri, anımsatıcılar, tepsi simgesi ve okunmamış sayısı. Fedora için RPM, öteki dağıtımlar için AppImage.
