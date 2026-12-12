# Aşama 2: Kabuk, oturum açma, posta okuma — uygulama planı

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Postacı'yı Linux'ta açılıp kullanılabilir hâle getirmek: kendi başlık çubuğu ve gezinme çubuğuyla kabuk, oturum açma, posta sayfasının tamamı (klasörler, ileti listesi, konuşmalar, okuma bölmesi, arama, ekler, okundu/sil/taşı, geri al, anında yeni posta) ve Exchange'siz `--demo` kipi.

**Architecture:** Windows sürümünün üç katmanı korunur (tasarım 4.2, 5.1):
- `crates/postaci-core`: `ExchangeMail.ViewModels`'in posta kısmı ve metinler. Dioxus'a bağlı değil. Her görünüm modeli bir `Model<S>` (paylaşılan durum + değişiklik sayacı) tutar ve zaman uyumsuz yöntemlerle değişir; testler durumu doğrudan okur.
- `crates/postaci-demo`: `ExchangeMail.Demo`. Örnek posta kutusu ve onu yanıtlayan bir `Transport`.
- `crates/postaci-app`: Dioxus masaüstü arayüzü. Bileşenler `Model<S>`'i bir kanca (`use_model`) ile izler, kendi mantık kodu yoktur; mantık çekirdektedir.

Yön tek: `app → core → ews`, `app → demo → ews`.

**Tech Stack:** Rust stable, edition 2024, Dioxus 0.7 (desktop: Linux'ta WebKitGTK), tokio, serde + serde_json, regex, chrono. Masaüstü: `keyring` 3 (Secret Service), `ashpd` (renk şeması, OpenURI), `rfd` (XDG portal dosya iletişim kutusu).

**Spec:** [`docs/superpowers/specs/2026-12-10-postaci-linux-design.md`](../specs/2026-12-10-postaci-linux-design.md): bölüm 2, 3, 5.1–5.4, 6, 7.1–7.3, 7.8, 7.9, 8, 9 (Aşama 2), 10. Önceki aşamalar: [`2026-12-10-asama-0-deneme.md`](2026-12-10-asama-0-deneme.md), [`2026-12-11-asama-1-ews.md`](2026-12-11-asama-1-ews.md).

## Kapsam

**Bu aşamada:** tasarımın 7.1 (kabuk), 7.2 (oturum açma), 7.3 (posta) bölümleri ve 7.9'un anında yeni posta, sunucu meşgul ve bağlantı kopukken maddeleri; 7.8'in gezinme ve posta kısayolları; palet ve tema (6.1, 6.2, 6.3'ün okuma tarafı); `--demo`.

**Sonraki aşamalara kalanlar** (düğmesi bu aşamada görünür ama devre dışıdır; yerleşim değişmez):

| Ne | Aşama | Neden |
|---|---|---|
| Yanıtla, Tümünü yanıtla, İlet, Yeni posta, Taslağı düzenle | 3 | Yazma penceresini açarlar. |
| Yazdır (Ctrl+P) | 3 | Ayrı pencere ister (tasarım 5.4); pencere altyapısı yazma penceresiyle gelir. |
| Toplantı daveti kartı | 4 | Takvim görünüm modeline bağlı. Bu aşamada davet sıradan ileti gibi gösterilir. |
| Kişi kartı | 5 | Kişiler görünüm modeline bağlı. Adlar bu aşamada düz metindir. |
| Ayarlar sayfası, renk seti düzenleme, otomatik yanıt düzenleme | 6 | Tercihler bu aşamada okunur ve yazılır, düzenleyen ekran Aşama 6'dadır. |
| Bildirim, tepsi, rozet, oturum açılışında başlatma, tek örnek | 7 | Masaüstü uyumu. |

## Global Constraints

- **Kaynak:** Davranışın doğruluk kaynağı `D:\dev\code\ExchangeMail`, `deneme/duzen` dalı, `96d1e71` işlemesi: `src/ExchangeMail.ViewModels/*.cs`, `src/ExchangeMail.Demo/*.cs`, `src/ExchangeMail.App/Views/{ShellPage,LoginPage,MailPage}.xaml(.cs)`, `src/ExchangeMail.App/Helpers/*.cs`, `tests/ExchangeMail.Core.Tests/*.cs`. Yerleşim, sıra ve metin XAML'den gelir; tasarım özetle çelişirse XAML geçerlidir. Windows sürümü **çalıştırılmaz**: tek örneklidir ve açıksa kullanıcının gerçek posta kutusunu gösterir.
- **Dal:** `asama-2`. PR #2 (CI + README) birleştiyse `main`'den, birleşmediyse `asama-0`'ın ucundan açılır.
- **Çalışma alanı:** üç yeni crate `crates/` altında; kök `members = ["crates/*"]` değişmez. `spike/` dokunulmaz.
- **Katman kuralı:** `postaci-core`'da `dioxus` ya da masaüstü crate'i (keyring, ashpd, rfd) olmaz. Çekirdek bunları özelliklerle (trait) ister, `postaci-app` uygular.
- **Metinler:** Bütün arayüz metinleri `Strings.resx` / `Strings.en.resx`'ten aynı anahtarlarla gelir; kodda Türkçe ya da İngilizce arayüz metni yazılmaz. Testler Türkçe metinlerle doğrular (C#'taki `TestCulture` gibi).
- **Ölçüler (tasarım 6.1, 7.3):** başlık çubuğu 40 px; gezinme çubuğu açılınca 220 px; klasörler 260 px (180–480); liste 400 px (280–900); okuma bölmesi kalan alan; paneller arası 10 px; panel köşesi 16 px; `backdrop-filter: blur(22px) saturate(1.4)`; avatar listede 32 px, okuma bölmesinde 40 px; okunmamış noktası 8 px; ek kartı 240 px.
- **Palet:** her renk bir palet anahtarından gelir (tasarım 6.3). Kodda ve CSS'te renk değeri yazılmaz, `var(--anahtar)` kullanılır.
- **İleti gövdesi (tasarım 5.4):** `sandbox` ile betiksiz `<iframe srcdoc>`; CSP: betik yok, uzak resim yalnızca izin verilince; `cid:` ve ekler `postaci://` protokolünden; bağlantı tıklamaları varsayılan tarayıcıda açılır, çerçeve gezinmez.
- **Ağ:** Exchange dışında ağ isteği yok. Yazı tipi ve simgeler uygulamaya gömülüdür. Telemetri yok.
- **Parola:** diske düz metin yazılmaz; yalnızca sistem anahtarlığına ("Parolamı hatırla"). Günlüğe parola, adres, konu, gövde yazılmaz (tanılama günlüğü yalnızca işlem adı, durum, süre, hata türü).
- **Gerçek hesap:** yalnızca Task 16'da ve kullanıcının kendi girdiği parolayla. Ekran görüntüsü gerçek posta kutusundan alınmaz; görsel denetim `--demo` ile yapılır.
- **Testler:** ağa çıkmaz. Çekirdek testleri `postaci-ews`'in `fake` özelliğindeki `FakeEwsServer` ya da `postaci-demo`'nun `DemoTransport`'u ile çalışır. Zamana bağlı testler tokio'nun duraklatılmış saatiyle (`start_paused`).
- **Derleme:** `cargo test --workspace --all-targets` ve `cargo clippy --workspace --all-targets -- -D warnings` WSL'de ve CI'da geçer. Windows'ta çekirdek ve demo testleri de geçer (Aşama 1'deki VsDevCmd sarmalayıcısıyla).
- **Kayıt mesajları:** Türkçe, sonunda `Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>`.

### C# → Rust kuralları (bütün görevler için)

- Aşama 1'in kuralları geçerli (`XxxAsync` → `async fn xxx`, `record` → `struct`, snake_case).
- Görünüm modeli sınıflarının adı korunur: `MainViewModel`, `LoginViewModel`, `FolderViewModel`, `MessageItemViewModel`, `MessageDetailViewModel`, `AttachmentViewModel`. Eşleşme tablosunda ad adla bulunur.
- `[ObservableProperty] _foo` → durum yapısında `pub foo` alanı. Hesaplanan özellik (`public bool HasX => …`) → durum yapısında `pub fn has_x(&self) -> bool`.
- `[RelayCommand] FooAsync` → görünüm modelinde `pub async fn foo(&self)`; `CanExecute = nameof(CanFoo)` → `pub fn can_foo(&self) -> bool`.
- C# olayı (`event EventHandler<T> Connected`) → `pub fn events(&self) -> tokio::sync::broadcast::Receiver<XxxEvent>`.
- C#'ta `CancellationToken` ile "son gelen kazanır" yapılan yerler (klasör değiştirme, seçim, arama) Rust'ta nesil sayacıyla ya da `JoinHandle::abort` ile yapılır; eski işin yanıtı durumu değiştirmez.
- `DateTime.Now` kullanan yer `MailSession::clock` üstünden saati alır; biçimlendirme işlevleri `now`'ı parametre olarak alır.
- Bir C# testinin taşınması: aynı hazır yanıtlar, aynı doğrulamalar, Rust'ta snake_case ad. XAML'e ya da WinUI'ye özgü testler (`DesignTests`, `DesignGuidelineTests`, `AccessibleNameTests`, `AppStartupTests`) taşınmaz; eşleşme tablosunda "XAML'e özgü" diye işaretlenir.

## Review Focus

1. **Hızlı klasör ya da ileti değiştirme:** eski klasörün listesi ya da eski iletinin gövdesi geç gelirse ekrandakini ezmemeli. → Task 6, `a_late_answer_for_the_previous_folder_does_not_replace_the_list`, `a_late_body_for_the_previous_message_is_not_shown`.
2. **Kötü niyetli ya da bozuk ileti gövdesi:** `<script>`, `on*` öznitelikleri, `<meta http-equiv="refresh">`, `<form>`, `<base href>`, uzak `<img>`/CSS `url()`. Hiçbiri çalışmamalı, izin verilmeden uzak bir şey yüklenmemeli, çerçeve başka sayfaya gitmemeli. → Task 10, `a_hostile_body_runs_nothing_and_loads_nothing_remote`.
3. **Oturum açıkken parola sunucuda değişti:** ilk 401'de istemci kilitlenmeli; döngüye girmeden "parola reddedildi" gösterilip oturum açma ekranına dönülmeli; anahtarlıktaki parola tek başına yeniden denenmemeli. → Task 9, `a_refused_password_while_connected_stops_everything_and_asks_again`.
4. **Liste yenilenirken seçim:** akıştan yeni ileti gelince ya da "Daha fazla yükle"den sonra seçili ileti ve okuma bölmesi aynı kalmalı. → Task 9, `new_mail_arriving_keeps_the_selected_message`.
5. **Sunucudan gelen ek adları:** `../`, `/`, Windows'a yasak karakterler, boş ad, aynı adlı iki ek. Kaydedilen dosya seçilen klasörün dışına çıkmamalı, aynı adlar birbirini ezmemeli, ekli e-posta `.eml` olmalı. → Task 8, `attachment_file_names_stay_inside_the_folder_and_do_not_collide`.

---

### Task 1: `postaci-core` iskeleti ve metinler

**Files:**
- Create: `crates/postaci-core/Cargo.toml`, `crates/postaci-core/src/lib.rs`, `crates/postaci-core/src/strings/mod.rs`, `crates/postaci-core/src/strings/generated.rs` (üretilir, kayda girer)
- Create: `tools/gen-strings.ps1`
- Test: `crates/postaci-core/src/strings/mod.rs` içinde

**Interfaces:**
- Produces:
  - `pub enum S` (üretilir): resx'teki her anahtar için bir varyant, ad aynen (`Login_ServerFound`); `#[allow(non_camel_case_types)]`.
  - `pub enum Lang { Tr, En }`, `pub fn set_language(lang: Lang)`, `pub fn language() -> Lang`, `pub fn lang_from_preference(pref: &str, env_lang: Option<&str>) -> Lang` (`"tr"`/`"en"`; boşsa `LANG` `tr` ile başlıyorsa Türkçe, değilse İngilizce: C# `Loc` kuralı).
  - `pub fn text(s: S) -> &'static str`; `pub fn fmt(s: S, args: &[&dyn std::fmt::Display]) -> String` (`{0}`, `{1}` yer tutucuları; `{0:…}` biçimli olanlar C#'taki gibi çağıranda biçimlenip düz verilir).

- [ ] **Step 1: Üretme aracını yaz.** `tools/gen-strings.ps1 -Source D:\dev\code\ExchangeMail\src\ExchangeMail.Core\Localization`: iki resx'i okur, anahtarları sıralı birleşimle `generated.rs`'e yazar (`pub enum S`, `pub(crate) static TR: [&str; N]`, `pub(crate) static EN: [&str; N]`). Bir dosyada olmayan anahtar için öteki dosyadaki değer yazılır ve araç uyarı basar. Kaçış: Rust ham dizgesi (`r#"…"#`).
- [ ] **Step 2: Aracı çalıştır, `generated.rs`'i kaydet.** Beklenen: 716 civarı varyant, uyarı yok.
- [ ] **Step 3: Testleri yaz** (C# `LocalizationTests`'in taşınabilenleri):
  - `every_key_has_turkish_and_english_text`: her `S` için iki metin boş değil.
  - `placeholders_match_between_languages`: her anahtarda TR ve EN'deki `{n}` kümeleri aynı.
  - `fmt_fills_numbered_placeholders`: `fmt` iki yer tutuculu bir anahtarla doğru sırada doldurur.
  - `language_follows_preference_then_environment`: `("", Some("tr_TR.UTF-8")) → Tr`, `("", Some("de_DE")) → En`, `("en", Some("tr_TR")) → En`.
- [ ] **Step 4: Testleri çalıştır, `mod.rs` yazılmadan derleme hatasıyla düştüğünü gör; `mod.rs`'i yaz; geçtiğini gör.** `cargo test -p postaci-core strings`
- [ ] **Step 5: Kaydet.** `postaci-core: iskelet ve resx'ten üretilen metinler`

### Task 2: Biçimlendirme yardımcıları

**Files:**
- Create: `crates/postaci-core/src/format/{mod,mail_format,recipients,avatar,file_kind,groups}.rs`
- Kaynak: `MailFormat.cs` (`MailFormat`, `RecipientParser`), `AvatarColor.cs`, `FileKind.cs`, `MessageGroups.cs`, `AccessibleText.cs`
- Test: modül içi testler; C# `HelperTests`, `MessageGroupsTests`, `MessageListPolishTests`, `EmptyListTests`'in biçimlendirmeye ait olanları

**Interfaces:**
- Consumes: Task 1 `text`, `fmt`, `S`.
- Produces: `mail_format::*` (C# `MailFormat`'ın her genel yöntemi, `now: DateTime<Local>` alan sürümüyle), `recipients::parse(&str) -> Vec<MailboxAddress>`, `avatar::color_index(&str) -> usize` ve `avatar::initials(&str) -> String`, `file_kind::kind_of(name: &str, content_type: &str, is_item: bool) -> FileKind`, `groups::group_key(received: DateTime<Local>, now: DateTime<Local>) -> GroupKey` ve `groups::group_title(&GroupKey) -> String` (Bugün, Dün, Bu hafta, Geçen hafta, Bu ay, sonra "Ekim 2026").

- [ ] **Step 1:** C# testlerini taşı; her test aynı girdi ve beklenen metinle. Liste saati kuralı için ayrıca `list_time_shows_only_the_hour_today_and_yesterday`, `list_time_shows_day_and_hour_within_a_week`, `list_time_shows_short_date_after_a_week` (tasarım 7.3: bugün ve "Dün" başlığında yalnızca saat, 7 gün içinde gün ve saat, sonrası kısa tarih).
- [ ] **Step 2:** Çalıştır, düştüğünü gör. `cargo test -p postaci-core format`
- [ ] **Step 3:** Yöntemleri C#'tan taşı. Kültüre bağlı biçimler (ay adı, kısa tarih) `language()`'e göre: Türkçe `dd.MM.yyyy`, İngilizce `M/d/yyyy`, C#'taki `tr-TR`/`en-US` biçimleriyle aynı çıktı.
- [ ] **Step 4:** Geçtiğini gör.
- [ ] **Step 5: Kaydet.** `postaci-core: tarih, alıcı, avatar, dosya türü ve gün başlığı biçimleri`

### Task 3: Ayarlar, tercihler, oturum, saat, tanılama

**Files:**
- Create: `crates/postaci-core/src/{model,paths,settings,preferences,session,clock,diagnostics,app_info}.rs`
- Kaynak: `AccountSettings.cs` (`AccountSettings`, `ICredentialStore`, `MemoryCredentialStore`, `SettingsStore`, `MailSession`), `UserPreferences.cs`, `Diagnostics.cs`, `AppInfo.cs`, `DirectoryPhotos.cs`
- Test: modül içi testler

**Interfaces:**
- Produces:
  - `pub struct Model<S> { … }` (`Clone`, içte `Arc<Mutex<S>>` + `tokio::sync::watch::Sender<u64>`): `new(S)`, `read<R>(&self, f: impl FnOnce(&S) -> R) -> R`, `snapshot(&self) -> S where S: Clone`, `update(&self, f: impl FnOnce(&mut S))` (sayacı artırır), `subscribe(&self) -> watch::Receiver<u64>`. Kilit `await` boyunca tutulmaz.
  - `paths::config_dir() -> PathBuf` (`$XDG_CONFIG_HOME/postaci`, yoksa `~/.config/postaci`), `paths::state_dir()`, `paths::cache_dir()` (tasarım 5.2). Testler için hepsi `POSTACI_HOME` ortam değişkeni varsa onun altına iner.
  - `AccountSettings { email, user_name, ews_url, remember_password }` + `effective_user_name()`. `UseWindowsAuth` yok (Kerberos hedef dışı); JSON'da varsa yok sayılır.
  - `UserPreferences`: C#'taki bütün alanlar, aynı JSON adlarıyla (`serde(rename_all = "PascalCase")` C# varsayılanına göre doğrulanır), eksik alan varsayılanla.
  - `pub trait CredentialStore: Send + Sync { fn get_password(&self, user: &str) -> Option<SecretString>; fn save_password(&self, user: &str, password: &SecretString) -> Result<(), String>; fn remove_password(&self, user: &str); fn is_available(&self) -> bool; }` ve `MemoryCredentialStore`.
  - `SettingsStore::new(dir: PathBuf)`: `load`, `save`, `delete_account`, `load_preferences`, `save_preferences`; dosya adları C#'takiyle aynı.
  - `Clock` (`system()`, `fixed(DateTime<Local>)`, `now()`), `MailSession { client: EwsClient, account: AccountSettings, preferences: Model<UserPreferences>, clock: Clock, photos: DirectoryPhotos }`.
  - `diagnostics::log(op: &str, detail: &str)`: `state_dir()/postaci.log`, C#'taki boyut sınırı ve biçimle.

- [ ] **Step 1:** Testleri yaz: `model_update_notifies_subscribers`, `model_read_does_not_notify`, `settings_round_trip_through_json`, `a_windows_settings_file_with_use_windows_auth_still_loads`, `missing_preference_fields_take_defaults`, `effective_user_name_falls_back_to_email`, `memory_store_saves_and_removes`, `settings_never_contain_the_password` (kaydedilen dosyada parola dizgesi yok), C# `AppInfoTests`.
- [ ] **Step 2:** Düştüğünü gör. `cargo test -p postaci-core model settings preferences`
- [ ] **Step 3:** Taşı. `secrecy` (Aşama 1'deki sürüm) parolalar için.
- [ ] **Step 4:** Geçtiğini gör.
- [ ] **Step 5: Kaydet.** `postaci-core: gözlenebilir model, hesap ayarları, tercihler, oturum ve tanılama günlüğü`

### Task 4: Hata metinleri ve oturum açma

**Files:**
- Create: `crates/postaci-core/src/{error_text,login}.rs`
- Kaynak: `LoginViewModel.cs`, hata metni çevirisi (`ViewModels` içinde `EwsException` → `Strings` yapan yerler; `grep -rn "Strings.Error_\|Strings.Login_" src/ExchangeMail.ViewModels`)
- Test: modül içi; C# `LoginAuthChoiceTests`'in parola yoluna ait olanları, `FeatureTests`'teki oturum açma senaryoları

**Interfaces:**
- Produces:
  - `error_text::describe(e: &EwsError) -> String`: C#'taki metinlerle; `InputProblem` ve `Malformed` dahil her `EwsError` varyantı için bir metin.
  - `pub trait TransportFactory: Send + Sync { fn create(&self, creds: Credentials) -> Result<Arc<dyn Transport>, TransportError>; }` (gerçeği `HttpTransport`, testte sahte).
  - `LoginViewModel::new(store: SettingsStore, credentials: Arc<dyn CredentialStore>, transports: Arc<dyn TransportFactory>, clock: Clock)`; `state() -> &Model<LoginState>`; `async fn connect(&self)`, `fn cancel(&self)`, `fn can_auto_connect(&self) -> bool`, `events() -> Receiver<LoginEvent>` (`LoginEvent::Connected(Arc<MailSession>)`).
  - `LoginState`: C#'taki alanlar (`email`, `user_name`, `password`, `remember_password`, `show_server_field`, `ews_url`, `is_busy`, `connecting_text`, `error_message`, `password_error`, `server_error`, `is_finding_server`, `server_found`) ve hesaplananlar (`user_name_placeholder()`, `show_server_step()`, `server_step_text()`, `has_error()`). Windows oturumu seçimi yok.

- [ ] **Step 1:** Testleri yaz: her `EwsError` varyantı için `describe` metni boş değil ve C#'takiyle aynı (`refused_password_text_matches_windows` vb.); C# testlerinin taşınmışları; ayrıca `connect_finds_the_server_with_autodiscover_then_signs_in`, `a_refused_password_is_shown_under_the_password_field_and_not_retried`, `connect_with_remember_saves_the_password_only_in_the_store`, `an_unavailable_keyring_disables_remember_with_its_reason`, `cancel_stops_connecting_and_unlocks_the_fields`.
- [ ] **Step 2:** Düştüğünü gör. `cargo test -p postaci-core login error_text`
- [ ] **Step 3:** Taşı. Bağlanma akışı C#'taki sırayla: alan denetimi → (EWS adresi yoksa) Autodiscover → `get_folder_tree` ile deneme → başarıda ayarları ve (istenmişse) parolayı kaydet → `Connected`.
- [ ] **Step 4:** Geçtiğini gör.
- [ ] **Step 5: Kaydet.** `postaci-core: hata metinleri ve oturum açma`

### Task 5: Klasör ve ileti satırı modelleri

**Files:**
- Create: `crates/postaci-core/src/mail/{mod,items,folders}.rs`
- Kaynak: `ItemViewModels.cs` (`FolderViewModel`, `MessageItemViewModel`, `AttachmentViewModel`, `MessageDetailViewModel`), `MainViewModel.Folders.cs`, `StatusKind.cs`
- Test: modül içi; C# `FolderPaneTests`, `ViewModelBehaviourTests`'in satır modellerine ait olanları

**Interfaces:**
- Consumes: Task 2 biçimleri, Task 3 `MailSession`.
- Produces:
  - `FolderViewModel { id, display_name, depth, unread, total, well_known, has_children, is_expanded, … }` + C#'taki hesaplananlar (`unread_badge_is_muted()`: Taslaklar'da gri vb.).
  - `pub fn flatten_tree(tree: &[MailFolder], expanded: &HashSet<String>) -> Vec<FolderViewModel>`: derinliğe göre girintili düz liste, gizli klasörler yok (C# `MainViewModel.Folders`).
  - `MessageItemViewModel` (liste satırı: gönderen ya da Gönderilmiş Öğeler'de alıcı, konu, önizleme, saat metni, okunmamış, önem, ek, toplantı, konuşma sayısı, açık/kapalı, girinti), `MessageDetailViewModel` (okuma bölmesi), `AttachmentViewModel`.

- [ ] **Step 1:** C# testlerini taşı; ek olarak `hidden_system_folders_are_not_listed`, `children_of_a_collapsed_folder_are_not_listed`.
- [ ] **Step 2:** Düştüğünü gör. `cargo test -p postaci-core mail::items mail::folders`
- [ ] **Step 3:** Taşı.
- [ ] **Step 4:** Geçtiğini gör.
- [ ] **Step 5: Kaydet.** `postaci-core: klasör ağacı ve ileti satırı modelleri`

### Task 6: `MainViewModel`: liste, konuşmalar, seçim, okuma bölmesi

**Files:**
- Create: `crates/postaci-core/src/mail/{main,list,reading,cache}.rs`
- Kaynak: `MainViewModel.cs` (arama, taşıma ve bağlantı dışındaki her şey), `ReadingCache.cs`, `MessageGroups.cs` (gruplamanın listeye uygulanışı)
- Test: modül içi; C# `MainViewModelTests`, `ViewModelBehaviourTests`, `ReadingPaneTests`, `ReadingCacheTests`, `EmptyListTests`, `MessageListPolishTests`'in listeye ait olanları, `StreamingConversationTests`'in konuşma görünümüne ait olanları

**Interfaces:**
- Consumes: Task 3 `Model`, `MailSession`; Task 5 modelleri.
- Produces: `MainViewModel::new(session: Arc<MailSession>)`, `state() -> &Model<MailState>`, `events() -> Receiver<MailEvent>` (`ComposeRequested(ComposeRequest)`, `PasswordRefused`, `OpenAttachment`, …). Yöntemler C# komutlarının adlarıyla: `initialize`, `select_folder(id)`, `toggle_folder(id)`, `set_selection(&[String])`, `toggle_conversation(id)`, `load_more`, `refresh`, `clear_filters`, `set_filter(MailFilter, bool)`, `set_conversation_view(bool)`, `go_to_inbox`, `open_first_unread`, `download_attachment(&AttachmentViewModel) -> Result<AttachmentContent, EwsError>`. `MailState` C#'taki bütün gözlenebilir alanları ve hesaplananları taşır (`folders`, `selected_folder`, `groups`, `current`, `has_current`, `show_placeholder`, `is_loading`, `can_load_more`, `status_text`, `error_message`, `is_conversation_view`, `selection`, …).

- [ ] **Step 1:** C# testlerini taşı. Ek olarak (Review Focus 1): `a_late_answer_for_the_previous_folder_does_not_replace_the_list` (`FakeReply::After` ile ilk klasörün yanıtı geciktirilir, ikinci klasör seçilir; sonuçta liste ikinci klasörün), `a_late_body_for_the_previous_message_is_not_shown`. Okundu sayma üç kip için: `selecting_marks_read_when_mode_is_when_selected`, `after_delay_marks_read_only_if_still_selected` (duraklatılmış saatle), `never_mode_does_not_mark_read`, `a_read_receipt_request_is_not_answered_silently`.
- [ ] **Step 2:** Düştüğünü gör. `cargo test -p postaci-core mail::main`
- [ ] **Step 3:** Taşı. Liste 50'şer yüklenir; `ReadingCache` C#'taki sınırlarla (50 ileti, 40.000.000 karakter).
- [ ] **Step 4:** Geçtiğini gör.
- [ ] **Step 5: Kaydet.** `postaci-core: posta sayfası listesi, konuşmalar ve okuma bölmesi`

### Task 7: Arama ve süzgeçler

**Files:**
- Create: `crates/postaci-core/src/mail/search.rs`
- Kaynak: `SearchQuery.cs` (`MailFilter`, `SearchQuery`), `MergedSearch.cs`, `MainViewModel.Search.cs`
- Test: modül içi; C# `SearchAndMoveTests`'in aramaya ait olanları, `FeatureTests`'teki arama senaryoları

**Interfaces:**
- Consumes: Task 6 `MainViewModel`, `MailState`.
- Produces: `MailFilter` (Okunmamış, Ekli, Önemli), `search_query::build(text: &str, filters: &[MailFilter]) -> Option<String>` (AQS), `MergedSearch` (tüm klasör aramasında sonuçları birleştirir), `MainViewModel::search(text)`, `set_search_scope(SearchScope::{CurrentFolder, AllFolders})`, `clear_search()`; `MailState::active_query`, `search_text`, satırda klasör etiketi (tüm klasör sonuçlarında).

- [ ] **Step 1:** C# testlerini taşı; ek olarak `a_newer_search_replaces_an_older_slower_one`, `status_line_is_hidden_while_searching`.
- [ ] **Step 2:** Düştüğünü gör. `cargo test -p postaci-core mail::search`
- [ ] **Step 3:** Taşı.
- [ ] **Step 4:** Geçtiğini gör.
- [ ] **Step 5: Kaydet.** `postaci-core: sunucu tarafı arama ve süzgeçler`

### Task 8: Okundu, sil, taşı, geri al, ekler

**Files:**
- Create: `crates/postaci-core/src/mail/{actions,undo,move_targets,attachments}.rs`
- Kaynak: `MainViewModel.Move.cs`, `MainViewModel.cs`'teki okundu/silme yöntemleri, `UndoOffer.cs`, `MoveTargets.cs`
- Test: modül içi; C# `DeleteUndoTests`, `SearchAndMoveTests`'in taşımaya ait olanları

**Interfaces:**
- Consumes: Task 6.
- Produces: `MainViewModel::{toggle_read, mark_read, mark_unread, delete, move_to(folder_id), undo}` ve `can_*`; `drop_on_folder(ids: &[String], folder_id)` (sürükle-bırak); `UndoOffer` (`MailState::undo: Option<UndoOffer>`, C#'taki süreyle kendiliğinden kapanır); `move_targets::entries(folders, current) -> Vec<MoveEntry>`; `attachments::file_name_for(att: &AttachmentInfo, taken: &HashSet<String>) -> String` (ews `safe_file_name` + ekli e-postaya `.eml` + çakışmaya " (2)").

- [ ] **Step 1:** C# testlerini taşı; ek olarak: `deleting_in_deleted_items_asks_before_hard_delete` (onay olayı yayımlanır, onaysız silinmez), `undo_after_switching_folder_still_restores`, (Review Focus 5) `attachment_file_names_stay_inside_the_folder_and_do_not_collide`: `"../../x.txt"`, `"a/b.pdf"`, `"con:fig"`, `""`, iki kez `"rapor.pdf"`, ekli e-posta → beklenen adlar `x.txt` benzeri ayraçsız, ikinci `rapor (2).pdf`, `….eml`.
- [ ] **Step 2:** Düştüğünü gör. `cargo test -p postaci-core mail::actions mail::undo mail::attachments`
- [ ] **Step 3:** Taşı.
- [ ] **Step 4:** Geçtiğini gör.
- [ ] **Step 5: Kaydet.** `postaci-core: okundu, silme, taşıma, geri alma ve ek dosya adları`

### Task 9: Bağlantı, anında yeni posta, Gönder/Al, otomatik yanıt şeridi

**Files:**
- Create: `crates/postaci-core/src/mail/{connection,watcher}.rs`, `crates/postaci-core/src/auto_reply.rs`
- Kaynak: `MainViewModel.Connection.cs`, `MailboxWatcher.cs`, `MainViewModel.cs`'teki `BackgroundRefreshAsync`, `SendReceiveAsync`, `ConcernsMail`; `AutoReplyViewModel.cs`'in şerit kısmı (yükleme, `BannerText`, kapatma; düzenleme Aşama 6)
- Test: modül içi; C# `SpeedAndConnectionTests`, `StreamingConversationTests`'in akış ve bağlantıya ait olanları

**Interfaces:**
- Consumes: Task 6–8; `postaci-ews` akış işlemleri.
- Produces: `MainViewModel::{send_receive, reconnect, background_refresh}`, `MailState::{is_offline, offline_detail}`; `MailboxWatcher::start(client, on_events: impl Fn(Vec<MailboxEvent>))` (tasarım 7.9: akış 10 dakikada bir yenilenir; düşerse 15 sn'den 5 dk'ya artan aralıklarla yeniden denenir; yedek yoklama `UserPreferences`'teki aralıkla). `AutoReplyViewModel::new(session)`, `load()`, `state() -> &Model<AutoReplyState>` (`banner_text() -> Option<String>`), `turn_off()`.

- [ ] **Step 1:** C# testlerini taşı; ek olarak (Review Focus 3) `a_refused_password_while_connected_stops_everything_and_asks_again` (bağlıyken 401: istemci kilitlenir, `MailEvent::PasswordRefused` bir kez yayımlanır, izleyici durur, sonraki komutlar istek göndermez), (Review Focus 4) `new_mail_arriving_keeps_the_selected_message`, `load_more_keeps_the_selected_message`, `the_watcher_backs_off_from_15_seconds_to_5_minutes` (duraklatılmış saatle), `the_offline_strip_clears_when_the_server_answers_again`, C# testlerindeki otomatik yanıt şeridi senaryoları ve `turning_off_from_the_banner_disables_auto_reply_and_hides_the_banner`.
- [ ] **Step 2:** Düştüğünü gör. `cargo test -p postaci-core mail::connection mail::watcher auto_reply`
- [ ] **Step 3:** Taşı.
- [ ] **Step 4:** Geçtiğini gör.
- [ ] **Step 5: Kaydet.** `postaci-core: bağlantı durumu, akış izleyicisi, Gönder/Al ve otomatik yanıt şeridi`

### Task 10: İleti gövdesi ve palet

**Files:**
- Create: `crates/postaci-core/src/{message_html,theme}.rs`, `crates/postaci-core/assets/palettes/{buzul,lagun,kehribar,grafit}.json`
- Kaynak: `DarkMessageColors.cs`, `App/Helpers/HtmlViewer.cs`, `App/Helpers/WebViewTheme.cs`, `spike/ui-spike/src/body.rs`, `ViewModels/Theming/*` (ortak dokuz anahtarın varsayılanları), `mockups/posta-buzul.html` (`PAL`)
- Test: modül içi; C# `DarkMessageTests`, `ColorSetTests`'in okuma ve birleştirmeye ait olanları

**Interfaces:**
- Produces:
  - `message_html::prepare(body: &str, opts: &BodyOptions) -> String`: tam `srcdoc` belgesi. `BodyOptions { allow_remote: bool, dark: bool, light_background: bool, font_family: String, zoom: f32 }`. CSP ve `cid:` → `postaci://cid/<id>` dönüşümü burada. `has_remote_content(body) -> bool` uzak resim şeridi için.
  - `theme::Palette { name, light: HashMap<String, String>, dark: HashMap<String, String> }`, `theme::builtin() -> Vec<Palette>` (Buzul, Lagün, Kehribar, Grafit; mockup'taki değerler, kısa adlar tasarım 6.3'teki adlara çevrilmiş: `sel` → `selection`, `msgBg` → `messageBackground`, `msgText` → `messageText`), `theme::parse(json: &str) -> Result<Palette, String>` (eksik anahtar Buzul'dan, bilinmeyen yok sayılır), `theme::css_variables(p: &Palette, dark: bool, transparent: bool) -> String` (`--accent: #2f6bff;` …; saydamlık kapalıysa `--panel` = `panelSolid`).
  - "Yüksek karşıtlık" paleti tasarım 11.6'ya göre Aşama 6'da eklenir; bu görevde değil.

- [ ] **Step 1:** C# testlerini taşı; ek olarak (Review Focus 2) `a_hostile_body_runs_nothing_and_loads_nothing_remote`: gövdede `<script>`, `onload=`, `<meta http-equiv="refresh" content="0;url=https://x">`, `<form action=https://x>`, `<base href=https://x/>`, `<img src=https://x/a.png>`, `style="background:url(https://x/b.png)"` var; `allow_remote: false` ile çıktıda CSP `script-src 'none'`, `img-src` ve `style-src` uzak kaynaksız, `form-action 'none'`, `base-uri 'none'`, `meta refresh` etkisiz. `cid_images_are_served_from_the_app_protocol`, `a_palette_from_windows_with_only_nine_keys_opens`, `unknown_palette_keys_are_ignored`, `shared_nine_keys_stay_rrggbb`.
- [ ] **Step 2:** Düştüğünü gör. `cargo test -p postaci-core message_html theme`
- [ ] **Step 3:** Taşı.
- [ ] **Step 4:** Geçtiğini gör.
- [ ] **Step 5: Kaydet.** `postaci-core: güvenli ileti gövdesi, koyu ileti renkleri ve paletler`

### Task 11: `postaci-demo`

**Files:**
- Create: `crates/postaci-demo/Cargo.toml`, `crates/postaci-demo/src/{lib,mailbox,text,photo,transport,login}.rs`, `crates/postaci-demo/assets/` (C# demo verisinde gömülü dosya varsa)
- Kaynak: `src/ExchangeMail.Demo/*.cs`
- Test: modül içi; C# `DemoMailboxTests`, `DemoArrivalTests`

**Interfaces:**
- Consumes: `postaci-ews` `Transport`, `xml`; Task 1 `language()`.
- Produces: `DemoMailbox::new(lang: Lang, now: DateTime<Local>)`, `DemoTransport::new(mailbox) -> impl Transport` (C# `DemoEwsHandler`'ın posta, klasör, ek, arama, konuşma, akış, Autodiscover ve `ResolveNames` işlemleri; takvim ve kişi işlemleri kendi aşamalarında eklenir, şimdilik C#'taki "boş" yanıtları verir), `DemoOptions { offline_after: Option<Duration>, incoming_every: Option<Duration> }`, `DemoLogin` (C# `DemoLoginHandler`: `"yanlis"`/`"wrong"` parolası reddedilir).

- [ ] **Step 1:** C# testlerini taşı; ek olarak `demo_mailbox_works_through_main_view_model` (Task 6'nın `MainViewModel`'i `DemoTransport` ile açılır, Gelen Kutusu dolu gelir).
- [ ] **Step 2:** Düştüğünü gör. `cargo test -p postaci-demo`
- [ ] **Step 3:** Taşı. Demo metinleri `language()`'e göre (C# `DemoText`).
- [ ] **Step 4:** Geçtiğini gör.
- [ ] **Step 5: Kaydet.** `postaci-demo: örnek posta kutusu ve sahte EWS taşıyıcısı`

### Task 12: `postaci-app` iskeleti: pencere, başlık çubuğu, tema, varlıklar

**Files:**
- Create: `crates/postaci-app/Cargo.toml`, `crates/postaci-app/src/{main,args,window,titlebar,bind,theme,icons,desktop}.rs`, `crates/postaci-app/assets/{app.css,fonts/PlusJakartaSans-*.woff2,fonts/OFL.txt}`
- Modify: `.github/workflows/ci.yml` (WebKitGTK geliştirme paketleri: `libwebkit2gtk-4.1-dev libgtk-3-dev libxdo-dev libsoup-3.0-dev`)
- Kaynak: `spike/ui-spike/src/{titlebar,vlist,body,main}.rs`, `spike/ui-spike/assets/buzul.css`, `mockups/posta-buzul.html` (CSS ve Lucide yolları), `App/Helpers/{DemoMode,AppBackdrop,Palette,ColorSetApplier}.cs`

**Interfaces:**
- Consumes: Task 3 `Model`, Task 10 `theme`, Task 11 (özellik `demo`, varsayılan açık).
- Produces:
  - `bind::use_model<S: Clone + 'static>(m: &Model<S>) -> S`: `subscribe()`'ı izleyen bir görev bir sinyali tetikler, bileşen yeniden çizilir.
  - `args::Args` (C# `DemoMode` ile aynı seçenekler: `--demo`, `--demo-language=tr|en`, `--demo-theme=light|dark`, `--demo-login`, `--demo-offline`, `--demo-incoming=sn`). `--demo` ayarları `config_dir()/demo` altında tutar, gerçek hesaba dokunmaz.
  - `window::button_layout() -> ButtonLayout` (`gsettings get org.gnome.desktop.wm.preferences button-layout` okunur, okunamazsa sağda küçült, büyüt, kapat); `window::parse_button_layout(&str) -> ButtonLayout`.
  - `TitleBar`, `ResizeEdges` bileşenleri (spike'tan, 40 px; tercihte sistem başlık çubuğu seçiliyse pencere kenarlıklı açılır ve bu satır gizlenir).
  - `theme::ThemeRoot` bileşeni: `css_variables` çıktısını `:root`'a basar; sistem renk şeması `ashpd` ile izlenir.
  - `icons::Icon { name: &'static str, size: u32 }`: mockup'taki Lucide yollarından gömülü SVG.
  - `desktop::{open_uri(&str), save_file_dialog(suggested: &str) -> Option<PathBuf>, pick_folder() -> Option<PathBuf>, open_file(path)}`: OpenURI portalı, olmazsa `xdg-open`; dosya iletişim kutusu `rfd`'nin XDG portal arka ucuyla.
- Bağımlılıklar: `dioxus = { version = "0.7", features = ["desktop"] }`, `ashpd` (tokio), `rfd = { default-features = false, features = ["xdg-portal", "tokio"] }`, `keyring = { version = "3", features = ["async-secret-service", "tokio", "crypto-rust"] }`.
- **Yazı tipi dosyası:** Plus Jakarta Sans'ın OFL lisanslı woff2 dosyaları depoya bir kez eklenir. İndirme dış bir siteden dosya almak olduğu için **uygulayıcı önce kullanıcıdan izin ister** (dosya adı, kaynak, boyut). İzin yoksa `font-family` sistem yazı tipine düşer ve bu bir Ruling olarak kayda geçer.

- [ ] **Step 1:** Testleri yaz: `button_layout_parses_gnome_values` (`"appmenu:minimize,maximize,close"` → sağda üç düğme; `"close,minimize:"` → solda iki), `button_layout_defaults_when_unreadable`, `demo_arguments_parse_like_windows`.
- [ ] **Step 2:** Düştüğünü gör. `cargo test -p postaci-app`
- [ ] **Step 3:** Yaz. Pencere: kenarlıksız, saydam arka plan, başlangıç boyutu C#'takiyle aynı; `ThemeRoot` + Buzul zemini; boş bir içerik alanı.
- [ ] **Step 4:** Geçtiğini gör; WSL'de `cargo run -p postaci-app -- --demo` pencereyi açar, başlık çubuğuyla sürükleme, çift tıklayıp büyütme ve kenardan boyutlandırma çalışır. CI'ın geçtiğini gör.
- [ ] **Step 5: Kaydet.** `postaci-app: pencere, kendi başlık çubuğu, tema ve gömülü varlıklar`

### Task 13: Oturum açma ekranı, anahtarlık, kabuk

**Files:**
- Create: `crates/postaci-app/src/{keyring_store,pages/mod,pages/login,shell,shortcuts}.rs`
- Kaynak: `App/Views/LoginPage.xaml(.cs)`, `App/Views/ShellPage.xaml(.cs)`, `App/Services/CredentialManagerStore.cs`, `App/Helpers/Shortcuts.cs`

**Interfaces:**
- Consumes: Task 3 `CredentialStore`; Task 4 `LoginViewModel`; Task 6 `MainViewModel` (kabuk açılınca posta sayfası); Task 9 `AutoReplyViewModel`; Task 12 bileşenleri.
- Produces: `SecretServiceStore: CredentialStore` (`keyring`; servis adı `Postacı`, hesap kullanıcı adı; anahtarlık yoksa `is_available() == false` ve "Parolamı hatırla" devre dışı, nedeni yazılı); `LoginPage`; `Shell` (gezinme çubuğu: ☰ 220 px'e açılır, Posta Ctrl+1, Takvim Ctrl+2, Kişiler Ctrl+3, altta Ayarlar; Takvim/Kişiler/Ayarlar bu aşamada boş sayfa ve "sonraki aşama" yazısı değil, düğmeleri devre dışı); otomatik yanıt şeridi ("Otomatik yanıtlar … tarihine kadar gönderiliyor." ve "Kapat": `AutoReplyViewModel::turn_off`); `shortcuts::handle(event) -> Option<Command>` (tasarım 7.8 gezinme: Ctrl+1/2/3, Ctrl+Shift+I, F6, Shift+F6).

- [ ] **Step 1:** Testleri yaz: `shortcuts_map_like_windows` (C# `Shortcuts.cs`'teki her gezinme kısayolu doğru komuta), `f6_cycles_panes_forward_and_shift_f6_backward`.
- [ ] **Step 2:** Düştüğünü gör. `cargo test -p postaci-app shortcuts`
- [ ] **Step 3:** Yaz. Oturum açma kartı 460 px; alanlar, Caps Lock uyarısı, "Sunucu adresini elle gir", hata şeridi, ilerleme, Bağlan/Vazgeç XAML'deki sırayla. Kayıtlı hesap ve anahtarlıkta parola varsa C#'taki gibi kendiliğinden bağlanır.
- [ ] **Step 4:** Geçtiğini gör; `--demo --demo-login` ile oturum açma ekranı, `"yanlis"` parolasıyla hata, doğru parolayla kabuk açılır.
- [ ] **Step 5: Kaydet.** `postaci-app: oturum açma ekranı, sistem anahtarlığı ve kabuk`

### Task 14: Posta sayfası: klasörler ve ileti listesi

**Files:**
- Create: `crates/postaci-app/src/mail/{mod,columns,folders,list,row,vlist,undo_bar}.rs`
- Kaynak: `App/Views/MailPage.xaml(.cs)`, `App/Views/MailPage.Folders.cs`, `App/Controls/{UndoBar,MoveFolderPicker}.xaml.cs`, `App/Helpers/SearchMarks.cs`, `spike/ui-spike/src/vlist.rs`

**Interfaces:**
- Consumes: Task 6–9 `MainViewModel`, Task 2 biçimleri, Task 12 bileşenleri.
- Produces: `MailPage` bileşeni; `columns::clamp_width(w, min, max)` ve sütun genişliklerinin `UserPreferences`'e kaydı; `vlist::visible_range(scroll_top, viewport_h, row_h, len, overscan) -> Range<usize>` (spike'tan); `shortcuts`'a posta kısayolları (Ctrl+N, Ctrl+R, Ctrl+Shift+R, Ctrl+F, Ctrl+D / Del, Ctrl+Shift+V, Ctrl+Q, Ctrl+U, Ctrl+P, Ctrl+E, Ctrl+A, → / ←, Esc, F9, F5, Ctrl+Z).

- [ ] **Step 1:** Testleri yaz: `column_widths_are_clamped_to_their_limits` (260 → [180, 480], 400 → [280, 900]), `visible_range_*` (spike'taki testler), `mail_shortcuts_map_like_windows`.
- [ ] **Step 2:** Düştüğünü gör. `cargo test -p postaci-app mail`
- [ ] **Step 3:** Yaz. Klasör bölmesi (Yeni posta, Gönder/Al, hesap satırı, ağaç, okunmamış balonu, sıkı/rahat, bırakma hedefleri, "Bağlantı yok" şeridi). Liste (arama kutusu ve kapsam seçimi, süzgeç düğmeleri, başlık satırı, gün başlıkları, satırlar, konuşma açma, çoklu seçim ve seçme kipi, sürükleme, sanal kaydırma, iskelet satırlar, boş durum, "Daha fazla yükle", hata şeridi, geri al çubuğu, durum satırı). Yerleşim XAML'deki sırayla.
- [ ] **Step 4:** Geçtiğini gör; `--demo` ile her öğe görünür ve çalışır; 10.000 satırlık demo klasöründe kaydırma takılmaz (tasarım 8).
- [ ] **Step 5: Kaydet.** `postaci-app: posta sayfası klasör bölmesi ve ileti listesi`

### Task 15: Okuma bölmesi ve ekler

**Files:**
- Create: `crates/postaci-app/src/mail/{reading,header,attachments,body,protocol}.rs`
- Kaynak: `App/Views/MailPage.xaml` (okuma bölmesi), `App/Helpers/HtmlViewer.cs`, `App/Controls/FileIcon.cs`, `spike/ui-spike/src/body.rs`

**Interfaces:**
- Consumes: Task 6, 8, 10; Task 12 `desktop`.
- Produces: `ReadingPane`; `protocol::register(builder)` (`postaci://cid/<id>` ve `postaci://att/<id>`: içerik çekirdekten `download_attachment` ile, `Content-Type` ekten); `body::MessageFrame` (Task 10'un `prepare` çıktısı; bağlantı tıklamaları `desktop::open_uri`'ye; Ctrl + fare tekerleği yakınlaştırma).

- [ ] **Step 1:** Testleri yaz: `protocol_parses_cid_and_attachment_urls`, `protocol_rejects_other_hosts_and_paths`.
- [ ] **Step 2:** Düştüğünü gör. `cargo test -p postaci-app mail::protocol`
- [ ] **Step 3:** Yaz. Araç çubuğu (Yanıtla/Tümünü yanıtla/İlet/Taslağı düzenle devre dışı, bkz. Kapsam; Sil, Taşı, Okundu/Okunmadı çalışır; "…" altında Yazdır devre dışı), boş durum ("Okumak için bir ileti seçin", okunmamış sayısı ya da "Hepsini okudun.", "İlk okunmamışı aç"), çoklu seçim eylemleri, başlık (konu ve önem, 40 px avatar, gönderen, adres, tarih, Kime, Bilgi), konuşma ("Bu konuşmada n ileti", "Tümünü aç"), ekler (240 px kartlar, Aç / Farklı kaydet, "Tümünü kaydet"; açma `cache_dir()`'e yazıp `desktop::open_file`; kaydetme Task 8'in `file_name_for`'u ile), uzak resim şeridi ve "Resimleri göster", koyu gösterimde "Açık arka plan".
- [ ] **Step 4:** Geçtiğini gör; `--demo` ile demo iletileri (gömülü resimli, ekli, uzak resimli) doğru görünür; bağlantı tıklaması tarayıcıyı açar (WSL'de `BROWSER=echo` ile adres terminale yazılır); ek açılır ve kaydedilir.
- [ ] **Step 5: Kaydet.** `postaci-app: okuma bölmesi, güvenli gövde çerçevesi ve ekler`

### Task 16: Denetim, eşleşme tablosu, gerçek sunucu

**Files:**
- Create: `docs/core-eslesme.md`
- Modify: `docs/gelistirme.md` (Aşama 2 bölümü), `README.md` (durum tablosu)

- [ ] **Step 1: Eşleşme tablosu.** `docs/core-eslesme.md`: bu aşamada taşınan her C# görünüm modeli sınıfı ve genel üyesi → Rust karşılığı → testleri; taşınmayan C# testleri gerekçesiyle ("XAML'e özgü", "Aşama N"). Boş hücre yok.
- [ ] **Step 2: Görsel denetim (`--demo`).** WSLg'de açık ve koyu temada, Türkçe ve İngilizce, oturum açma, kabuk ve posta sayfasının ekran görüntüleri alınır; her ekran XAML ve mockup ile karşılaştırılır, farklar düzeltilir ya da Ruling olarak kayda geçer. Windows sürümü çalıştırılmaz.
- [ ] **Step 3: Başarım (tasarım 8).** `--demo` ile soğuk açılış süresi, 10.000 iletilik klasörde kaydırma, posta sayfası açıkken bellek; sonuçlar `docs/gelistirme.md`'ye.
- [ ] **Step 4: Gerçek sunucu.** Kullanıcı uygulamayı WSL'de açar, kendi parolasıyla bağlanır (anahtarlığa kaydetmek isteğe bağlı). Kontrol listesi: klasörler ve sayılar geliyor, liste ve konuşmalar açılıyor, bir ileti okunuyor, arama sonuç veriyor, bir ek kaydediliyor, kendine gönderilmiş bir deneme iletisi silinip geri alınıyor, akışla gelen yeni ileti listeye düşüyor. Ekran görüntüsü alınmaz; sonuçlar yalnızca geçti/kaldı ve süre olarak yazılır. Kalan adım önce kırmızı bir testle gösterilip düzeltilir.
- [ ] **Step 5: Kaydet.** `Belge: Aşama 2 eşleşme tablosu, denetim ve gerçek sunucu sonuçları`
