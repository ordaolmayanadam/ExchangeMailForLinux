# Kişi kartı ve geçmiş davetler (1.4.0): tasarım

2026-12-28'de konuşuldu ve onaylandı. Karşılığı Windows sürümünün 0.9.2'sinde var (`4c34cea`, `50eb377`); metinler oradan gelir.

## Amaç

Kart, kişiye yazmadan önce sorulan iki soruyu yanıtlasın: bugün ne zaman uygun, en son ne yazdı. Zamanı geçmiş bir davet de
takvimin o saatte boş olduğunu söylemesin.

## Kartta

- **Günün şeridi:** durum hapının altında bugünün 08–18 arası; dolu saatler takvimdeki renkleriyle, şimdiki zaman bir çizgiyle.
  Durum için zaten okunan müsaitlik kullanılır, sunucuya yeni istek gitmez. Saat 18'i geçince görünmez. Bütün kartlarda vardır.
- **Son yazışmalar:** kişiden gelen son üç ileti (Gelen Kutusu ve açık klasör), o an okunan ileti dışında; altında "Tümünü göster".
  - Kart bunları beklemeden açılır, yerlerini silik çizgiler tutar.
  - Tıklanan ileti listede seçilir; listede değilse bütün klasörlerde kişinin iletileri aranır ve ileti orada seçilir.
  - "Tümünü göster" bütün klasörlerde arar ama kayıtlı arama kapsamı değişmez; arama bitince eski kapsama dönülür.
  - Posta sayfasının ve Kişiler sayfasının kartında vardır; yazma penceresinde ve etkinlik penceresinde yoktur.
- **Şirket dışından kişiler:** rehberde olmayan adres kişilerde aranır. Varsa unvanı, şirketi ve telefonları görünür, "Kişilerinizde
  kayıtlı." yazar; yoksa "Kişilerime ekle" adı ve adresi dolu yeni kişi penceresini açar.

## Geçmiş davet

Biten toplantının davetinde ve yanıtlanmamış etkinliğin ayrıntısında "Bu toplantının zamanı geçti" yazar, nokta gridir, "Kabul et"
öne çıkmaz. Yanıt yine verilebilir. Yinelenen toplantının davetinde bu yazmaz: davet yalnız ilk toplantının zamanını taşır.

## Yollar

- **Yalnız gelen iletiler (seçilen):** Windows'la aynı; klasör başına bir arama.
- **Gönderilenler de:** yazışmanın iki yanı görünürdü, ama `to:` araması gruplara gidenleri de getirir ve bir istek daha ister.
- **Yerel kayıttan okumak:** istek gerekmezdi, ama yalnız açılmış klasörleri bilir.

## Kapsam dışı

Kişiye gönderilen iletiler, başka günlerin müsaitliği, karttan yanıt yazmak.
