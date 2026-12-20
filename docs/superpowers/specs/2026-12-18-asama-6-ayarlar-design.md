# Aşama 6: Ayarlar — tasarım

Durum: kapsam onaylandı, tek aşama (18 Aralık 2026). Üst belge: [2026-12-10-postaci-linux-design.md](2026-12-10-postaci-linux-design.md), bölüm 6.2 (saydamlık), 6.3 (renk seti), 7.7 (Ayarlar), 7.8 (kısayollar), 9 (Aşama 6), 11.6 (Yüksek karşıtlık). Önceki aşama: [2026-12-14-asama-5-kisiler-design.md](2026-12-14-asama-5-kisiler-design.md). C# kaynağı: `postaci` deposu (`ExchangeMail`), `96d1e71`. Sonrasındaki altı commit Ayarlar'da yalnız WinUI'ye özgü `FallbackValue` değişikliği içerir; taşınacak bir şey yok.

## Amaç

Kişilerden sonra dördüncü ana sayfa. Bu aşamadan sonra Windows'taki Ayarlar sayfasında olup Linux'ta olmayan kart kalmaz. Otomatik yanıtlar düzenlenir, renk takımları seçilir, düzenlenir, içe ve dışa aktarılır. Linux'a özgü iki seçenek de buradadır: saydam paneller ve pencere başlığı.

Ağ tarafı hazır: `get_auto_reply` ve `set_auto_reply` Aşama 1'de yazıldı. `core/auto_reply.rs` şerit ve "Kapat" için onları kullanıyor. Demo taşıyıcısı `GetUserOofSettings` ve `SetUserOofSettings` işlemlerini yanıtlıyor. Yeni EWS işlemi yazılmaz.

Tercihlerin çoğu (`UserPreferences`) zaten var ve kullanılıyor: okuma yazı tipi ile yakınlaştırma `mail/body.rs`'te, yazma yazı tipi `compose/editor.rs`'te, yoğunluklar listelerde, imza yeni iletide. Bu aşama onları düzenleyen sayfayı ve henüz uygulanmayanları getirir:

- renk takımı tercihi (pencereler şimdilik hep `default_palette()` ile çiziliyor),
- arayüz yazı boyutu,
- saydamlık.

## Kapsam

### Sayfa (`SettingsPage.xaml`, `SettingsPage.Sections.cs`)

Sol çubuktaki Ayarlar düğmesi etkinleşir. Sayfa sayfalar arasında gidip gelince durumunu korur (C# `NavigationCacheMode="Required"`). Yerleşim mockup'taki gibidir (`mockups/posta-buzul.html`, `#pg-set`).

- **Sol sütun (230 px, pencere zemininde):**
  - "Ayarlar" başlığı (`Nav_Settings`).
  - "Ayar ara" kutusu.
  - Bölüm listesi, her satırda simge ve ad: Posta, Takvim, Otomatik yanıtlar (listede kısa adı `Settings_AutoRepliesShort`, bölüm başlığında uzun adı `Settings_AutoReplies`), Görünüm, Yazı tipleri, Uygulama, Hesap, Hakkında.
  - İlk açılışta Posta seçilidir. Seçim yalnız zeminle gösterilir, seçili adın yazısı kalındır.
- **Sağ (kart katmanı, sol üst köşesi yuvarlak):**
  - Seçili bölümün başlığı.
  - Altında kayan kartlar. En çok 1000 px genişlikte ve sola hizalıdır; başlık da kartlarla aynı hizadadır.
  - Bölüm değişince içerik en üste kayar. Ekran okuyucu yeni başlığı duyar (`aria-live="polite"`).
  - Kartların arası 4 px. Grup başlıklarının üstü 24 px, altı 4 px; bölümün ilk grup başlığının üstü 8 px.
- **Kart türleri:**
  - **Kart (`SettingsCard`):** solda simge, başlık ve açıklama; sağda denetim (anahtar, açılır kutu, düğme).
  - **Açılır kart (`SettingsExpander`):** kapalıyken sağda o anki değer soluk yazıyla durur ("Varsayılan · Normal"), yanında ok vardır. Açılınca alt kartları altında, kenarları birleşik görünür.
  - **Dikey kart:** denetim başlığın altında tam genişlikte durur (imza, toplantı adresleri, otomatik yanıt metinleri).
  - **Tıklanır kart:** tamamı bir düğmedir, sağda bir eylem simgesi vardır ("Tanılama günlüğünü aç").
- **Anahtarlar:** yanında Açık/Kapalı yazar (`Common_On`/`Common_Off`). Ekran okuyucu kartın başlığını duyar.
- **Bilgi şeritleri:** sayfanın en üstünde hata şeridi (`ErrorMessage`, ör. `Settings_SaveFailed`) ve başarı şeridi (`InfoMessage`, ör. `Settings_PasswordForgotten`); yalnız metin varken görünürler.
- **Kaydetme:** her değişiklik `preferences.json`'a hemen yazılır. Kaydet düğmesi yalnız otomatik yanıtlarda vardır. Yazma başarısızsa üstteki şerit `Settings_SaveFailed` ile açılır, sonraki başarılı yazmada kapanır.

### Ayar arama (`SettingsSearch.cs`, `SettingsPage.Sections.cs`)

- **Kutu:**
  - Ayarlar sayfasında Ctrl+E kutuya götürür (posta sayfasındaki Ctrl+E gibi).
  - Yazdıkça kutunun altında en çok 12 sonuç açılır. Sonuç yoksa tek satır görünür: `Settings_SearchNoResults`.
- **Eşleşme:** sorgunun her sözcüğü başlıkta, açıklamada ya da kısayol tuşlarında geçmelidir. Büyük-küçük harf ve Türkçe harfler önemsizdir: ç→c, ğ→g, ı/İ/I→i, ö→o, ş→s, ü→u. Yani "gorunum" "Görünüm"ü, "imza" "İmza"yı bulur.
- **Sonuç satırı:**
  - Kartın simgesi.
  - Başlık, aranan parçalar işaretli. İşaretleme aynı katlamayla yapılır, böylece "yazdir" "Yazdır"ı işaretler.
  - Yeri ("Posta › Yeni posta"; açılır kartın içindeyse "Posta › Sessiz saatler").
  - Kısayolsa tuşları, tuş kapağı görünümünde.
  - Ekran okuyucu "başlık, yer, tuşlar" duyar.
- **Klavye:** ok tuşları sonuçlarda gezer. Enter seçili sonucu açar; seçili sonuç yoksa ilk sonucu açar. Esc listeyi kapatır.
- **Açmak:**
  - Sonucun bölümü seçilir, varsa açılır kartı açılır.
  - Kart görünür alanın üstten yaklaşık beşte birine kaydırılır ve odak karta geçer.
  - Kutu boşalır.
- **Dizin:**
  - Başlığı olan her kart ve açılır kart dizindedir; açılır kartların başlıklı alt kartları da.
  - Hesap kartının özel başlığı vardır; dizine erişilebilir adı (adres) ve açıklamasıyla girer.
  - Kısayol listesindeki her satır da dizindedir: başlığı eylem, tuşları ilk seçeneği.
  - Windows dizini görsel ağacı gezerek kurar. Burada sayfa `postaci-core`'da veri olarak tanımlanır: bölüm → grup → kart, her kartın kimliği, başlık ve açıklama anahtarı, simgesi, varsa üst açılır kartı. Çizim de dizin de bu tanımdan beslenir (bkz. Yaklaşımlar).

### Posta

**Okuma** (ilk grup):

1. **İletileri okundu olarak işaretle** (`Settings_MarkRead`):
   - Açılır kutuda üç seçenek: seçince, birkaç saniye sonra, hiçbir zaman.
   - "Birkaç saniye sonra" seçiliyken yanında saniye kutusu çıkar (1–120; ipucu `Settings_Seconds`). Diğer seçeneklerde kutu hiç görünmez.
   - Boş ya da geçersiz giriş 5 olur.
2. **Uzak resimler** (`Settings_RemoteImages`): anahtar.

**Yeni posta:**

3. **Denetim aralığı** (`Settings_RefreshInterval`):
   - Açılır kutuda 30 saniye, 1, 2, 5 ve 15 dakika.
   - Bilinmeyen kayıtlı değer ilk seçenek sayılır (C# `Math.Max(0, IndexOf)`).
4. **Bildirimler** (`Settings_Notifications`): anahtar. Metni Linux'a uyarlanır (bkz. Metinler).
5. **Sessiz saatler** (`Settings_QuietHours`), açılır kart:
   - Bildirimler kapalıyken devre dışıdır.
   - Kapalıyken özeti görünür: "Kapalı", ya da "18:00 – 09:00", hafta sonu da seçiliyse `Settings_QuietSummaryWeekends`.
   - Alt kartlar:
     1. **Saat aralığı:** iki saat seçici (15 dakikalık adımlar, 24 saat) ve anahtar. Anahtar kapalıyken seçiciler devre dışıdır.
     2. **Hafta sonu.**
     3. **Toplantıdayken** (açıklamasıyla).
     4. **Yüksek önemliler yine bildirilsin.**
   - Kayıt `HH:mm` biçimindedir. Okunamayan değer başlangıçta 18:00, bitişte 09:00 sayılır.

**Yazma:**

6. **Ek hatırlatması** (`Settings_AttachmentReminder`): anahtar.
7. **İmza** (`Settings_Signature`), dikey kart:
   - 200 px yüksekliğinde biçimli düzenleyici. Yazma penceresinin düzenleyicisiyle aynıdır, araç çubuğu da onunki.
   - Yazdıkça kaydedilir. Kayıtlı imzadan farklıysa yanında birkaç saniye "✓ Kaydedildi" (`Settings_Saved`) görünür, sonra solar. Değişmeyen içerik yazılmaz ve "Kaydedildi" göstermez.
   - Yalnız boşluktan oluşan ve resim içermeyen imza boş kaydedilir.
   - Eski düz metin imza (`Signature`) açılışta HTML'e çevrilir; ilk kayıtta silinir (C# `SaveSignature`, `GetSignatureHtml`).
   - Düzenleyici koyu temada ve "Koyu temada iletiler de koyu" açıkken koyu çizilir; yazma penceresinde de böyle.

### Takvim

1. **Etkinlik anımsatıcıları** (`Settings_Reminders`): anahtar.
2. **Kuruluşun toplantı adresleri** (`Settings_MeetingHosts`), dikey kart:
   - Metin kutusu, ipucu `Settings_MeetingHostsPlaceholder`.
   - Kutudan çıkınca kaydedilir, her tuşta değil; baştaki ve sondaki boşluk atılır.
   - `link::parse_hosts` bu değeri okur (Aşama 4a).

### Otomatik yanıtlar (`AutoReplyViewModel.cs`)

Görünüm modeli şeritle ortaktır. `core/auto_reply.rs` bu aşamada düzenleme alanlarıyla büyür; şerit ve "Kapat" aynı durumu kullanır. Alanların hepsi her zaman görünür ve düzenlenebilir, anahtar kapalıyken de: yanıt önce yazılıp sonra açılabilir. Kaydet'e basılmadan sunucuya hiçbir şey gitmez.

1. **Otomatik yanıt gönder** (`Settings_SendAutoReplies`):
   - Anahtar.
   - Açıklaması sunucudaki durumu söyler (`StatusText`): kapalı (`AutoReply_StatusOff`), açık (`AutoReply_StatusOn`), "Açık · bitiş: {zaman}", "Zamanlandı · başlangıç: {zaman}", "Süresi doldu · bitiş: {zaman}". Zaman "gün ay saat" biçimindedir.
   - Anahtarın kendi Açık/Kapalı yazısı açıklamada tekrarlanmaz (C# testi `The_auto_reply_switch_does_not_repeat_on_or_off`).
2. **Yalnızca bu zaman aralığında** (`Settings_OnlyDuringRange`), açılır kart:
   - Sağında anahtarı vardır; açıklığı anahtara bağlıdır.
   - İçinde iki satır: "Başlangıç" ve "Bitiş", her satırda tarih kutusu ve saat seçici (30 dakikalık adımlar). Tarih kutusu ve saat seçici 4b'deki `DateBox` ve `TimeSelect`'tir.
   - Varsayılan: bugün 09:00 ile yarın 09:00.
3. **Kuruluşunuzun içi** grubu: **Kuruluş içindekilere yanıt** (`Settings_InternalReply`). Çok satırlı metin, en az 90 px, ipucu `Settings_InternalReplyPlaceholder`.
4. **Kuruluşunuzun dışı** grubu: **Kuruluş dışındakilere yanıt ver** (`Settings_ReplyExternal`), açılır kart:
   - Sağında anahtarı vardır; açıklığı anahtara bağlıdır.
   - İçinde iki seçenek yan yana: "Yalnızca kişilerime" ve "Herkese" (varsayılan Herkese).
   - Sağ altta "İç yanıtı kopyala" bağlantısı: dış metni iç metinle değiştirir.
   - Altında çok satırlı dış metin.
5. **Alt satır:**
   - "Otomatik yanıtları kaydet" vurgulu düğmesi; kaydederken yanında küçük halka.
   - Form sunucudakinden farklıyken `AutoReply_Unsaved` yazar.
   - Kaydet yalnız bir değişiklik varken etkindir. İlk yükleme olmadıysa da etkindir; o zaman basınca önce yüklemeyi yeniden dener.
6. **Kaydederken denetim** (hatalar düğmenin altındaki hata şeridinde):
   - Açık ve aralıklıyken tarih yoksa `AutoReply_PickDates`.
   - Bitiş başlangıçtan önceyse ya da aynıysa `Common_EndBeforeStart`.
   - Açıkken iç metin boşsa `AutoReply_InternalRequired`.
7. **Gönderilen:**
   - Durum: kapalı, açık ya da aralıklı.
   - Başlangıç ve bitiş yerel saatle.
   - İki metin düz metinden HTML'e çevrilir (`mail_format`'taki dönüşüm).
   - Dış kitle: yok, bilinenler ya da herkes.
   - Dış metin yalnız dış yanıt açıkken gider.
   - Başarıyla kaydedince form sunucudaki hal sayılır ve başarı şeridi çıkar: `AutoReply_Saved`; kapatıldıysa `AutoReply_TurnedOff`. Şerit de güncellenir.
   - Başarısızlıkta `AutoReply_SaveFailed` gösterilir ve girilenler kalır.
8. **Yükleme:**
   - Sunucudaki HTML metinler düz metne çevrilerek forma gelir.
   - Aralık yalnız sunucudaki durum aralıklıysa forma yazılır; değilse varsayılanlar kalır.
   - Yükleme hatası `AutoReply_LoadFailed`.

### Görünüm

**Tema ve renkler** (ilk grup):

1. **Tema** (`Settings_Theme`):
   - Açılır kutuda üç seçenek: "Sistem ayarını kullan" (Linux metni), "Açık", "Koyu".
   - Değişiklik bütün pencerelere hemen uygulanır.
2. **Renk seti** (`Settings_ColorSet`): açılır kart (bkz. aşağıdaki "Renk seti" bölümü).
3. **Saydam paneller** (Linux; tasarım 6.2):
   - Anahtar, varsayılanı açık.
   - Kapalıyken paneller `panelSolid` ile düz boyanır, bulanıklık olmaz. Değişiklik bütün pencerelere hemen uygulanır.
   - Yeni tercih: `TransparentPanels`.
4. **Pencere başlığı** (Linux; tasarım 5.3):
   - Açılır kutuda iki seçenek: "Postacı'nın başlık çubuğu" ve "Masaüstünün başlık çubuğu".
   - Değişince altında yeniden başlatma şeridi çıkar, "Şimdi yeniden başlat" düğmesiyle.
   - Tercih zaten var: `SystemTitleBar`.
5. **Koyu temada iletiler de koyu** (`Settings_DarkBodies`): anahtar.

**Listeler:**

6. **İleti listesi yoğunluğu**: Sıkışık / Rahat.
7. **Gönderen fotoğrafları**: anahtar.
8. **Klasör listesi yoğunluğu**: Sıkışık / Rahat.

**Dil:**

9. **Dil**:
   - Açılır kutuda üç seçenek: "Sistem ayarını kullan", "Türkçe", "English". Dil adları kendi dillerinde yazılır.
   - Bilinmeyen kayıtlı değer "sistem" sayılır.
   - Program açıldığındaki dilden farklı bir dil seçilince altında bilgi şeridi çıkar: `Settings_LanguageRestartNeeded`, "Şimdi yeniden başlat" düğmesiyle.

#### Renk seti (`ColorSetEditorViewModel.cs`, `ColorSetLibrary.cs`, `ColorMath.cs`, `SettingsPage.ColorSet.cs`)

Windows'taki yerleşim. Ana tasarımdaki "palet kartları" ve "Yeni set" düğmesi Windows'ta yok, alınmaz. Yeni takım, hazır bir takımı düzenleyerek ya da içe aktararak oluşur.

- **Başlık satırı:**
  - Takımların açılır listesi. Her satırda takımın dört rengi küçük noktalarla görünür (vurgu, meşgul, belirsiz, dışarıda), sayfanın temasına göre; yanında takımın adı.
  - Seçmek takımı bütün uygulamaya hemen uygular: ana pencere ve açık yazma pencereleri.
  - Bu, yerel bir `<select>` değil, kendi çizdiğimiz bir liste kutusu (noktalar yüzünden). Klavye ve ekran okuyucu davranışı `listbox` gibidir.
- **Takımlar:**
  1. Hazır takımlar sırasıyla: Buzul (varsayılan), Lagün, Kehribar, Grafit, Yüksek karşıtlık.
  2. Ardından kullanıcının takımları, adlarına göre sıralı (kültüre göre, büyük-küçük harf önemsiz).
- **Açılınca, yukarıdan aşağı:**
  1. **Hata şeridi** (kapatılabilir): son içe aktarma, dışa aktarma, kaydetme ya da silme hatası.
  2. **Örnek şerit:** sayfanın temasında çizilir.
     - Vurgu renginde bir düğme, yazısı `onAccent` renginde (`Settings_ColorSampleButton`).
     - Meşgul, belirsiz ve dışarıda etiketleri, takvimdeki bloklar gibi: hafif ton, solda renkli şerit.
     - Önem işareti.
     - Koyu ileti zemini örneği (`Settings_ColorSampleDarkPage`).
     - Ardından Linux'a özgü bir küçük panel örneği: zemin, panel, yazı, soluk yazı ve seçim.
  3. **Renkler:** üç sütun: ad, "Açık", "Koyu". Her renk için iki kutucuk vardır.
     - 32 anahtarın hepsi listelenir, beş grup başlığı altında:
       - Windows'la ortak dokuz anahtar, C#'taki sırayla.
       - Zemin ve panel.
       - Yazı ve çizgi.
       - Vurgu.
       - Durum.
     - Grup başlıkları ve 23 yeni anahtarın adları Linux metinleridir.
     - Kutucuğun ipucu rengin değeridir. Ayarlanmamış vurguda ipucu "Varsayılan vurgu"dur.
  4. **Düğmeler:** "İçe aktar", "Dışa aktar", "Sil". Sil yalnız kullanıcının kendi takımında görünür.
- **Renk seçici** (kutucuğa basınca altında açılan küçük kart):
  - Başlık "{renk adı} · Açık" ya da "· Koyu".
  - Onaltılık değer kutusu (`#RRGGBB`, saydamlığa izin veren anahtarlarda `#RRGGBBAA`).
  - Masaüstünün renk seçicisini açan düğme (`<input type="color">`, WebKitGTK'da GTK'nın seçicisi).
  - Saydamlığa izin veren anahtarlarda saydamlık kaydırıcısı (0–100 %). Ortak dokuz anahtarda kaydırıcı yoktur, çünkü Windows onlarda saydamlık okumuyor.
  - Okunabilirlik notu: yeşil "okunur" ya da uyarı rengiyle "zor okunur", karşıtlık oranıyla birlikte (`Settings_ColorReadable`, `Settings_ColorHardToRead`; oran arayüzün dilinde, "6,3").
  - Vurgu satırında ek olarak "Varsayılan vurguyu kullan" düğmesi. Vurguyu boşaltır; boş vurgu Buzul'un vurgusunu alır (Aşama 2, Görev 10 kararı; Windows'ta "Windows vurgusunu kullan").
  - Seçici oynarken yalnız kutucuk ve örnek şerit değişir. Seçici 300 ms durunca ya da kapanınca takım değişir ve onunla bütün uygulama. Esc ve dışına tıklamak kapatır, odak kutucuğa döner.
  - Seçicinin açılıştaki rengi bir değişiklik sayılmaz; ayarlanmamış vurgu yalnız açılıp kapanınca ayarlanmış hale gelmez.
- **Okunabilirlik denetimleri** (Windows'un denetimleri Linux'un zeminlerine uyarlanır):

  | Anahtar | Karşısındaki | En az |
  |---|---|---|
  | `accent`, `onAccent` | birbiri (vurgu düğmesinin yazısı) | 4,5 |
  | `text`, `muted`, `accentText` | `panelSolid` | 4,5 |
  | `messageText`, `messageBackground` | birbiri | 4,5 |
  | `warningText`, `warningBackground` | birbiri | 4,5 |
  | `importance`, `nowLine`, `icon`, `unread`, `success` | `panelSolid` | 3 |

  - Durum renkleri ve diğer zemin anahtarlarında not yoktur (C# `Status_colors_get_no_note`).
  - Saydam bir renk, karşısındaki rengin üstüne bindirilerek hesaplanır.
  - Karşıtlık WCAG formülüyle hesaplanır (C# `ColorMath.Contrast`).
- **Hazır takımlar hiç değişmez.** Hazır bir takımda ilk değişiklik bir kopya yapar. Kopyanın adı "Buzul (özel)" olur (`Settings_ColorSetCopy`); o ad varsa "Buzul (özel 2)" (`Settings_ColorSetCopyNumbered`). Kopya seçili takım olur ve değişiklik ona yazılır. Kopyayı yeniden düzenlemek yeni kopya yapmaz.
- **Aynı rengi yeniden seçmek** hiçbir şey yazmaz.
- **Kitaplık:**
  - **Yer:** `$XDG_CONFIG_HOME/postaci/ColorSets/`, takım başına bir JSON dosyası (tasarım 6.3 biçimi). Biçim Windows'la ortaktır: dokuz ortak anahtar Windows'ta açılır, eksik anahtarlar Buzul'dan gelir.
  - **Açılışta:** klasördeki `*.json` dosyaları ad sırasıyla okunur.
    - Okunamayan, bozuk ya da 64 KB'den büyük dosya atlanır ve günlüğe yalnız dosya adı ve hata türü yazılır.
    - Klasör yoksa yalnız hazır takımlar vardır.
  - **Adlar:**
    - Denetim karakterleri atılır, baştaki ve sondaki boşluk kırpılır, en çok 60 karakter. Boş ad `Settings_ColorSetUnnamed` olur.
    - Aynı ad varsa " (2)", " (3)" eklenir. Karşılaştırmada büyük-küçük harf önemsizdir.
  - **Dosya adı:** takımın adından türetilir.
    - `/`, NUL ve denetim karakterleri `_` olur. Baştaki nokta ve sondaki nokta ile boşluk atılır, böylece gizli dosya oluşmaz.
    - Windows'un aygıt adları (CON, NUL, COM1…) da önlenir, böylece aynı dosya Windows'a taşındığında da açılır.
    - Ad doluysa " (2).json" eklenir.
  - **Seçili takım:** adı tercihte saklanır (`ColorSet`); varsayılan takım için boş saklanır. Bilinmeyen ya da silinmiş ad Buzul sayılır.
  - **İçe aktar:**
    - Dosya seçici `.json` dosyalarını gösterir.
    - Dosya okunur, boş bir adla kaydedilir ve seçili takım olur.
    - Hata anahtarı adlandırır: "light.statusBusy" (mevcut `theme::parse`). Hata şeridi `Settings_ColorSetImportFailed`. Başarılı bir işlem hatayı temizler.
    - 64 KB üstü reddedilir: `ColorSet_TooLarge`.
  - **Dışa aktar:**
    - Kaydetme seçicisi açılır; önerilen ad takımın adıdır.
    - Bütün 32 anahtar yazılır. Ad, `light` ve `dark` bulunur; boş vurgu `null` yazılır.
    - Dışa aktarılıp yeniden içe aktarılan takım aynıdır.
  - **Sil:**
    - Soru diyaloğu: `Settings_ColorSetDeleteConfirm`, '"{ad}" renk seti silinsin mi?'.
    - Silinen takım seçiliyse Buzul seçilir. Hazır takımda Sil düğmesi yoktur.
  - **Hatalar:**
    - Yazma hataları (izin yok, disk dolu) şeritte gösterilir, uygulama çökmez.
    - Hata metinleri: kaydetme ve dışa aktarma `Settings_ColorSetExportFailed`, silme `Settings_ColorSetDeleteFailed`.
- **Yüksek karşıtlık takımı** (tasarım 11.6):
  - Açıkta beyaz zemin ve siyah yazı, koyuda siyah zemin ve beyaz yazı.
  - Paneller düz (`panel` = `panelSolid`, saydamlık yok), çizgiler belirgin.
  - Vurgu, okunabilirlik denetimlerinin hepsinde en az 7:1. Durum renkleri koyu ve doygun.
  - Saydamlık ayarı açık olsa da bu takımda bulanıklık görünmez, çünkü paneller zaten opaktır.
  - Windows'taki "yüksek karşıtlık temasında renk seti kullanılmaz" şeridinin Linux'ta karşılığı yoktur; Linux'ta yüksek karşıtlık bu takımla seçilir.

### Yazı tipleri

Üç açılır kart. Kapalıyken özetleri görünür:

- Arayüz: "Varsayılan · Normal".
- Okuma: "Varsayılan · %100" (İngilizcede "100%").
- Yazma: "Varsayılan · 11 pt".

Yazı tipi listeleri aynıdır:

- İlk satır "Varsayılan" (`Settings_DefaultFont`), "değiştirme" demektir ve boş kaydedilir.
- Ardından fontconfig'deki aileler: `fc-list : family` çıktısından, virgülle ayrılmış adlar ayrılır, tekrarlar atılır, kültüre göre sıralanır.
- `fc-list` yoksa ya da çalışmazsa liste yalnız "Varsayılan"dır.
- Liste ilk açılışta bir kez okunur.

1. **Arayüz** (`Settings_Interface`):
   - Yazı tipi.
   - Boyut: Küçük %90, Normal %100, Büyük %115, Çok büyük %130.
   - Örnek bir ileti satırı: baş harfler, gönderen, konu (`Settings_SampleSubject`) ve "14:30". Seçilen yazı tipi ve boyutla hemen çizilir.
   - Program açıldığındaki yazı tipinden ya da boyuttan farklıysa altta `Settings_FontRestartNeeded` şeridi çıkar, "Şimdi yeniden başlat" düğmesiyle.
   - Boyut uygulamanın bütün yazısına açılışta uygulanır. `ui_text_scale` bugün hiçbir yerde kullanılmıyor; bu aşamada kök yazı boyutuna bağlanır.
2. **İleti okuma** (`Settings_Reading`):
   - Varsayılan yazı tipi.
   - Yakınlaştırma: %80, 90, 100, 110, 125, 150, 175, 200; etiketler arayüzün dilinin biçiminde.
   - İletilerin yazı tiplerini değiştir (anahtar).
   - Örnek: ileti zemininde bir paragraf (`Settings_ReadingSample`).
   - Okuma bölmesinde hemen geçerli olur. Ctrl + fare tekerleğiyle yapılan yakınlaştırma da bu ayarı değiştirir (zaten böyle).
3. **Yeni ileti yazma** (`Settings_Compose`):
   - Yazı tipi.
   - Boyut: 9, 10, 11, 12, 14, 16, 18 pt.
   - Örnek: yazma alanı görünümünde bir paragraf (`Settings_ComposeSample`).
   - Yeni açılan yazma pencerelerinde geçerli olur.

Yazı tipi adları CSS'e kaçışlı girer. Tırnak, ters bölü, noktalı virgül ve süslü parantez CSS'ten çıkamaz (C# `Font_names_cannot_break_out_of_css`; `font.rs` `ui_font_stack` bunu zaten süzüyor, okuma ve yazma da aynı yoldan geçer).

### Uygulama

1. **Kapatınca sistem tepsisine küçült** (`Settings_MinimizeToTray`): anahtar.
2. **Tek renkli tepsi simgesi** (`Settings_MonochromeTrayIcon`): anahtar. Açıklaması Linux'a uyarlanır.
3. **Oturum açılışında başlat** (Linux metni):
   - Windows'taki gibi, başlatma hizmeti olmadığında kart görünmez (C# `CanStartWithWindows => Startup is not null`).
   - Hizmet Aşama 7'de gelir; o zamana dek kart görünmez.
4. **Klavye kısayolları** (`Settings_Shortcuts`), açılır kart:
   - C# `Helpers/Shortcuts.cs` listesi, aynı sırayla ve aynı gruplarla (tasarım 7.8).
   - Her satırda eylem ve tuş kapakları; birden çok seçenek varsa "ya da" ile.
   - Liste `postaci-core`'da tek bir tabloda tutulur. Pencere sınaması, tablodaki her kısayolun `shortcuts.rs`'te bir karşılığı olduğunu denetler.

İlk ikisi şimdi çizilir ve kaydedilir; tepsi Aşama 7'de bu tercihleri okur. Posta bölümündeki bildirimler, sessiz saatler ve Takvim'deki anımsatıcılar için de aynısı geçerli. Arada sürüm çıkmayacağı için (CLAUDE.md, kullanıcının kararları) işlevsiz bir anahtar kullanıcıya ulaşmaz. Bu satırlar `core-eslesme.md`'de "Aşama 7" olarak işaretlenir.

### Hesap

1. **Hesap kartı:**
   - Simgenin yerinde 32 px rehber fotoğrafı; yoksa baş harfler. Baş harfler adresin sözcüklerinden çıkar: "deniz.kaya@…" → "deniz kaya" (`AccountText.NameFromAddress`). Renk adresten gelir.
   - Adres.
   - Altında açıklama: "Kullanıcı adı ve parolayla oturum açıldı." (`Settings_SignedInPassword`); kullanıcı adı adresten farklıysa "{kullanıcı} kullanıcı adı ve parolayla oturum açıldı." (`Settings_SignedInAs`). Ardından `Settings_CloseKeepsSignedIn`.
   - Sağda "Oturumu kapat" düğmesi: kayıtlı parolayı anahtarlıktan siler ve oturum açma sayfasına döner. Açık yazma pencereleri kapanır.
   - Rust'ta oturumu kapatma akışı henüz yok, bu aşamada yazılır.
2. **Parola:**
   - Açıklama: anahtarlıkta kayıtlıysa yeri (Linux metni: "Bu bilgisayarda, sistem anahtarlığında (Secret Service) saklanıyor. Oturumu kapatınca da silinir."); değilse `Settings_PasswordNotSaved`.
   - "Sil" düğmesi yalnız kayıtlıyken görünür. Basınca siler ve başarı şeridi çıkar: `Settings_PasswordForgotten`.
   - Kerberos olmadığı için kart hep görünür.
3. **Sunucu:**
   - EWS adresi seçilebilir soluk yazıyla.
   - Yanında kopyala düğmesi; iki saniye onay işaretine döner (kişi kartındaki gibi).

### Hakkında

1. **Postacı:** sürüm (`Settings_VersionFormat`, `app_info`). Uygulamanın kendi simgesi Aşama 8'de gelir; o zamana dek Lucide `mail`.
2. **Gizlilik:** `Settings_PrivacyNote`.
3. **Tanılama günlüğünü aç:** tıklanır kart. Günlük klasörünü (`$XDG_STATE_HOME/postaci`) masaüstünün dosya yöneticisinde açar (`desktop::open_uri`). Klasör yoksa önce oluşturulur.

### Yeniden başlatma

"Şimdi yeniden başlat" düğmesi dil, arayüz yazı tipi ve boyutu ve pencere başlığı değişikliklerinde çıkar.

- Tercihler yazılır, açık yazma pencerelerindeki taslaklar Aşama 3'teki kapanış yoluyla korunur.
- Program kendini aynı argümanlarla yeniden açar (`/proc/self/exe`); `--demo` korunur. Yeni süreç başladıktan sonra eskisi çıkar.
- Yeni süreç başlatılamazsa üstteki hata şeridinde nedeni yazar ve uygulama açık kalır.

### Metinler

Windows'tan söz eden metinlerin Linux karşılıkları `crates/postaci-core/strings/Linux*.resx`'e yazılır (aynı anahtarla, Türkçe ve İngilizce):

- `Settings_UseWindowsSetting`
- `Settings_NotificationsHint`
- `Settings_MonochromeTrayIconHint`
- `Settings_PasswordSavedHint`
- `Settings_StartWithWindows`, `Settings_StartWithWindowsHint`
- `Settings_ColorUseWindowsAccent`, `Settings_ColorWindowsAccent`

`Settings_StartupDisabledBy*` Aşama 7'ye kalır. `Settings_SignedInWindows` ve `Settings_ColorSetHighContrast` kullanılmaz.

Yeni Linux metinleri:

- saydam paneller (başlık, açıklama),
- pencere başlığı (başlık, açıklama, iki seçenek, yeniden başlatma şeridi),
- 23 yeni renk anahtarının adları ve dört grup başlığı,
- saydamlık kaydırıcısı ve "masaüstünün renk seçicisi" düğmesi,
- yeniden başlatılamadı hatası.

`generated.rs` elle düzenlenmez, `tools/gen-strings.ps1` ile üretilir.

### Kısayollar

- Ayarlar'a gitmek için Windows'ta da ayrı bir kısayol yok; sol çubuktan gidilir.
- Ayarlar sayfasında Ctrl+E arama kutusuna götürür.
- F6 ve Shift+F6 bölüm listesi ile içerik arasında dolaşır.
- Bölüm listesinde ok tuşları gezinir.
- Esc açık seçiciyi ya da arama listesini kapatır.
- Ctrl+1/2/3 ve Ctrl+Shift+I her yerdeki gibi çalışır.

### Demo

`--demo` ile Ayarlar sayfası gerçek tercihlerle çalışır, ama tercih dosyası demo için ayrıdır (bugünkü `session::settings_store` davranışı; demo gerçek ayarları değiştirmez).

- Otomatik yanıtlar demo taşıyıcısında kapalı gelir. Kaydetmek kabul edilir; şerit ve durum metni değişir.
- Demo taşıyıcısı kaydedileni bellekte tutar, böylece yeniden yüklemede aynısı gelir (şimdi her seferinde "Disabled" dönüyor).
- Hesap kartı demo hesabını gösterir. "Oturumu kapat" demo oturum açma sayfasına döner.
- Renk takımı klasörü demo için de ayrıdır (`postaci/demo/ColorSets`).

## Kapsam dışı

- **Bildirimler, sessiz saatlerin uygulanması, anımsatıcılar, tepsi, oturum açılışında başlatma:** Aşama 7. Bu aşamada yalnız kartları ve tercihleri var.
- **Yazdırma:** Aşama 7.
- **Uygulama simgesi, paket:** Aşama 8.
- **Ayarları Windows sürümüyle eşitlemek ya da onun `preferences.json`'unu okumak:** hedef dışı (üst belge bölüm 2). Yalnız renk takımı JSON'u ortaktır.
- **Masaüstünün vurgu rengini izlemek** (XDG portalı `accent-color`): Windows'taki "Windows vurgusu"nun karşılığı olabilirdi. Görev 10'da boş vurgunun Buzul'u alması kararlaştırıldı; bu aşamada değişmez.
- **Ana tasarımdaki palet kartları ve "Yeni set" düğmesi:** Windows'ta yok (yukarıda).

## Yaklaşımlar

1. **Sayfa çekirdekte veri, arayüz onu çizer** (seçilen).
   - `postaci-core`'da `settings` görünüm modeli `SettingsViewModel`'in karşılığıdır: tercihlere bağlı alanlar, özetler, yeniden başlatma gerekip gerekmediği, parola durumu, hesap metinleri.
   - Sayfanın yapısı da çekirdekte veri olarak durur: bölümler, gruplar, kartlar ve alt kartlar; her kartın kimliği, metin anahtarları ve simgesi.
   - Ayar araması (`SettingsSearch`) bu yapı ve kısayol tablosu üstünde çalışır, Dioxus'a bağlı değildir.
   - Renk takımı kitaplığı (`ColorSetLibrary`), düzenleyici (`ColorSetEditorViewModel`) ve renk hesabı (`ColorMath`) çekirdektedir.
   - Otomatik yanıt düzenlemesi `core/auto_reply.rs`'e eklenir.
   - Arayüz her kart için denetimi kartın kimliğine göre seçer ve yapıyı sırasıyla çizer. Arama sonucu bir kart kimliği döndürür; arayüz o kartı açar ve kaydırır.
2. **Windows gibi çizilmiş sayfadan dizin çıkarmak** (DOM'u JS ile gezmek). Dizin her açılışta pencereye bağlı kalır ve SSR'de sınanamaz. Reddedildi.
3. **Her bölümü ayrı bir elle yazılmış bileşen yapıp aramayı ayrı bir listeyle beslemek.** Kart eklendiğinde dizine eklemeyi unutmak kolaydır. Reddedildi. Yine de imza düzenleyicisi, renk takımı paneli ve otomatik yanıt formu gibi özel kartlar kendi bileşenleridir; yapıda yalnız yerleri ve başlıkları vardır.

## Kısıtlar

- Üst belgenin ve önceki aşamaların kısıtları geçerli:
  - Metinler resx'ten.
  - Renkler paletten. Renk seçicinin kutucukları ve örnek şerit, düzenlenen takımın değerlerini satır içi `style` ile alır; bunlar uygulamanın kendi renkleri değil, kullanıcının verisidir. Stil dosyası denetimi bundan etkilenmez.
  - Exchange dışında ağ yok.
  - Testler ağa çıkmaz.
- Günlüğe yalnız işlem adı, durum ve hata türü yazılır. Otomatik yanıt metni, adres ve takım dosyasının içeriği yazılmaz; takım dosyasının yalnız adı yazılır.
- Dosya seçici mevcut `rfd`; renk seçici WebKitGTK'nın `<input type="color">`'u; yazı tipleri `fc-list`; yeniden başlatma `std::process::Command`. Yeni crate gerekmez.
- **Gerçek hesapta otomatik yanıt yazma** yalnız kullanıcının kendi denetiminde yapılır: açmak, metni değiştirmek, aralık vermek, kapatmak. Sonunda yanıtlar kapalı ve metinler eski haline dönmüş olmalı. `ews-check` `set_auto_reply` çağırmaz.

## Planlayana kalanlar

- **Çekirdek imzalar:** `settings` görünüm modeli ve sayfa yapısının Rust tipleri. Kart kimliği ile denetimin eşlenmesi. `auto_reply.rs`'in büyüyen durumu ve `save()`.
- **Kitaplık ve uygulanması:** `theme.rs`'e eklenecekler: `is_built_in`, `to_json`, `get`/`with`, Yüksek karşıtlık JSON'u. Renk takımı kitaplığının oturumda nerede durduğu ve `ThemeRoot`'un seçili takımı izlemesi; yazma pencereleri ayrı pencere olduğu için onlara nasıl ulaştığı. Saydamlık tercihinin `css_variables`'a bağlanması.
- **Ortak bileşenler:** yazma penceresi düzenleyicisinin `ComposeViewModel`'siz imza kipinde kullanılması; kendi çizdiğimiz renk takımı liste kutusu ve renk seçici kartı.
- **Uygulama düzeyinde akışlar:** oturumu kapatma (anahtarlıktan silme, oturumun kapanması, açık yazma pencereleri, oturum açma sayfasına dönüş) ve yeniden başlatma.
- **Arayüz yazı boyutu:** `ui_text_scale`'in kök yazı boyutuna nasıl bağlanacağı ve sabit piksel ölçülerinin bundan nasıl etkileneceği.
- **Demo:** otomatik yanıtın bellekte tutulması.
- **Taşınacak testler:** `docs/core-eslesme.md`'de "Aşama 6" yazan bütün satırlar.
  - `ColorMathTests`. `Readability_thresholds` Linux çiftleriyle değişir. `Shades_*` WinUI'nin vurgu tonlarıdır, Linux'ta karşılığı yoksa "WinUI'ye özgü" diye işaretlenir. `ReadableOnPage` ve `TextOn` için Linux'ta kullanım yeri varsa taşınır.
  - `ColorSetEditorTests`, `ColorSetLibraryTests`, `ColorSetTests`'in kalan üç satırı, `CurrentColorSetTests`.
  - `FontSettingsTests`; bir kısmı zaten `message_html.rs` ve `editor.rs`'te karşılanıyor olabilir, eşlenir.
  - `SettingsPolishTests`, `SettingsSearchTests`, `AutoReplyViewModel` satırları.
  - C#'ta testi olmayan kurallar yeni testlerle sabitlenir: Linux okunabilirlik çiftleri, dosya adı kuralları, kısayol tablosunun `shortcuts.rs` ile örtüşmesi, yeniden başlatma argümanları, `fc-list` ayrıştırması.
- **SSR testleri:** her bölüm için bir test; kart sırası ve metinleri XAML'deki gibi mi.
- **Pencere sınaması:** yeni `settings_probe`. En az şunları kapsar:
  - sol çubuktan Ayarlar,
  - bölüm değiştirme,
  - Ctrl+E ile "gorunum" araması ve sonuçtan Görünüm'e gidiş,
  - sessiz saatler açılır kartının açılması,
  - temayı Koyu yapınca pencerenin koyulaşması,
  - renk takımı seçince `--accent`'in değişmesi,
  - hazır takımda bir rengi değiştirince "(özel)" kopyasının seçilmesi,
  - otomatik yanıtı açıp kaydedince şeridin görünmesi,
  - imza yazınca "Kaydedildi".
- **Önizleme ve belgeler:** önizleme sayfaları (Ayarlar'ın her bölümü, açık ve koyu; renk seçici açık) ve `docs/gelistirme.md`'deki "Aşama 6 gerçek sunucu denetimi" listesi (otomatik yanıt okuma ve yazma, oturumu kapatıp yeniden açma, KWallet'te parola silme).
