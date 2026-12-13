# Aşama 3: Yazma penceresi — uygulama planı

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Yeni ileti, Yanıtla, Tümünü yanıtla, İlet ve "Taslağı düzenle" Linux'ta Windows'taki yazma penceresiyle aynı işlevlerle çalışsın: ayrı pencere, alıcı etiketleri, biçimli düzenleyici, ekler, taslak ve gönderme.

**Architecture:** Aşama 2'nin üç katmanı aynen: mantık `postaci-core`'un yeni `compose` modülünde (`ComposeViewModel` ve yardımcıları; Dioxus'a bağlı değil), demo sunucusu `postaci-demo`'da yazma işlemlerini yanıtlar, `postaci-app` ikinci bir Dioxus penceresi açıp çizer. Düzenleyici betik çalıştırmayan ayrı bir çerçevedir; üst sayfa onu Dioxus `eval` kanalıyla yönetir (Task 1 bunu WebKitGTK'de kanıtlar).

**Tech Stack:** Rust stable, edition 2024, Dioxus 0.7.10 (desktop: `DesktopContext::new_window`, `set_close_behavior`, `use_wry_event_handler`, `document::eval` + `dioxus.send/recv`, sürükle-bırakta `HasFileData::files()`), tokio, regex, base64 0.23.1 (çekirdeğe eklenir; kilit dosyasında zaten var), rfd (dosya seçici).

**Spec:** [`docs/superpowers/specs/2026-12-13-asama-3-yazma-design.md`](../specs/2026-12-13-asama-3-yazma-design.md) (onaylı kısa tasarım) ve üst belge [`2026-12-10-postaci-linux-design.md`](../specs/2026-12-10-postaci-linux-design.md): 5.3, 5.4 (Yazma), 7.4, 7.8, 9. Önceki plan: [`2026-12-11-asama-2-posta.md`](2026-12-11-asama-2-posta.md).

## Kapsam

**Bu aşamada:** kısa tasarımın "Kapsam" bölümünün tamamı.

**Sonraki aşamalara kalanlar:**

| Ne | Aşama | Neden |
|---|---|---|
| Alıcı etiketine tıklayınca kişi kartı | 5 | Kişiler görünüm modeline bağlı. Etikete tıklamak bu aşamada bir şey yapmaz. |
| Kişi kartından "Posta gönder", "Dosya gönder" (`NewMailTo`) | 5 | Kişi kartıyla gelir. |
| İmza düzenleyicisi, yazı tipi ayarları | 6 | Ayarlar sayfası. Bu aşamada imza ve yazma yazı tipi tercihlerden yalnızca okunur. |
| Yazdır (Ctrl+P) | 7 | WebKitGTK'de yazdırma GTK'nin yazdırma işlemini ister; wry bunu açmıyor, ayrı araştırma. Düğme devre dışı kalır; `docs/core-eslesme.md` ve README'deki "Aşama 3" notu "Aşama 7" olur. |
| İfade kutusunun "Tümü: Windows + ." satırı | — | Linux'ta masaüstü çapında bir ifade paneli kısayolu yok; satır çizilmez, eşleşme tablosuna yazılır. |

## Global Constraints

- **Kaynak:** Davranışın doğruluk kaynağı `D:\dev\code\ExchangeMail`, `deneme/duzen` dalı, `96d1e71` işlemesi (`git -C D:/dev/code/ExchangeMail show 96d1e71:<yol>`): `src/ExchangeMail.ViewModels/{ComposeViewModel,RecipientTokens,MailTipsText,AttachmentReminder,EmojiChoices,MailFormat,UserPreferences}.cs`, `src/ExchangeMail.App/Views/{ComposeView.xaml,ComposeView.xaml.cs,ComposeWindow.cs}`, `src/ExchangeMail.App/Controls/{HtmlEditor.cs,RecipientBox.xaml,RecipientBox.xaml.cs}`, `src/ExchangeMail.Demo/DemoEwsHandler.cs`, `tests/ExchangeMail.Core.Tests/*.cs`. Yerleşim, sıra ve metin XAML'den gelir; kısa tasarımla çelişirse XAML kazanır, görünüm Buzul'dur.
- **Dal:** `asama-3` (`main`'den açıldı, tasarım belgesi işlemesi üstünde).
- **Katman kuralı:** `postaci-core`'da `dioxus`, `rfd`, `keyring`, `ashpd` olmaz. Uygulama bileşenlerinde mantık olmaz: etiket kutusunun tuş davranışı bile çekirdekteki `RecipientField`'tadır.
- **Metinler:** bütün arayüz metinleri resx anahtarlarından (`Compose_*`, `Editor_*`, `MailTips_*`, `Common_*` hepsi `strings/generated.rs`'te var). Kodda arayüz metni yazılmaz. Testler Türkçe metinle doğrular.
- **Ölçüler:** yazma penceresi 920×760 (en küçük 720×480, ana pencereyle aynı); başlık çubuğu ana pencereninki (40 px, aynı `TitleBar`); alan sütunu en uzun etiket kadar, alanlar arası 8 px; etiketteki avatar 20 px; ek kartı 220 px; düzenleyici araç çubuğu ve yazma alanı tek çerçeve (ileti çerçevesinin köşesi); MailTips için 800 ms, öneriler için 300 ms bekleme.
- **Palet:** arayüzün her rengi `var(--anahtar)`. Tek istisna düzenleyicinin metin renkleri (Siyah `#000000`, Kırmızı `#C00000`, Mavi `#0563C1`, Yeşil `#00B050`, Turuncu `#ED7D31`, Gri `#7F7F7F`): bunlar alıcıya giden ileti içeriğidir, yalnızca `compose::html::TEXT_COLORS`'ta durur.
- **Düzenleyici güvenliği (tasarım 5.4):** çerçevenin `srcdoc` belgesinde CSP `default-src 'none'; img-src data:; style-src 'unsafe-inline'`; çerçevedeki hiçbir betik çalışmaz (Task 1'de seçilen yolla); çerçeve gezinmez; düzenleyiciye giren her HTML önce `message_html::extract_body_html`'den (betikler atılmış) geçer.
- **Ağ:** Exchange dışında istek yok. Telemetri yok.
- **Günlük:** yalnızca işlem adı, HTTP durumu, süre, hata türü (`diagnostics::log`). Adres, konu, gövde, dosya adı yazılmaz.
- **Gerçek hesap:** yalnızca Task 12'de, kullanıcının kendi girdiği parolayla; yazma yalnızca kendine gönderilen iletiler ve deneme için açılan taslaklarla. Ekran görüntüsü gerçek posta kutusundan alınmaz; görsel denetim `--demo` ile.
- **Testler:** ağa çıkmaz (`FakeEwsServer` ya da `DemoTransport`). Zamana bağlı testler `start_paused`.
- **Derleme:** `cargo test --workspace --all-targets` ve `cargo clippy --workspace --all-targets -- -D warnings` WSL'de ve CI'da geçer. Çekirdek ve demo testleri Windows'ta da geçer. Uygulama testleri, örnekler ve gerçek pencere WSL'de.
- **Kayıt mesajları:** Türkçe, sonunda `Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>`.
- **C# → Rust kuralları:** Aşama 2 planındaki kurallar aynen (ad eşleşmesi, `[ObservableProperty]` → durum alanı, olay → `broadcast`, "son gelen kazanır" → nesil sayacı, `DateTime.Now` → `MailSession::clock`, C# testi aynı hazır yanıtlar ve doğrulamalarla snake_case adla taşınır).

## Review Focus

1. **Kötü niyetli bir iletiyi yanıtlamak:** alıntılanan özgün iletideki `<script>`, `onerror=`, `<svg onload>`, `javascript:` bağlantısı, `<meta refresh>`, uzak `<img>` düzenleyicide hiçbir şey çalıştırmamalı, uzaktan bir şey yüklememeli, çerçeveyi gezdirmemeli. → Task 1, probe denetimi `hostile_html_runs_nothing`; Task 2, `editor_html_never_carries_scripts`.
2. **Gönderilirken pencereyi kapatmak:** gönderme ya da kaydetme sürerken kapatma, kendiliğinden oluşan taslağı silmemeli ve iletiyi yarıda bırakmamalı; pencere iş bitene kadar açık kalmalı. → Task 5, `closing_while_a_send_is_under_way_is_refused_and_keeps_the_draft`.
3. **Büyük resim ve okunamayan dosya:** 10 MB'tan büyük yapıştırılan ya da eklenen resim gövdeye gömülmemeli, dosya eki olmalı; okunamayan dosya (izin yok) pencereyi bozmadan "eklenemedi" demeli. → Task 4, `a_picture_over_ten_megabytes_goes_as_a_file`; Task 4, `an_unreadable_file_is_reported_by_name`.
4. **Virgüllü, tırnaklı adlar:** `"Yılmaz, Ali" <ali@x>`, aynı adres iki kez, büyük/küçük harf farkı etiketlerde ve geri metne dönüşte bozulmamalı, alıcı iki kez gitmemeli. → Task 3, `a_name_with_a_comma_survives_pills_and_back`.
5. **Gönderirken parola reddi:** sunucu 401 verirse yazma penceresi hatayı göstermeli, yeniden denememeli; ana pencere bir kez oturum açmaya dönmeli. → Task 6, `a_refused_password_while_sending_signs_out_once`.

---

### Task 1: Düzenleyici çerçevesi ve WebKitGTK sınaması

**Files:**
- Create: `crates/postaci-app/src/compose/mod.rs` (şimdilik yalnız `pub mod editor;`), `crates/postaci-app/src/compose/editor.rs`, `crates/postaci-app/assets/editor.js`, `crates/postaci-app/examples/editor_probe.rs`
- Modify: `crates/postaci-app/src/lib.rs` (`pub mod compose;`)
- Kaynak: `HtmlEditor.cs` (`Document`, `EnsureInitializedAsync`, `ExecAsync`, `InsertLinkAsync`, `InsertImageAsync`, `FocusEditorAsync`, `InsertTextAsync`)

**Interfaces:**
- Produces:
  - `editor::document(lang: &str, dark: bool, dark_background: &str, font_stack: &str, font_size_pt: u32) -> String`: `srcdoc` belgesi. C#'taki `Document` + `ApplyColorSchemeAsync` + `ApplyDefaultFontAsync`'in yaptığını baştan içerir; `body contenteditable="true" spellcheck="true" lang=…`.
  - `editor::SANDBOX: &str`, `editor::FRAME_ID: &str = "compose-editor"`.
  - `assets/editor.js` (`include_str!` ile `editor::BRIDGE_JS`): tek uzun ömürlü `eval`. Rust → JS komutları `{cmd, value}`: `exec` (execCommand adı ve değeri), `set_html`, `get_html` (yanıt `{kind:"html", html}`), `focus_start`, `insert_image` (data: URI), `insert_text`, `insert_link` (adres). JS → Rust olayları: `{kind:"changed"}`, `{kind:"paste_image", data_uri, size}`, `{kind:"key", key, ctrl, shift}` (yalnız Ctrl+Enter, Ctrl+S; Ctrl+B/I/U çerçevede `exec` olarak hemen uygulanır), `{kind:"ready"}`.
  - `editor::EditorCommand` ve `editor::EditorEvent` (serde, yukarıdaki biçimler).
- **Karar noktası (Step 3):** İki yol var; ikisi de çerçevede yabancı kod çalıştırmaz.
  - **A (onaylı tasarım):** `SANDBOX = "allow-same-origin"` (betik izni yok). Köprü üst sayfada çalışır, `frame.contentDocument`'a doğrudan erişir, dinleyicileri (`input`, `paste`, `keydown`, `drop`) üst sayfadan o belgeye ekler.
  - **B (yalnız A'nın dinleyicileri WebKitGTK'de tetiklenmezse):** `SANDBOX = "allow-scripts"` (kaynak opak, üst sayfaya erişemez); belgenin CSP'si `script-src 'sha256-…'` ile yalnız köprünün çerçeve tarafını çalıştırır (satır içi `on*` ve `javascript:` CSP'ye takılır); komutlar ve olaylar `postMessage` ile, üst sayfa `e.source === frame.contentWindow` denetler. B seçilirse kısa tasarımdaki "Yaklaşımlar" maddesi bir satırla güncellenir ve kayda `Ruling:` düşülür.

- [ ] **Step 1: Sınama örneğini yaz.** `examples/editor_probe.rs`: Dioxus penceresi açar, `document(...)` ile çerçeveyi koyar, köprüyü kurar, aşağıdaki denetimleri sırayla çalıştırır, her birini `ad: ok|FAIL (ayrıntı)` diye stdout'a yazar ve pencereyi kapatıp çıkar (çıkış kodu: hepsi ok ise 0).
  - `bridge_ready`: `{kind:"ready"}` 5 sn içinde geldi.
  - `bold_applies`: `set_html("<p>a</p>")`, tümünü seç, `exec bold`, `get_html` `<b>` ya da `font-weight` içeriyor.
  - `typing_reports_changes`: çerçeve belgesine `InputEvent("input")` gönderilince `{kind:"changed"}` geldi.
  - `keys_reach_the_window`: çerçeveye `KeyboardEvent("keydown", {key:"Enter", ctrlKey:true})` → `{kind:"key", key:"Enter", ctrl:true}` geldi.
  - `paste_image_is_caught`: `image/png` dosyası içeren `ClipboardEvent("paste")` (DataTransfer ile) → `{kind:"paste_image"}` geldi ve belgeye kendiliğinden `<img>` eklenmedi.
  - `hostile_html_runs_nothing` (Review Focus 1): `set_html` ile `<img src=x onerror="parent.__pwned=1"><svg onload="parent.__pwned=1"></svg><script>parent.__pwned=1</script><a href="javascript:parent.__pwned=1">x</a><meta http-equiv="refresh" content="0;url=about:blank#gone"><img src="https://example.invalid/t.png">`; 1 sn sonra üst sayfada `window.__pwned === undefined`, çerçevenin adresi değişmedi, ağ isteği yok (CSP ihlali olarak sayılır; `securitypolicyviolation` olayı uzak resim için tetiklenir, istek gitmez).
- [ ] **Step 2: Çalıştır, sonuçları oku.** WSL'de `cargo run -q -p postaci-app --example editor_probe`. A yoluyla başla.
- [ ] **Step 3: Yolu seç.** Hepsi ok ise A kalır. `typing_reports_changes`, `keys_reach_the_window` ya da `paste_image_is_caught` A'da FAIL ise B'yi yaz ve probe'u yeniden çalıştır; B'de de FAIL varsa dur ve kullanıcıya sor (plan bu durumu karşılamıyor). `hostile_html_runs_nothing` hangi yolda olursa olsun ok olmalı.
- [ ] **Step 4: Birim testleri.** `editor.rs` içinde: `the_editor_frame_lets_no_foreign_script_run` (A: `SANDBOX` `allow-scripts` içermez; B: `allow-same-origin` içermez ve belgenin CSP'sinde `script-src` yalnız köprünün hash'i, `'unsafe-inline'` yok), `the_editor_document_blocks_remote_content` (CSP `default-src 'none'`, `img-src data:` ve başka kaynak yok), `the_dark_editor_uses_the_palette_background` (`document(.., true, "#3A3A42", ..)` arka planı içerir, `false` ile içermez), `the_compose_font_reaches_the_body` (`font_stack` ve `11pt`).
- [ ] **Step 5:** `cargo test -p postaci-app compose::editor` geçer; probe çıkışı 0.
- [ ] **Step 6: Kaydet.** `postaci-app: yazma düzenleyicisinin çerçevesi, köprüsü ve WebKitGTK sınaması`

### Task 2: Giden ileti HTML yardımcıları

**Files:**
- Create: `crates/postaci-core/src/compose/mod.rs` (`pub mod html;` ve sonraki görevlerin modülleri), `crates/postaci-core/src/compose/html.rs`
- Modify: `crates/postaci-core/src/lib.rs`, `crates/postaci-core/Cargo.toml` (`base64 = "0.23.1"`)
- Kaynak: `MailFormat.cs` (`PlainTextToHtml`, `FontStack`, `WrapComposedHtml`, `ExtractHead`, `ReplaceContentId`, `ExtractInlineImages`, `GuessContentType`), `UserPreferences.GetSignatureHtml`, `HtmlEditor.InsertLinkAsync`'teki adres düzeltmesi
- Test: modül içi; C# `FeatureTests.Pasted_pictures_become_inline_attachments`'in HTML kısmı

**Interfaces:**
- Produces:
  - `DEFAULT_COMPOSE_FONT: &str = "Segoe UI"`, `MAX_INLINE_PICTURE_BYTES: u64 = 10 * 1024 * 1024` (üstü dosya eki), `MAX_LOADED_IMAGE_BYTES: u64 = 15 * 1024 * 1024` (taslak açılırken düzenleyiciye yüklenen resimlerin toplamı).
  - `plain_text_to_html(text: &str) -> String`, `font_stack(family: &str, fallback: &str) -> String`, `wrap_composed_html(inner: &str, family: &str, size_pt: u32) -> String`, `extract_head(html: &str) -> Option<String>` (betikler atılmış), `replace_content_id(html, content_id, replacement) -> String`, `guess_content_type(file_name: &str) -> &'static str`, `data_uri(content_type: &str, bytes: &[u8]) -> String`.
  - `pub struct NewPicture { pub data_uri: String, pub attachment: OutgoingAttachment }`; `extract_inline_images(html: &str, pictures: &mut Vec<NewPicture>) -> String`: her `src="data:image/…;base64,…"` bir satır içi ek olur (`content_id` = `<benzersiz>@postaci`, ad `image001.png`…), `src` `cid:` olur; geçersiz base64 olduğu gibi kalır. Benzersiz kimlik için yeni crate yok: zaman + süreç içi sayaç.
  - `signature_html(p: &UserPreferences) -> String` (C# `GetSignatureHtml`).
  - `link_target(typed: &str) -> Option<String>`: boşsa yok; `://` ya da `mailto:` yoksa `@` içerene `mailto:`, ötekine `https://`; yalnız `http`, `https`, `mailto` kabul.
  - `TEXT_COLORS: [(S, &str); 6]` (Global Constraints'teki değerler), `TEXT_SIZES: [(S, &str); 4]` (`Editor_SizeSmall` "2", `Editor_SizeNormal` "3", `Editor_SizeLarge` "5", `Editor_SizeHuge` "6").

- [ ] **Step 1: Testleri yaz.** `pasted_pictures_become_inline_attachments` (C#'tan; iki resim → iki ek, `image001.png`, `image002.jpg`, `src="cid:…@postaci"`), `invalid_base64_stays_as_it_is`, `a_legacy_plain_signature_becomes_html` (`signature: "Ali\nSatış"`, `signature_html: ""` → `<br>` içerir, kodlanmış), `the_html_signature_wins`, `font_names_cannot_break_out_of_css` (`font_stack("a';}<x>", "Segoe UI")` içinde `'`, `;`, `}`, `<`, `>` yok), `extract_head_keeps_styles_and_drops_scripts`, `editor_html_never_carries_scripts` (Review Focus 1: `extract_body_html` + `extract_head` çıktısında `<script` yok), `typed_links_get_a_scheme` (`"ornek.com"` → `https://ornek.com/`, `"ali@x.com"` → `mailto:ali@x.com`, `"javascript:alert(1)"` → yok, `"ftp://x"` → yok, `""` → yok), `content_types_by_extension` (`.pdf`, `.docx`, `.JPG`, bilinmeyen → `application/octet-stream`).
- [ ] **Step 2:** Düştüğünü gör. `cargo test -p postaci-core compose::html`
- [ ] **Step 3:** Yaz.
- [ ] **Step 4:** Geçtiğini gör.
- [ ] **Step 5: Kaydet.** `postaci-core: giden ileti HTML yardımcıları, imza ve satır içi resimler`

### Task 3: Alıcı etiketleri, MailTips metni, ek hatırlatması, ifadeler

**Files:**
- Create: `crates/postaci-core/src/compose/{recipients,mail_tips,reminder,emoji}.rs`
- Modify: `crates/postaci-core/src/format/recipients.rs` (`split_tokens` `pub` olur)
- Kaynak: `RecipientTokens.cs` (`RecipientPillViewModel` dahil), `RecipientBox.xaml.cs`'in tuş ve etiket davranışı (`OnPillAdding`, `OnQuerySubmitted`, `SetValue`, `Value`, `ApplyMarks`, `NamePillAsync`), `MailTipsText.cs`, `AttachmentReminder.cs`, `EmojiChoices.cs`
- Test: modül içi; C# `RecipientTokenTests` (5), `MailTipsTests`'in metin testleri (`Says_what_matters_with_names`, `Small_lists_and_quiet_recipients_say_nothing`, `Size_limit_only_when_exceeded`, `Problems_come_first_and_the_list_is_capped`, `Long_automatic_replies_are_shortened`), `AttachmentReminderTests`'in bulma testleri (`Finds_the_words`, `Ignores_other_words`, `The_subject_counts`, `The_quoted_original_does_not_count`, `The_signature_does_not_count`), `EmojiChoicesTests` (5)

**Interfaces:**
- Produces:
  - `recipients::RecipientMark { None, Warning, External }`; `recipients::RecipientPill { pub address: MailboxAddress, pub is_address: bool, pub mark: RecipientMark }` ve `from_text(&str)`, `needs_name()`, `set_name(&str)`, `has_warning()`, `is_external()`, `shows_initials()`.
  - `recipients::{split(text) -> (Vec<MailboxAddress>, String), try_parse(text) -> Option<MailboxAddress>, join(pills: &[MailboxAddress], rest: &str) -> String, same_addresses(a, b) -> bool, format_recipient(m: &MailboxAddress) -> String, marks(tips: &[RecipientMailTips], message_bytes: i64) -> HashMap<String, RecipientMark>}` (anahtar küçük harfli adres).
  - `recipients::RecipientField { pub pills: Vec<RecipientPill>, pub typing: String }`: kutunun durumu, tuş kuralları burada.
    - `from_value(text) -> Self`, `value() -> String` (C# `Value`).
    - `type_text(&mut self, text: &str)`: `;` içeren metin, `;`'e kadar olan her parçayı etiket yapar (`from_text`; adres değilse uyarı renginde metin etiketi), kalan `typing` olur.
    - `commit(&mut self) -> bool`: Enter; `typing` tek bir adres ise etiket olur (aynı adres varsa eklenmez), değilse hiçbir şey olmaz.
    - `backspace(&mut self) -> bool`: `typing` boşsa son etiket gider.
    - `remove(&mut self, index: usize)`, `add(&mut self, address: MailboxAddress)` (öneriden; aynı adres eklenmez; `typing` temizlenir).
    - `apply_marks(&mut self, marks: &HashMap<String, RecipientMark>)`, `set_name(&mut self, address: &str, name: &str) -> bool`.
  - `mail_tips::{MAX_LINES: usize = 5, LARGE_AUDIENCE: i32 = 25, lines<Tz: TimeZone>(tips: &[RecipientMailTips], recipients: &[MailboxAddress], message_bytes: i64, zone: &Tz) -> Vec<String>}` (otomatik yanıt 160 karakterde "…" ile kesilir; bitiş günü `mail_format::day_month`).
  - `reminder::{find(subject: &str, html: &str, signature_html: &str) -> Option<String>, AttachmentChoice { AddAttachment, SendAnyway, Cancel }}`.
  - `emoji::{RECENT_COUNT: usize = 8, COMMON: [&str; 32], ordered(recent: &[String]) -> Vec<String>, picked(recent: &[String], emoji: &str) -> Vec<String>}`.

- [ ] **Step 1:** C# testlerini taşı; ek olarak `a_name_with_a_comma_survives_pills_and_back` (Review Focus 4: `"\"Yılmaz, Ali\" <ali@x.com>; ALI@x.com; ayse@x.com"` → iki etiket, adı `Yılmaz, Ali`; `value()` yeniden ayrıştırılınca aynı iki adres), `typing_a_semicolon_makes_pills_and_keeps_the_rest` (`type_text("ali@x.com; ayse")` → bir etiket, `typing == "ayse"`), `enter_makes_a_pill_only_of_an_address` (`"ayse"` → false, `"ayse@x.com"` → true), `backspace_removes_the_last_pill_only_when_nothing_is_typed`, `a_word_that_is_no_address_becomes_a_warned_pill_when_ended` (`type_text("ayse;")` → `has_warning()`), `a_found_name_replaces_only_a_bare_address` (`set_name` adı olan etikete dokunmaz).
- [ ] **Step 2:** Düştüğünü gör. `cargo test -p postaci-core compose::recipients compose::mail_tips compose::reminder compose::emoji`
- [ ] **Step 3:** Taşı.
- [ ] **Step 4:** Geçtiğini gör.
- [ ] **Step 5: Kaydet.** `postaci-core: alıcı etiketleri, MailTips metni, ek hatırlatması ve ifade kutusu`

### Task 4: `ComposeViewModel`: alanlar, başlık, ekler, MailTips

**Files:**
- Create: `crates/postaci-core/src/compose/view_model.rs`
- Kaynak: `ComposeViewModel.cs` (kurucu, `ForDraft`, alanlar, `WindowTitle`, `OffersCopies`, MailTips zamanlaması, `FieldsKey`/`HasFieldChanges`, ek koleksiyonları, `OriginalFiles`, `AddOriginalAttachmentsAsync`, `SuggestRecipientsAsync`, `FindNameAsync`)
- Test: modül içi; C# `HelperTests.ReplyAll_prefill_excludes_own_address_and_prefixes_subject`, `ViewModelBehaviourTests.New_message_starts_with_html_signature_or_converted_legacy_signature`, `ComposeWindowStateTests` (4), `FeatureTests.Cc_and_Bcc_rows_show_when_chosen_or_filled`, `FeatureTests.Editing_a_draft_prefills_fields_and_existing_attachments`, `MailTipsTests.{Shows_the_warnings_for_the_recipients, The_same_recipients_are_not_asked_again, No_recipients_no_warnings_and_errors_stay_quiet}`, `PersonAndForwardTests.A_reply_can_take_the_original_attachments_along`

**Interfaces:**
- Consumes: Task 2, 3; `MailSession`; `Model<S>`.
- Produces:
  - `pub enum ComposeTarget { New, Reply(MailDetail), ReplyAll(MailDetail), Forward(MailDetail) }` (C#'taki "yanıt özgün ileti ister" denetimi türle sağlanır).
  - `ComposeViewModel::new(session: Arc<MailSession>, target: ComposeTarget) -> ComposeViewModel`, `ComposeViewModel::for_draft(session, draft: MailDetail) -> ComposeViewModel`. Klonlamak paylaşır (`Arc<Inner>`).
  - `state(&self) -> &Model<ComposeState>`, `events(&self) -> broadcast::Receiver<ComposeEvent>`, `initial_html(&self) -> String`.
  - `ComposeState { mode, is_editing_draft, to, cc, bcc, subject, show_cc, show_bcc, is_high_importance, is_busy, is_loading_original, error_message: Option<String>, info_message: Option<String>, mail_tips: Vec<String>, recipient_marks: HashMap<String, RecipientMark>, attachments: Vec<OutgoingAttachment>, existing_attachments: Vec<AttachmentInfo>, original_summary: String, is_response: bool, original_files: usize }` ve `window_title()`, `offers_copies()`, `offers_both_copies()`, `mail_tips_text()`, `attachments_size_text()`, `has_any_attachments()`, `attachments_header()`, `shows_attachment_area()`, `can_add_original_attachments()`, `add_original_attachments_text()`.
  - `ComposeEvent { BodyReplaced(String), Sent, DraftSaved, AttachRequested, PasswordRefused }` (Clone, Debug, PartialEq).
  - `set_to(&self, text)`, `set_cc`, `set_bcc` (dolu Bilgi/Gizli satırını gösterir; MailTips'i 800 ms sonra ister), `set_subject`, `set_high_importance(bool)`, `show_cc()`, `show_bcc()`, `set_check_recipients(bool)`, `refresh_mail_tips(&self).await`.
  - `mark_fields_saved(&self)`, `has_field_changes(&self) -> bool`, `has_attachment_changes(&self) -> bool`.
  - `add_attachment(&self, file_name: &str, content: Vec<u8>)`, `attach_failed(&self, file_name: &str, error: &std::io::Error)` (`Compose_AttachFailed`; ad ve `io::ErrorKind`'in metni, yol değil), `remove_attachment(&self, index: usize)`, `remove_existing_attachment(&self, id: &str)`, `add_original_attachments(&self).await`.
  - `pub enum Picture { Inline(String), Attached }`; `picture(&self, file_name: &str, content: Vec<u8>) -> Picture`: `MAX_INLINE_PICTURE_BYTES`'tan büyükse dosya eki olarak eklenir (`Attached`), değilse `data_uri` döner.
  - `suggest_recipients(&self, field_text: &str).await -> Vec<MailboxAddress>` (son parça 2 harften kısa ya da `@` içeriyorsa boş; hata boş), `find_name(&self, address: &str).await -> Option<String>`.

- [ ] **Step 1:** C# testlerini taşı; ek olarak `a_picture_over_ten_megabytes_goes_as_a_file` (Review Focus 3: 10 MB + 1 bayt → `Picture::Attached`, `attachments` bir artar; tam 10 MB → `Inline`), `an_unreadable_file_is_reported_by_name` (Review Focus 3: `attach_failed("rapor.pdf", PermissionDenied)` → `error_message` `rapor.pdf` içerir, ekler değişmez), `the_window_title_follows_the_subject` (`Yanıtla – Konu`; konu boşken yalnız `Yanıtla`), `replying_to_yourself_keeps_you_as_the_recipient` (Yanıtla'da kendi adresin `From` ise Kime'de kalır; Tümünü yanıtla'da To/Cc'den çıkarılır), `forward_prefix_is_not_doubled` (`"İLT: x"` → değişmez, `"fw: x"` → değişmez).
- [ ] **Step 2:** Düştüğünü gör. `cargo test -p postaci-core compose::view_model`
- [ ] **Step 3:** Taşı.
- [ ] **Step 4:** Geçtiğini gör.
- [ ] **Step 5: Kaydet.** `postaci-core: yazma görünüm modeli: alanlar, ekler ve alıcı uyarıları`

### Task 5: `ComposeViewModel`: hazırlık, kaydetme, gönderme, vazgeçme

**Files:**
- Modify: `crates/postaci-core/src/compose/view_model.rs`
- Kaynak: `ComposeViewModel.cs` (`PrepareAsync`, `DiscardAsync`, `DeleteAutoDraftAsync`, `SendAsync`, `SaveDraftAsync`, `ReloadDraftAsync`, `KeepNewPictures`, `RememberInlineAttachments`, `ToEditorHtmlAsync`, `FromEditorHtml`, `BuildMessageAsync`, `RunAsync`)
- Test: modül içi; C# `FeatureTests.{Compose_saves_once_then_updates_the_same_draft, Saving_a_reply_loads_the_quoted_original_into_the_editor, Pasted_pictures_become_inline_attachments, A_picture_is_attached_once_and_removed_from_the_draft_with_its_image}`, `PersonAndForwardTests.{Forward_loads_the_original_with_images_and_attachments_into_the_editor, A_second_send_while_the_first_is_preparing_is_ignored, Sending_restores_cid_images_and_the_original_styles, Discarding_removes_the_automatic_draft_but_a_saved_one_stays}`, `AttachmentReminderTests.{Cancel_keeps_the_message, Add_attachment_asks_the_window_and_does_not_send, Send_anyway_sends, Not_asked_with_an_attachment_or_when_turned_off}`

**Interfaces:**
- Consumes: Task 4; `EwsClient::{send, save_draft, get_item, get_attachment, delete_items}`; `mail::main::{Confirmation, ConfirmFn}`.
- Produces:
  - `pub type BodyReaderFn = Arc<dyn Fn() -> Pin<Box<dyn Future<Output = String> + Send>> + Send + Sync>`; `set_read_body(&self, f: BodyReaderFn)` (yoksa `initial_html` kullanılır).
  - `pub type AskAttachmentFn = Arc<dyn Fn(String) -> Pin<Box<dyn Future<Output = AttachmentChoice> + Send>> + Send + Sync>`; `set_ask_attachment(&self, f)`, `set_confirm(&self, f: ConfirmFn)` (konusuz gönderme: `Compose_NoSubjectTitle`, `Compose_NoSubjectQuestion`, `Compose_SendAnyway`).
  - `prepare(&self).await`, `send(&self).await`, `save_draft(&self).await -> bool` (kaydedildiyse true), `discard(&self).await`.
  - `can_close(&self) -> bool`: gönderme ya da kaydetme sürerken (`is_busy` ya da gönderme başlamış) false.
  - "Taslak kaydedildi · 17:52": `Compose_DraftSavedAt` + `mail_format::short_time(session.clock.now())`.
  - Hata: `EwsError::PasswordRefused` → `error_message` `error_text::describe` ile ve `ComposeEvent::PasswordRefused` bir kez; yeniden denenmez. Öteki hatalar yalnız `error_message`'a.

- [ ] **Step 1:** C# testlerini taşı; ek olarak `closing_while_a_send_is_under_way_is_refused_and_keeps_the_draft` (Review Focus 2: `SendItem`'ın yanıtı bekletilen bir yanıtla; bu arada `can_close()` false; o sırada `discard()` çağrılırsa `DeleteItem` gönderilmez; yanıt gelince `Sent` olayı), `a_failed_send_can_be_tried_again` (ilk `send` hata, ikinci istek gider), `draft_saved_time_uses_the_session_clock` (sabit saat 17:52 → `info_message == "Taslak kaydedildi · 17:52"`), `a_new_message_without_attachments_goes_in_one_request` (yalnız `CreateItem`, `MessageDisposition="SendAndSaveCopy"`).
- [ ] **Step 2:** Düştüğünü gör. `cargo test -p postaci-core compose::view_model`
- [ ] **Step 3:** Taşı.
- [ ] **Step 4:** Geçtiğini gör.
- [ ] **Step 5: Kaydet.** `postaci-core: yazma görünüm modeli: taslak, gönderme, vazgeçme ve satır içi resimler`

### Task 6: Posta sayfasından yazma penceresi isteği

**Files:**
- Modify: `crates/postaci-core/src/mail/main.rs`, `crates/postaci-core/src/mail/list.rs`
- Kaynak: `MainViewModel.cs` (`NewMail`, `Reply`, `ReplyAll`, `Forward`, `EditDraft`, `CanRespond`, `CanEditDraft`, `RequestCompose`, `RefreshDraftsIfShown`)
- Test: modül içi

**Interfaces:**
- Consumes: Task 4, 5; Aşama 2'deki `MailState::is_drafts_folder()`, `connection.rs`'teki `password_refused()` (`pub(super)`; `main.rs` içinden çağrılır).
- Produces:
  - `MainViewModel::{new_mail(&self) -> ComposeViewModel, reply(&self) -> Option<ComposeViewModel>, reply_all(..), forward(..), edit_draft(&self) -> Option<ComposeViewModel>}` (açık ileti yoksa ya da Taslaklar dışında `edit_draft` için `None`).
  - `MailState::{can_respond(&self) -> bool, can_edit_draft(&self) -> bool}`.
  - Her yazma görünüm modelinin olayları sayfaca izlenir: `Sent` ve `DraftSaved` → Taslaklar açıksa ve liste yüklenmiyor, arama yoksa liste baştan yüklenir; `PasswordRefused` → `password_refused()`.

- [ ] **Step 1: Testleri yaz.** `replying_starts_from_the_open_message` (açık iletinin `item_id`'si `reference_item_id` olur, Kime gönderen), `nothing_to_reply_to_without_an_open_message` (`reply()` `None`, `can_respond()` false), `edit_draft_only_in_drafts`, `saving_a_draft_refreshes_the_drafts_folder_when_shown` (Taslaklar seçiliyken `save_draft` sonrası `FindItem` bir kez daha gider; Gelen Kutusu seçiliyken gitmez), `a_refused_password_while_sending_signs_out_once` (Review Focus 5: `SendItem` 401 → `MailEvent::PasswordRefused` bir kez; yazma penceresinin `error_message`'ı dolu; başka istek gitmez).
- [ ] **Step 2:** Düştüğünü gör. `cargo test -p postaci-core mail::main`
- [ ] **Step 3:** Yaz.
- [ ] **Step 4:** Geçtiğini gör.
- [ ] **Step 5: Kaydet.** `postaci-core: posta sayfasından yeni ileti, yanıt, iletme ve taslak düzenleme`

### Task 7: Demo posta kutusunda yazma

**Files:**
- Modify: `crates/postaci-demo/src/{transport,mailbox,text}.rs`, `crates/postaci-app/src/session.rs` (demo imzası)
- Kaynak: `DemoEwsHandler.cs` (`CreateDraft`, `Quoted`, `CreateAttachments`, `SendDraft`, `DeleteAttachment`, `MailTips`), `DemoMailbox.cs` (`AutoReplies`)
- Test: modül içi; C# `DemoMailboxTests.A_forward_draft_keeps_the_original_and_its_files`

**Interfaces:**
- Produces:
  - `DemoTransport` şu işlemleri yanıtlar: `CreateItem` (`Message`: `SaveOnly` → Taslaklar, `SendAndSaveCopy` → Gönderilmiş Öğeler; `ReplyToItem`/`ReplyAllToItem`/`ForwardItem` → özgün iletinin konuşmasında, C# `Quoted` biçiminde alıntılı taslak; iletmede özgünün ekleri), `UpdateItem`'da taslak alanları (`item:Subject`, `item:Body`, `message:ToRecipients`, `message:CcRecipients`, `message:BccRecipients`, `item:Importance`; okundu işareti eskisi gibi), `SendItem` (taslak → Gönderilmiş Öğeler), `CreateAttachment`, `DeleteAttachment`, `GetMailTips` (bir kişide otomatik yanıt, şirket dışı alan adına `ExternalMemberCount=1`, gruplarda üye sayısı).
  - `DemoMailbox::auto_replies: Vec<(DemoPerson, String, DateTime<FixedOffset>)>` (bir kişi, Türkçe ve İngilizce metin).
  - `postaci_demo::signature_html(lang: Lang) -> String`; `session.rs` demo kipinde `signature_html` boşsa bunu koyar (dosyaya yazmadan).

- [ ] **Step 1:** C# testini taşı; ek olarak `a_sent_new_message_lands_in_sent_items` (`ComposeViewModel` + `DemoTransport` ile yeni ileti gönder → Gönderilmiş Öğeler'de, Taslaklar'da değil), `a_reply_draft_quotes_the_original` (`prepare()` sonrası `BodyReplaced` olayının HTML'i özgünün konusunu içerir), `a_saved_draft_keeps_its_changed_fields` (kaydet, konuyu değiştir, yeniden kaydet → `GetItem` yeni konu), `the_demo_warns_about_an_automatic_reply` (o kişiye `refresh_mail_tips` → bir satır, etiketi `Warning`).
- [ ] **Step 2:** Düştüğünü gör. `cargo test -p postaci-demo`
- [ ] **Step 3:** Yaz.
- [ ] **Step 4:** Geçtiğini gör.
- [ ] **Step 5: Kaydet.** `postaci-demo: taslak, yanıt, iletme, gönderme, ekler ve alıcı uyarıları`

### Task 8: Düzenleyici bileşeni

**Files:**
- Modify: `crates/postaci-app/src/compose/editor.rs`, `crates/postaci-app/assets/{editor.js,app.css}`
- Create: `crates/postaci-app/src/compose/dialogs.rs`
- Kaynak: `HtmlEditor.cs` (araç çubuğu sırası, renk ve boyut menüleri, bağlantı iletişim kutusu, ifade kutusu, ayırıcılar)

**Interfaces:**
- Consumes: Task 1 (seçilen yol), Task 2 (`TEXT_COLORS`, `TEXT_SIZES`, `link_target`, `font_stack`, `DEFAULT_COMPOSE_FONT`), Task 3 (`emoji`), Task 4 (`Picture`).
- Produces:
  - `#[component] Editor(handle: EditorHandle, on_event: EventHandler<EditorEvent>) -> Element`: araç çubuğu (Kalın, İtalik, Altı çizili, Renk ▾, Boyut ▾, ayırıcı, Madde işaretli liste, Numaralı liste "1.", Bağlantı, Resim, İfade, ayırıcı, Biçimlendirmeyi temizle; her düğmede `title` ve `aria-label` metni) ve çerçeve tek kart.
  - `EditorHandle` (Clone): `get_html(&self).await -> String`, `set_html(&self, html: &str)`, `focus_start(&self)`, `insert_image(&self, data_uri: &str)`, `insert_text(&self, text: &str)`; Rust tarafı `eval` kanalının sarmalayıcısı.
  - `dialogs::{LinkDialog, ChoiceDialog}`: `ChoiceDialog { title, text, primary, secondary: Option<String>, on_answer: EventHandler<Choice> }`, `Choice { Primary, Secondary, Cancel }`; Enter birincil (C#'ta varsayılan düğme), Escape Vazgeç.
  - Resim düğmesi: `rfd` ile `.png .jpg .jpeg .gif .bmp .webp`; `ComposeViewModel::picture` `Inline` dönerse `insert_image`. Yapıştırılan resim (`paste_image` olayı) aynı yoldan.
  - İfade kutusu: `emoji::ordered(prefs.recent_emojis)`, 8 sütun; seçince `insert_text`, `recent_emojis = emoji::picked(..)` ve tercihler kaydedilir; açılınca ilk ifade odakta, ok tuşları ve Enter çalışır; "Windows + ." satırı yok (Kapsam).
  - Koyu tema ve yazı tipi: `editor::document`'a app koyu ise `prefs.dark_message_bodies` ve renk setinin koyu `messageBackground`'u; `font_stack(prefs.compose_font_family, DEFAULT_COMPOSE_FONT)`, `prefs.compose_font_size`.

- [ ] **Step 1: Testleri yaz.** `lib.rs`'teki `rule`/`px` yardımcılarıyla: `the_editor_toolbar_and_frame_are_one_card` (`.editor` kenarlık ve köşe yarıçapı var, `.editor-bar` alt kenarlığı var), `the_style_sheet_and_the_editor_script_carry_no_colors` (`APP_CSS` ve `editor::BRIDGE_JS` içinde `#[0-9a-fA-F]{3,8}\b` ve `rgba?(` yok; bugün `app.css`'te yok, bu test bunu korur).
- [ ] **Step 2:** Düştüğünü gör. `cargo test -p postaci-app`
- [ ] **Step 3:** Yaz.
- [ ] **Step 4:** Geçtiğini gör; `examples/editor_probe.rs` yeniden çalıştırılır, çıkış 0.
- [ ] **Step 5: Kaydet.** `postaci-app: biçimli düzenleyici, araç çubuğu, bağlantı ve ifade kutusu`

### Task 9: Alıcı kutusu bileşeni

**Files:**
- Create: `crates/postaci-app/src/compose/recipient_box.rs`
- Modify: `crates/postaci-app/assets/app.css`
- Kaynak: `RecipientBox.xaml` (etiket şablonu: 20 px avatar ya da küre, ad, ✕; öneri şablonu: ad ve altında adres; sonda "Bilgi · Gizli")

**Interfaces:**
- Consumes: Task 3 (`RecipientField`), Task 4 (`suggest_recipients`, `find_name`, `recipient_marks`), Aşama 2'nin avatar yardımcıları (`format::avatar::{initials, color_index}`) ve `Icon`.
- Produces: `pub enum RecipientKind { To, Cc, Bcc }`; `#[component] RecipientBox(compose: Shared<ComposeViewModel>, kind: RecipientKind, label: String, placeholder: Option<String>, trailing: Option<Element>) -> Element`. Değeri `ComposeState`'in `to`/`cc`/`bcc`'sinden okur, her değişikliği `set_to`/`set_cc`/`set_bcc` ile yazar; işaretler `recipient_marks`'tan. Davranış:
  - Etiket: `shows_initials()` ise baş harf avatarı (renk `--avatar-N`), `is_external()` ise küre simgesi, `has_warning()` ise uyarı dolgusu (paletteki `warningBackground`/`warningText`: `var(--warning-background)`, `var(--warning-text)`); `title` adres; ✕ düğmesi `aria-label` `Common_Remove`.
  - Klavye: `;` ve Enter `RecipientField::{type_text, commit}`; boş kutuda Backspace `backspace`; öneri listesi açıkken ↑/↓ seçer, Enter seçileni `add` eder, Escape kapatır.
  - Öneriler: yazma 300 ms durunca `suggest_recipients`; son gelen kazanır; zaten etiket olan adresler listelenmez.
  - Adres olarak yazılan etiket için bir kez `find_name`; etiket bu arada silindiyse yok sayılır.
  - Etikete tıklamak bir şey yapmaz (Aşama 5).

- [ ] **Step 1: Testleri yaz.** `app.css` kuralları: `recipient_avatars_are_20_px` (`.pill .av` genişlik ve yükseklik 20), `a_warned_pill_takes_the_warning_colors` (`.pill.warn` `var(--warning-background)` ve `var(--warning-text)` kullanır).
- [ ] **Step 2:** Düştüğünü gör. `cargo test -p postaci-app`
- [ ] **Step 3:** Yaz.
- [ ] **Step 4:** Geçtiğini gör.
- [ ] **Step 5: Kaydet.** `postaci-app: alıcı kutusu: etiketler, öneriler ve uyarı rengi`

### Task 10: Yazma penceresi

**Files:**
- Create: `crates/postaci-app/src/compose/{window,view}.rs`
- Modify: `crates/postaci-app/src/compose/mod.rs`, `crates/postaci-app/src/titlebar.rs` (`on_close: Option<EventHandler<()>>`; yoksa eskisi gibi kapatır), `crates/postaci-app/assets/app.css`, `crates/postaci-app/examples/preview.rs` (`compose` sayfası)
- Kaynak: `ComposeView.xaml`, `ComposeView.xaml.cs`, `ComposeWindow.cs`

**Interfaces:**
- Consumes: Task 4–5, 8, 9; `TitleBar`, `ThemeRoot`, `ResizeEdges`, `font::font_face_css`, `APP_CSS`, `Startup`.
- Produces:
  - `compose::open(compose: ComposeViewModel)`: `window().new_window(VirtualDom::new_with_props(ComposeApp, …), Config)`; 920×760, en küçük 720×480, `with_decorations(prefs.system_title_bar)`, aynı `custom_head`, bağlam menüsü kapalı, `postaci` protokolü yok, gezinme işleyicisi Dioxus'un kendi sayfası dışındaki her adresi reddeder.
  - Kapatma: pencere `WindowCloseBehaviour::WindowHides` ile açılır; kendi başlık çubuğunun kapatma düğmesi ve sistemin `CloseRequested`'ı (`use_wry_event_handler`; pencere görünür kalır) aynı yola girer: `can_close()` false ise hiçbir şey olmaz; değişiklik varsa (`has_field_changes`, `has_attachment_changes`, düzenleyicinin HTML'i son kayıttan farklı) `ChoiceDialog` (`Compose_DiscardTitle`, `Compose_DiscardQuestion`, `Compose_SaveAsDraft`, `Compose_DontSave`, `Common_Cancel`); Taslak olarak kaydet başarısızsa pencere açık kalır; sonra `discard()` ve `WindowCloses` + `close()`. `Sent` olayında sormadan kapanır.
  - Yerleşim (XAML sırası): başlık çubuğu (başlık `window_title()`, `set_title` ile pencereye de); araç çubuğu: Gönder (vurgu, `Ctrl+Enter`), ayırıcı, Dosya ekle, Taslak kaydet (`Ctrl+S`), Yüksek önem (açıkken ünlem kırmızı, dolgu hafif), sağda `info_message`; meşgulken ilerleme çubuğu; kapatılabilir hata şeridi; özgün yükleniyorken ilerleme çubuğu (`title` `Compose_LoadingOriginal`); alanlar ızgarası (Kime + sonunda "Bilgi · Gizli" bağlantıları `offers_*`'a göre, Bilgi, Gizli, MailTips şeridi `MailTips_Title` başlıklı ve kapatılamaz, Konu); düzenleyici + sürükleme katmanı ("Eklemek için bırakın", kesikli çerçeve `--accent`) + `is_response` iken "Özgün ileti gönderilince eklenecek · {özet}" satırı; ek alanı (`shows_attachment_area`): başlık, `can_add_original_attachments` iken bağlantı, "Bırakarak ekleyin" ipucu, mevcut ve yeni ekler 220 px kartlarda (dosya türü simgesi, ad, ✕: mevcutlarda `Compose_RemoveFromDraft`, yenilerde `Common_Remove`).
  - Açılış: alanlar doldurulur, `mark_fields_saved`, `set_check_recipients(true)`, `refresh_mail_tips`, düzenleyiciye `initial_html`; yanıt ya da taslaksa düzenleyici başına odak, değilse Kime; sonra `prepare()`; `BodyReplaced` düzenleyiciyi ve "kaydedilmiş HTML"i yeniler. Düzenleyici açılamazsa `Compose_EditorFailed`.
  - Dosya ekleme: `rfd` çoklu seçim; sürükle-bırak `ondragover`/`ondragleave`/`ondrop` + `e.files()`; okuma hatası `attach_failed`. `AttachRequested` olayı dosya seçiciyi açar. Ek hatırlatması `ChoiceDialog` (`Compose_AttachmentReminderTitle`, `Compose_AttachmentReminderText`, `Compose_AddAttachment`, `Compose_SendAnyway`, `Common_Cancel`), konusuz gönderme mevcut onay iletişim kutusu gibi.
  - `examples/preview.rs`: `compose light|dark <out> [reply|attachments|tips|error]` demo verisiyle.

- [ ] **Step 1: Testleri yaz.** `app.css` kuralları: `attachment_cards_are_220_px` (`.att-card` genişlik 220), `the_drop_overlay_is_dashed_in_the_accent` (`.drop-overlay` `dashed` ve `var(--accent)`), `compose_fields_are_8_px_apart`; `compose/window.rs`'te saf işlev `close_step(can_close: bool, changed: bool) -> CloseStep { Wait, Close, Ask }` ve testi `closing_asks_only_when_something_would_be_lost_and_waits_while_busy`.
- [ ] **Step 2:** Düştüğünü gör. `cargo test -p postaci-app`
- [ ] **Step 3:** Yaz.
- [ ] **Step 4:** Geçtiğini gör. Önizleme: `cargo run -q -p postaci-app --example preview -- compose light /tmp/c.html reply` ve `dark … attachments`, `tips`, `error`; Türkçe ve `POSTACI_LANG=en`; tarayıcı bölmesinde 1440×900'de XAML ile karşılaştır, farkları düzelt ya da `Ruling:` yaz.
- [ ] **Step 5: Kaydet.** `postaci-app: yazma penceresi: alanlar, ekler, kapatma ve kısayollar`

### Task 11: Posta sayfasındaki düğmeler ve kısayollar

**Files:**
- Modify: `crates/postaci-app/src/mail/{mod,reading,folders}.rs`
- Kaynak: `MailPage.xaml` (Yeni posta, Yanıtla, Tümünü yanıtla, İlet, Taslağı düzenle), `MailPage.xaml.cs` (kısayollar)

**Interfaces:**
- Consumes: Task 6 (`new_mail`, `reply`, …, `can_respond`, `can_edit_draft`), Task 10 (`compose::open`).
- Produces: düğmeler etkin, `disabled` yalnız `can_*` false iken; `MailCommand::{NewMail, Reply, ReplyAll, Forward}` (`Ctrl+N`, `Ctrl+R`, `Ctrl+Shift+R`, `Ctrl+F`) pencereyi açar; listede bir iletiye çift tıklamak `can_edit_draft()` ise "Taslağı düzenle" olur (C# `OnMessageDoubleTapped`), değilse bir şey yapmaz. `Print` devre dışı kalır (Kapsam).

- [ ] **Step 1: Testleri yaz.** `shortcuts.rs`'teki mevcut eşleme testleri değişmez; `mail/mod.rs`'te `run`'ın karar kısmı saf işleve çıkar: `compose_for(command, &MailState) -> Option<ComposeKind>` ve testi `shortcuts_open_compose_only_when_there_is_something_to_answer` (açık ileti yokken `Reply` → `None`, `NewMail` → her zaman).
- [ ] **Step 2:** Düştüğünü gör. `cargo test -p postaci-app`
- [ ] **Step 3:** Yaz.
- [ ] **Step 4:** Geçtiğini gör.
- [ ] **Step 5: Kaydet.** `postaci-app: posta sayfasından yazma penceresini açma`

### Task 12: Gerçek pencere, eşleşme tablosu, gerçek sunucu

**Files:**
- Modify: `docs/core-eslesme.md`, `docs/gelistirme.md` (Aşama 3 bölümü), `README.md` (durum tablosu, Yazdır notu)

- [ ] **Step 1: Eşleşme tablosu.** Bu aşamada taşınan her C# üyesi ve testi → Rust karşılığı → testi; "Aşama 3" diye bırakılmış satırların hepsi doldurulur ya da gerekçeli yeni aşamaya taşınır (Yazdır → Aşama 7, ifade kutusunun Windows satırı → "Linux'ta yok", kişi kartı → Aşama 5). Boş hücre yok.
- [ ] **Step 2: Gerçek pencere (`--demo`, WSLg).** `postaci --demo` açılır; şu sırayla elle denenir ve sonuçlar `docs/gelistirme.md`'ye geçti/kaldı olarak yazılır: Ctrl+N ile pencere açılıyor; Kime'ye ad yazınca öneri geliyor, ↓ + Enter etiket yapıyor, Backspace siliyor, `;` etiket yapıyor; otomatik yanıtlı kişide etiket uyarı renginde ve şerit çıkıyor; düzenleyicide yazı, Ctrl+B/I/U, renk, liste, bağlantı, ifade; bir resim yapıştırma ve resim ekleme; dosya sürükleyip bırakma; Ctrl+S "Taslak kaydedildi"; kapatırken soru; Yanıtla'da alıntı yükleniyor; gönderilen ileti Gönderilmiş Öğeler'de. Ekran görüntüsü yalnız demo penceresinden. Kalan her madde önce kırmızı bir testle gösterilip düzeltilir ya da (sınanamıyorsa) `Ruling:` ile yazılır.
- [ ] **Step 3: Görsel denetim.** Açık ve koyu temada, Türkçe ve İngilizce, yazma penceresinin önizlemeleri XAML ile karşılaştırılır.
- [ ] **Step 4: Gerçek sunucu (kullanıcı).** `docs/gelistirme.md`'ye kontrol listesi: kendine yeni ileti gönder (eksiz ve ekli), kendine gelen iletiyi yanıtla ve ilet, bir taslak kaydet sonra Taslaklar'dan açıp gönder, açılıp gönderilmeden kapatılan yanıtın taslağı silinmiş, kendi adresine MailTips isteği hata vermiyor. Yalnız geçti/kaldı ve süre yazılır; ileti içeriği, adres, konu yazılmaz.
- [ ] **Step 5: Kaydet.** `Belge: Aşama 3 eşleşme tablosu, gerçek pencere denetimi ve sunucu kontrol listesi`
