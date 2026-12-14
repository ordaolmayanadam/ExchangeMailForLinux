# Aşama 3: Yazma penceresi — kısa tasarım

Durum: onaylandı (13 Aralık 2026). Üst belge: [2026-12-10-postaci-linux-design.md](2026-12-10-postaci-linux-design.md), bölüm 5.3, 5.4, 7.4, 7.8, 9 (Aşama 3).

## Amaç

Postacı Linux'ta yalnızca okunan değil, kullanılan bir posta uygulaması olsun: yeni ileti, Yanıtla, Tümünü yanıtla, İlet ve "Taslağı düzenle" Windows'taki yazma penceresiyle aynı işlevlerle çalışır.

## Kapsam

- **Pencere:** ayrı pencere, 920×760, başlığı konu, başlık çubuğunu uygulama çizer (ana pencereyle aynı kural).
- **Araç çubuğu:** Gönder (vurgu, Ctrl+Enter), ayırıcı, Dosya ekle, Taslak kaydet (Ctrl+S), Yüksek önem; sağda "Taslak kaydedildi · 17:52".
- **Alıcılar:** Kime, Bilgi, Gizli kutularında kişi etiketleri.
  - Etikette baş harf ya da kuruluş dışında küre simgesi; ✕ ve Backspace ile silinir.
  - Dizinden otomatik tamamlama (`ResolveNames`); `;` ya da Enter adresi etikete çevirir.
  - "Bilgi · Gizli" Kime satırının sağında.
  - MailTips uyarısı olan alıcının etiketi uyarı renginde; "Alıcılar hakkında" şeridi göndermeyi engellemez.
- **Düzenleyici:** araç çubuğunda kalın, italik, altı çizili, renk, boyut, madde işaretli ve numaralı liste, bağlantı, resim, ifade, biçimlendirmeyi temizle.
  - Yapıştırılan ve eklenen resimler gövdeye gömülür (`data:` → kaydederken `cid:`); 10 MB üstü dosya olarak eklenir.
- **Yanıt ve iletme:** özgün ileti, pencere açılırken oluşturulan taslaktan düzenleyiciye yüklenir. "Özgün ileti gönderilince eklenecek" satırı Windows'taki koşullarla.
- **Ekler:** ek alanı yalnız ek varken; başlık ("2 ek · 1,1 MB"), 220 px kartlar, "Taslaktan kaldır"; dosya sürükleyip bırakma ve "Eklemek için bırakın" katmanı.
- **Ek hatırlatması:** metin bir eke değinip ek yoksa göndermeden önce sorulur.
- **İmza:** tercihlerdeki imza (`signature_html`) yeni iletiye kendiliğinden eklenir.
- **Kapatma:** kaydedilmemiş değişiklikle kapatırken uyarı; gönderilmeden kapatılan pencerenin kendiliğinden oluşan taslağı silinir.
- **Gönderme akışı:** Windows'takiyle aynı ve `postaci-ews`'te hazır: `GetItem` → `CreateItem(SaveOnly)` + `ReplyToItem`/`ForwardItem` → `UpdateItem` → `CreateAttachment`/`DeleteAttachment` → `SendItem`; eksiz yeni ileti tek `CreateItem(SendAndSaveCopy)`.
- **Posta sayfası:** Aşama 2'de devre dışı duran Yeni posta, Yanıtla, Tümünü yanıtla, İlet, Taslağı düzenle düğmeleri ve kısayolları (Ctrl+N, Ctrl+R, Ctrl+Shift+R, Ctrl+F) yazma penceresini açar.
- **Demo:** demo posta kutusu gönderilen iletiyi Gönderilmiş Öğeler'e koyar, taslakları tutar; demo tercihlerinde örnek bir imza vardır.

## Kapsam dışı

- **Kişi kartı:** alıcı etiketine tıklamak kişi kartını Aşama 5'te açar; bu aşamada bir şey yapmaz.
- **İmza düzenleyicisi:** Aşama 6'daki Ayarlar sayfasında. Bu aşamada imza yalnızca okunur.
- **Yazdırma:** Aşama 2 planında "Aşama 3" diye bırakılmıştı (ayrı pencere ister). İkinci pencere altyapısı bu aşamada gelir; yazdırmanın kendisi plan sırasında kapsama alınır ya da açıkça ertelenir.

## Yaklaşımlar

1. **Düzenleyici uygulamanın kendi sayfasında, `contenteditable` bir `div`'de, HTML önce temizlenerek.** Basit, araç çubuğu doğrudan çalışır. Ama yanıtta alıntılanan özgün ileti yabancı HTML'dir; temizleyicideki her açık (bir `on*` özniteliği, bir `<svg>` yolu) uygulamanın kendi sayfasında kod çalıştırır. Reddedildi.
2. **Düzenleyici ayrı bir çerçevede: `sandbox="allow-same-origin"` (betik izni yok), çerçevenin kendi CSP'si betik ve uzak içerik yasaklar; araç çubuğu ve kısayollar üst sayfadan çerçevenin belgesine komut verir.** Çerçevedeki hiçbir kod çalışmaz, okuma bölmesindeki güvenlik kuralları korunur, üst sayfa düzenleyiciyi tam yönetir. Seçilmişti; uygulamada WebKitGTK betiksiz bir belgede üst sayfanın eklediği dinleyicileri de çalıştırmadığı için (yazma, yapıştırma, kısayollar duyulmuyor) 2b'ye geçildi.
   - **2b (uygulanan):** aynı ayrı çerçeve, ama `sandbox="allow-scripts"` (köken opak, üst sayfaya erişemez) ve CSP'de `script-src 'nonce-…'`: çerçevede yalnız düzenleyicinin kendi betiği çalışır, metindeki `<script>`, `on*`, `javascript:` yine ölüdür. Komut ve olaylar `postMessage` ile. Düzenleyiciye giren her HTML'den `meta`, `base`, `link`, çerçeve ve eklentiler atılır (innerHTML ile eklenen `<meta refresh>` bile çerçeveyi gezdiriyor).
3. **Ayrı pencere yerine ana pencerede kaplama.** Daha az altyapı, ama tasarım belgesi ayrı pencere istiyor ve Windows'taki gibi birden çok yazma penceresi açılabilmeli. Reddedildi.

## Kısıtlar

- Üst belgenin ve Aşama 2 planının Global Constraints'i geçerli: metinler resx'ten, renkler paletten, Exchange dışında ağ yok, günlüğe adres/konu/gövde yazılmaz, testler ağa çıkmaz.
- Gerçek hesapta yazma yalnızca kendine gönderilen iletilerle ve deneme için oluşturulan taslaklarla.

## Planlayana kalanlar

- `ComposeViewModel`'in Rust'taki durum yapısı ve olayları, ikinci pencerenin Dioxus'ta nasıl açılacağı (`window().new_window`), düzenleyici çerçevesiyle üst sayfa arasındaki komut ve içerik alışverişi.
- Windows'taki yazma testlerinin (`ComposeWindowStateTests`, `MailTipsTests`, `RecipientTokenTests`, `AttachmentReminderTests`, `PersonAndForwardTests`) taşınması.
