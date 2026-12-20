# Aşama 6: Ayarlar — uygulama planı

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Ayarlar sayfası Windows'taki gibi çalışsın:

- sekiz bölüm ve ayar arama,
- otomatik yanıtları düzenlemek,
- renk takımı seçmek, düzenlemek, içe ve dışa aktarmak,
- yazı tipleri,
- hesap ve oturumu kapatmak,
- Linux'a özgü saydam paneller ve pencere başlığı.

Görünüm değişiklikleri bütün pencerelere hemen uygulanır.

**Architecture:** Önceki aşamaların üç katmanı aynen. EWS işlemleri hazır (`get_auto_reply`, `set_auto_reply`); yeni EWS kodu yazılmaz.

Çekirdekte (`postaci-core`):

- `theme` modülü büyür: renk hesabı, takım kitaplığı, düzenleyici.
- `settings_page` sayfa yapısını, aramayı ve kısayol tablosunu tutar.
- `settings_view` `SettingsViewModel`'in karşılığıdır.
- `auto_reply` düzenleme alanlarıyla büyür.

Uygulama ve oturum tek bir `Model<UserPreferences>` paylaşır. Tema, takım, saydamlık ve yazı tipi bu modeli izleyen `ThemeRoot`'tan bütün pencerelere uygulanır.

`postaci-app` sayfayı çekirdekteki yapıdan çizer. Özel kartlar kendi bileşenleridir: imza düzenleyicisi, otomatik yanıt formu, renk takımı paneli.

**Tech Stack:** Rust stable (rustup, 1.100), edition 2024, Dioxus 0.7.10 desktop (WebKitGTK), tokio, chrono, serde_json, rfd (var). Yeni crate yok. Metin üreticisi Python 3 (Fedora'da var).

**Spec:** [`docs/superpowers/specs/2026-12-18-asama-6-ayarlar-design.md`](../specs/2026-12-18-asama-6-ayarlar-design.md) (onaylı tasarım) ve üst belge [`2026-12-10-postaci-linux-design.md`](../specs/2026-12-10-postaci-linux-design.md): 6.2, 6.3, 7.7, 7.8, 11.6. Önceki plan: [`2026-12-14-asama-5-kisiler.md`](2026-12-14-asama-5-kisiler.md).

## Kapsam

**Bu aşamada:** tasarımın "Kapsam" bölümünün tamamı.

Tasarımcının kararları bağlayıcıdır:

- Linux okunabilirlik çiftleri,
- örnek şeritteki Linux paneli,
- iki seçenekli pencere başlığı kutusu,
- oturumu kapatınca yazma pencerelerinin kapanması,
- yeniden başlatmada önce yeni sürecin başlaması,
- demoda otomatik yanıtın bellekte tutulması,
- Yüksek karşıtlık takımının ölçüleri.

**Sonraki aşamalara kalanlar:** bildirimler, sessiz saatlerin uygulanması, anımsatıcılar, tepsi ve oturum açılışında başlatma (Aşama 7); uygulama simgesi (Aşama 8). Kartları ve tercihleri bu aşamada yazılır. Tasarımın "Kapsam dışı" maddeleri yazılmaz.

## Global Constraints

- **Kaynak:** davranışın doğruluk kaynağı C# deposu, commit `96d1e71`.
  - Depo: `gh repo clone ordaolmayanadam/postaci`. Bu oturumda `/tmp/claude-1000/s/672157253198/scratchpad/src/postaci` altında; yoksa yeniden indirilir.
  - Okuma: `git -C <depo> show 96d1e71:<yol>`.
  - Dosyalar:
    - `src/ExchangeMail.App/Views/{SettingsPage.xaml,SettingsPage.xaml.cs,SettingsPage.Sections.cs,SettingsPage.ColorSet.cs}`
    - `src/ExchangeMail.App/Controls/ColorSetSwatches.cs`
    - `src/ExchangeMail.App/Helpers/{Shortcuts.cs,ColorSetApplier.cs}`
    - `src/ExchangeMail.ViewModels/{SettingsViewModel.cs,AutoReplyViewModel.cs,SettingsSearch.cs}`
    - `src/ExchangeMail.ViewModels/Theming/*.cs`
    - `src/ExchangeMail.Core/Localization/Strings*.resx`
    - `tests/ExchangeMail.Core.Tests/{ColorMathTests,ColorSetEditorTests,ColorSetLibraryTests,ColorSetTests,CurrentColorSetTests,FontSettingsTests,SettingsPolishTests,SettingsSearchTests}.cs`
  - Tasarımla çelişirse kaynak kazanır. Tasarımda Linux için açıkça değiştirilen satırlar bunun dışındadır: 32 anahtar, okunabilirlik çiftleri, varsayılan vurgu, Linux kartları, Yüksek karşıtlık.
- **Dal:** `asama-6`, `main`'den açıldı (devir notu ve tasarım işlemeleri üstünde).
- **Katman kuralı:**
  - `postaci-core`'da `dioxus`, `rfd`, `keyring`, `ashpd` ve süreç başlatma (`std::process::Command`) olmaz. `fc-list` çıktısını ayrıştırmak ve yeniden başlatma argümanlarını kurmak çekirdekte saf işlevdir; çalıştırmak arayüzdedir.
  - Arayüzde kural olmaz: özetler, indeksler, denetim, okunabilirlik, ad ve dosya adı kuralları çekirdekte.
- **Metinler:**
  - Bütün arayüz metinleri resx anahtarlarından gelir (`Settings_*`, `AutoReply_*`, `ColorSet_*`, `Shortcuts_*`, `Common_*`, `Nav_Settings`).
  - Windows'tan söz eden ve tasarımda sayılan anahtarlar `Linux.resx`/`Linux.en.resx`'te aynı adla yeniden yazılır. Yeni Linux anahtarları `Settings_Linux*` ön ekiyle aynı dosyalara girer.
  - `generated.rs` yalnız Task 1'in üreticisiyle yazılır.
  - Testler Türkçe metinle doğrular.
- **Ölçüler:**
  - Sayfa: sol sütun 230 px, içerik en çok 1000 px (24 px yan boşluk), kart arası 4 px, grup başlığı 24/4 px (ilk grup 8/4 px), kart en az 64 px yüksekliğinde (mockup `.scard`).
  - Arama en çok 12 sonuç.
  - İmza düzenleyicisi 200 px, otomatik yanıt metinleri en az 90 px.
  - Saat adımları: sessiz saatler 15 dakika, otomatik yanıt 30 dakika.
  - "Kaydedildi" 3 s görünür. Kopyala onayı 2 s.
  - Renk seçici 300 ms durunca uygular.
  - Takım dosyası en çok 64 KB, ad en çok 60 karakter.
- **Palet:** her renk `var(--anahtar)`. İstisna: renk takımı panelindeki kutucuklar, örnek şerit ve takım listesi noktaları düzenlenen takımın değerlerini satır içi `style` ile alır; bunlar kullanıcının verisidir. `lib.rs`'teki renk testi `app.css`'i taramaya devam eder; satır içi değerler `rsx`'te yalnız `theme` çekirdeğinden gelen değişkenlerle yazılır, düz renk sabiti yazılmaz.
- **Saat:** otomatik yanıt zamanları oturum saatiyle (`session.clock`); testler sabit +03:00 saatle.
- **Ağ ve günlük:**
  - Exchange dışında istek yok.
  - Günlüğe yalnız işlem adı, durum ve hata türü yazılır (`diagnostics::log`, `error_text::kind`). Takım dosyasının yalnız adı yazılır; yanıt metni, adres ve dosya içeriği yazılmaz.
- **Gerçek hesap:** yalnız Task 16'da, kullanıcının kendi girdiği parolayla ve kendi elinde. Otomatik yanıt sonunda kapalı ve eski metinlerle bırakılır. `ews-check` `set_auto_reply` çağırmaz.
- **Testler:**
  - Ağa çıkmaz (`FakeEwsServer` ya da `DemoTransport`).
  - Dosya yazan testler geçici klasörde çalışır (`test_dir.rs`).
  - Süreç başlatan kod birim testinde çalıştırılmaz; argüman kurulumu sınanır.
- **Derleme:** Fedora'da ve CI'da `cargo test --workspace --all-targets` ve `cargo clippy --workspace --all-targets -- -D warnings` geçer.
- **Kayıt mesajları:** Türkçe, sonunda `Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>`.
- **C# → Rust kuralları:** Aşama 2 planındakiler aynen. Ekler:
  - `INotifyPropertyChanged` ile yapılan `OnPreferenceChanged` geçişi yerine görünüm modeli `Model<UserPreferences>`'ı okur ve özetleri hesaplanan yöntemlerle verir.
  - C# `RestartRequested` ve `SignedOut` olayları `SettingsNotice` yayınına döner.
  - `ObservableCollection<ColorSet>` yerine durumda `Vec<Palette>`.

## Review Focus

1. **Hazır takımda seçici hızla oynatılıp kapatılıyor.** Tek bir "(özel)" kopyası oluşmalı ve kapanıştaki renk kalmalı. Ara renkler kitaplığa ikinci bir kopya yazmamalı; seçicinin açılış rengi değişiklik sayılmamalı. → Task 5 `editing_the_copy_again_keeps_one_copy`, `the_same_color_changes_nothing`; Task 14 `the_pickers_first_color_changes_nothing`.
2. **Ayar klasörü yazılamıyor.** Değişiklik çökme yapmamalı. Üstteki şerit `Settings_SaveFailed` göstermeli; yazma yeniden başarılı olunca şerit kapanmalı. Takım kaydetme hatası takım panelinin şeridinde görünmeli. → Task 2 `a_failed_save_is_told_and_cleared_by_the_next`, Task 5 `a_failed_save_is_an_error_not_a_crash`.
3. **Otomatik yanıtta anahtar açılıp geri kapatılıyor.** Form sunucudakiyle yine aynıysa "kaydedilmemiş" yazısı kaybolmalı ve Kaydet devre dışı kalmalı. İlk yükleme başarısızken Kaydet etkin olmalı ve önce yüklemeyi denemeli. → Task 8 `turning_a_switch_back_leaves_nothing_to_save`, `save_before_a_load_loads_first`.
4. **Bozuk ya da kötü niyetli takım dosyaları.**
   - 64 KB'den büyük dosya, bozuk JSON ve `name: "../../x"` ya da denetim karakterli ad açılışı engellememeli.
   - İçe aktarılan takım klasörün dışına yazılmamalı.
   - Aynı adlı iki dosya iki ayrı ad almalı.
   → Task 4 `loads_user_sets_and_skips_broken_ones`, `file_names_are_safe`, `import_rejects_large_files_and_bad_sets`.
5. **Açık bir yazma penceresiyle "Şimdi yeniden başlat" ya da "Oturumu kapat".**
   - Yeniden başlatmada taslak Aşama 3'ün kapanış yoluyla korunmalı, `--demo` ve demo seçenekleri yeni sürece geçmeli.
   - Oturum kapatılınca yazma penceresi kapanmalı, parola anahtarlıktan silinmeli, oturum açma sayfası açılmalı.
   → Task 9 `restart_keeps_the_arguments`, `signing_out_forgets_the_password_and_shows_the_sign_in_page`.
6. **Türkçe harflerle arama.** "IŞIK" "ışık"ı, "gorunum" "Görünüm"ü, "yazdir" kısayol satırındaki "Yazdır"ı bulmalı. İşaret aralıkları özgün metnin karakter konumlarına denk gelmeli (çok baytlı harfler: bayt değil karakter sayılır). → Task 6 `the_searched_words_are_marked_in_a_result_even_without_turkish_letters`.

---

### Task 1: Metin üreticisi ve Linux metinleri

**Files:**
- Create: `tools/gen-strings.py`
- Modify: `crates/postaci-core/strings/Linux.resx`, `crates/postaci-core/strings/Linux.en.resx`, `crates/postaci-core/src/strings/generated.rs` (üretilir), `CLAUDE.md` ("Metinler" satırı), `docs/gelistirme.md` (üretici komutu)
- Delete: `tools/gen-strings.ps1`. Bu satır kullanıcının onayıyla geçerlidir; git ile silinir, kabukla değil.
- Kaynak: `tools/gen-strings.ps1`; C# `Strings.resx`, `Strings.en.resx`

**Interfaces:**
- Produces: `python3 tools/gen-strings.py --source <C# depo>/src/ExchangeMail.Core/Localization` (ya da `--source-git <depo> --commit 96d1e71`; doğrudan commit'ten okur).
  - Çıktı `.ps1`'inkiyle bayt bayt aynıdır:
    - aynı başlık yorumu ("tools/gen-strings.py" adıyla),
    - anahtar sırası: küçük harfe göre, eşitlikte küçük harf önce,
    - `r#"…"#` ham dizgileri (gerekirse daha çok `#`),
    - LF satır sonları, BOM'suz UTF-8.
  - Rust tanıtıcısı olmayan anahtarda hata verir. Bir dilde eksik anahtar diğerinin metnini alır ve uyarı yazar.
- Linux metinleri (Türkçe ve İngilizce):
  - **Yeniden yazılanlar:** `Settings_UseWindowsSetting` ("Sistem ayarını kullan"), `Settings_NotificationsHint`, `Settings_MonochromeTrayIconHint`, `Settings_PasswordSavedHint`, `Settings_StartWithWindows` ("Oturum açılışında başlat"), `Settings_StartWithWindowsHint`, `Settings_ColorUseWindowsAccent` ("Varsayılan vurguyu kullan"), `Settings_ColorWindowsAccent` ("Varsayılan vurgu").
  - **Yeniler:**
    - `Settings_LinuxTransparentPanels`, `…Hint`
    - `Settings_LinuxTitleBar`, `…Hint`, `…TitleBarOwn`, `…TitleBarSystem`, `…TitleBarRestartNeeded`
    - `Settings_LinuxColorGroupShared`, `…GroupBackground`, `…GroupText`, `…GroupAccent`, `…GroupState`
    - 23 yeni anahtarın adları: `Settings_LinuxColor_<anahtar>`, ör. `Settings_LinuxColor_bgBase`
    - `Settings_LinuxColorOpacity`, `Settings_LinuxColorDesktopPicker`, `Settings_LinuxColorSamplePanel`
    - `Settings_LinuxRestartFailed`
    - `Settings_LinuxShortcutOr` ("ya da")

- [ ] **Step 1: Üreticiyi yaz.** Mevcut `generated.rs`'i `96d1e71`'den yeniden üret. `git diff --exit-code crates/postaci-core/src/strings/generated.rs` boş olmalı; yalnız başlık yorumundaki betik adı farklı olabilir, o satır da aynı işlemede güncellenir.
- [ ] **Step 2: Linux metinlerini ekle,** yeniden üret.
- [ ] **Step 3: Çalıştır.** `cargo test -q -p postaci-core strings` geçer. `localization` testleri her anahtarın iki dilde dolu olduğunu zaten denetliyor.
- [ ] **Step 4: Kaydet.** "Metinler: Python üreticisi ve Ayarlar için Linux metinleri"

### Task 2: Ortak tercihler, kaydetme ve canlı tema

**Files:**
- Modify: `crates/postaci-core/src/{session.rs,login.rs,preferences.rs,settings.rs}`, `crates/postaci-app/src/{shell.rs,theme.rs,session.rs,main.rs,compose/window.rs,font.rs}`, `assets/app.css`, `examples/*.rs` (yeni kurucu)
- Kaynak: tasarım "Kaydetme", 6.2; C# `SettingsViewModel.OnPreferenceChanged` (kaydetme ve hata)

**Interfaces:**
- **Tercihler:**
  - `UserPreferences.transparent_panels: bool` (JSON `TransparentPanels`, varsayılan `true`).
  - `MailSession::with_preferences(client, account, preferences: Model<UserPreferences>, clock) -> MailSession`. `MailSession::new` bunu yeni bir modelle çağırır.
  - `LoginViewModel::new` ve `after_password_refused` paylaşılan modeli alır, kurduğu oturuma onu verir.
- **Kaydetme:**
  - `settings::PreferenceSaver::start(store: SettingsStore, model: Model<UserPreferences>) -> PreferenceSaver`. Model değişince 500 ms bekleyip bir kez yazar; bugün `shell.rs`'teki döngü buraya taşınır.
  - `PreferenceSaver::error() -> Model<Option<String>>` son yazma hatasını tutar: `Settings_SaveFailed`, "{hata}". Sonraki başarılı yazma `None` yapar.
  - Çağırana `flush()` verilir (yeniden başlatmadan önce, Task 9).
- **Uygulama:**
  - `Startup` bir `Model<UserPreferences>` taşır.
  - `App` ve yazma pencereleri `use_model` ile onu izler. `ThemeRoot`'a tema (`is_dark`), `transparent: prefs.transparent_panels` ve yazı tipi her değişiklikte gider.
  - Arayüz yazı boyutu: kök öğeye `font-size: calc(100% * scale)` yerine `--ui-scale` verilir ve `app.css`'in kök yazı boyutu `calc(14px * var(--ui-scale))` olur. Boyut açılıştaki değerle uygulanır, yeniden başlatmadan değişmez (C#'taki gibi). Başlık çubuğu ve ölçüleri piksel kalır.
- **Önizleme:** `preview.rs` ve sınamalar `with_preferences` ile kurulur.

- [ ] **Step 1: Testleri yaz:**
  - `core/preferences.rs`: `transparent_panels_are_on_unless_turned_off`.
  - `core/settings.rs` (geçici klasör): `the_saver_writes_once_for_a_burst` (`start_paused`); `a_failed_save_is_told_and_cleared_by_the_next` (klasör yerine aynı adlı bir dosya → hata; dosya kaldırılınca bir sonraki değişiklikte `None`).
  - `core/login.rs`: `the_session_shares_the_preferences_it_was_given`.
  - `app/lib.rs` `theme_root`:
    - `changing_the_theme_preference_redraws_dark`: SSR'de `data-m="dark"` olur.
    - `transparency_off_paints_solid_panels`: `class="win solid"`.
    - `the_interface_scale_reaches_the_root`: `--ui-scale: 1.15`.
- [ ] **Step 2: Çalıştır, düştüğünü gör.** `cargo test -q -p postaci-core settings preferences login` → derleme hatası.
- [ ] **Step 3: Uygula.** `main.rs` modeli kurar; `shell.rs`'teki kaydetme döngüsü kalkar.
- [ ] **Step 4: Çalıştır.** `cargo test -q --workspace`, clippy. `compose_probe`, `calendar_probe`, `contacts_probe` hepsi ok.
- [ ] **Step 5: Kaydet.** "Tercihler: tek model, kaydetme hatası, canlı tema ve saydamlık"

### Task 3: Renk hesabı

**Files:**
- Create: `crates/postaci-core/src/theme/color_math.rs` (`theme.rs` → `theme/mod.rs`)
- Kaynak: `ColorMath.cs`, `ColorMathTests.cs`

**Interfaces:**
- Produces:
  - `color_math::contrast(a: &str, b: &str) -> f64` (WCAG).
  - `color_math::over(color: &str, background: &str) -> String`: `#RRGGBBAA`'yı opak zemine bindirir; opak renk aynen döner.
  - `color_math::readability(palette: &Palette, key: &str, dark: bool, value: &str) -> Option<Readability>`. `Readability { ok: bool, ratio: f64, minimum: f64 }`. Karşılaştırma tasarımdaki Linux tablosuna göre yapılır: karşı renk aynı takımın aynı temasındaki değeri; saydam renkler `over` ile, `panelSolid` üstünde. Durum anahtarlarında ve tabloda olmayan anahtarlarda `None`.
  - `color_math::readable_on(color: &str, background: &str, minimum: f64) -> String` ve `text_on(fill: &str) -> String`. Bunlar Windows'taki `ReadableOnPage`/`TextOn`'dur. Linux'ta kullanım yeri varsa (takvim rozetleri) taşınır; yoksa yazılmaz ve eşleşme tablosunda "WinUI'ye özgü" olur. Karar Step 1'de `app.css` ve `calendar` incelenerek verilir ve `docs/kararlar.md`'ye yazılır.

- [ ] **Step 1: Testleri yaz:**
  - `contrast_known_pairs`: C# beklentileri aynen, siyah/beyaz 21, aynı renk 1.
  - `readability_thresholds`: değişti, Linux çiftleriyle. `onAccent` beyaz ve vurgu `#2F6BFF` 4,5'i geçer; `muted` `panelSolid`'e çok yakın olduğunda düşer; `importance` için en az 3.
  - `status_colors_get_no_note`.
  - `a_transparent_color_is_measured_over_its_background`.
  - `Shades_*`: WinUI'ye özgü, taşınmaz.
- [ ] **Step 2: Çalıştır, düştüğünü gör.**
- [ ] **Step 3: Uygula.**
- [ ] **Step 4: Çalıştır.** `cargo test -q -p postaci-core theme`.
- [ ] **Step 5: Kaydet.** "postaci-core: renk hesabı ve Linux okunabilirlik çiftleri"

### Task 4: Takımlar ve kitaplık

**Files:**
- Create: `crates/postaci-core/src/theme/library.rs`, `crates/postaci-core/assets/palettes/yuksek-karsitlik.json`
- Modify: `crates/postaci-core/src/theme/mod.rs`, `crates/postaci-core/src/paths.rs`
- Kaynak: `ColorSet.cs` (`IsBuiltIn`, `ToJson`, `Get`, `With`), `ColorSetLibrary.cs`, `ColorSetLibraryTests.cs`, `ColorSetTests.cs` (kalan üç satır)

**Interfaces:**
- **`theme/mod.rs`:**
  - `Palette::is_built_in() -> bool` (adı hazır takımlardan biriyse).
  - `Palette::to_json() -> String`: `name`, `light`, `dark`; 32 anahtar `KEYS` sırasıyla; boş vurgu `null`.
  - `Palette::get(dark, key) -> Option<&str>`, `Palette::with(dark, key, value: Option<&str>) -> Palette`.
  - Boş vurgu bellekte `accent` değeri olmadan tutulur. `values()` ve `css_variables` boş vurguda Buzul'unkini verir. Bunun için `parse_with`'teki `null` → Buzul dönüşümü saklama yerine okumaya taşınır; mevcut testler değişmeden geçer.
  - `builtin()` beş takım verir; beşincisi "Yüksek karşıtlık" (İngilizcede de aynı ad).
  - `pub const SHARED: usize = 9` dışarı açılır. `KEY_GROUPS: [(S, &[&str]); 5]` grup başlığı ve anahtarları tutar.
- **`theme/library.rs`:**
  - `pub const MAX_FILE_BYTES: u64 = 64 * 1024`, `pub const MAX_NAME_LENGTH: usize = 60`.
  - `pub struct ColorSetLibrary`, `Model<LibraryState { sets: Vec<Palette>, current: Palette }>` üstünde, `Clone`:
    - `new(dir: Option<PathBuf>)`: açılışta okur; bozuk dosyayı atlayıp günlüğe adını yazar.
    - `sets()`: önce hazırlar, sonra kullanıcınınkiler ada göre (`compare_text`).
    - `current()`, `select(name: Option<&str>)`: bilinmeyen ad Buzul olur.
    - `import(path) -> Result<Palette, String>`, `export(&Palette, path) -> io::Result<()>`.
    - `update(Palette) -> io::Result<Palette>`: hazır takımda kopya yapar ve onu seçer; kullanıcınınkinde dosyayı yazar.
    - `delete(&Palette) -> io::Result<()>`: seçili olanı silerse Buzul seçilir.
    - `unique_name(&str)`, `clean_name(&str) -> String` (statik), `copy_name`.
    - `state() -> &Model<LibraryState>`.
  - Dosya adı kuralı tasarımdaki gibi (`/`, NUL, denetim karakterleri, baştaki ve sondaki nokta ile boşluk, Windows aygıt adları, " (2)").
  - Ad karşılaştırması büyük-küçük harf ayırmaz (kültüre göre, `format::culture`).
- **`paths.rs`:** `color_sets_dir(config: &Path) -> PathBuf` (`ColorSets`). Demoda `config/demo/ColorSets`.

- [ ] **Step 1: Testleri yaz.** C# testleri aynen, Windows yerine Buzul:
  - `built_ins_come_first_then_user_sets_by_name`
  - `loads_user_sets_and_skips_broken_ones` (Review Focus 4; günlüğe yalnız dosya adı)
  - `a_missing_folder_is_only_the_built_ins`
  - `select_unknown_falls_back_to_default`
  - `select_changes_only_on_a_change`: model sürümü artmaz.
  - `import_names_clash_with_numbers`
  - `import_rejects_large_files_and_bad_sets`
  - `clean_name_trims_and_limits`
  - `editing_a_built_in_makes_a_copy`
  - `second_copy_is_numbered`: "Buzul (özel 2)"
  - `editing_a_user_set_saves_it_and_changes_the_current`
  - `delete_current_returns_to_default`
  - `export_then_import_round_trips`
  - `file_names_are_safe`: Linux kuralları ve aygıt adları; `../` klasör dışına çıkmaz.
  - `ColorSetTests` kalanları: `accent_on_one_theme_only`, `json_round_trips`, `keys_and_get_with`.
  - `the_high_contrast_set_reads_at_seven_to_one`: Task 3'ün `readability`'si ile, tablodaki her çift ≥ 7; `panel` = `panelSolid`.
- [ ] **Step 2: Çalıştır, düştüğünü gör.**
- [ ] **Step 3: Uygula.** Yüksek karşıtlık değerleri: açıkta zemin `#FFFFFF`, yazı `#000000`; koyuda tersi. Vurgu, durum renkleri ve çizgiler testi geçecek biçimde seçilir. JSON tasarım 6.3 biçiminde, 32 anahtar.
- [ ] **Step 4: Çalıştır.** `cargo test -q -p postaci-core theme`.
- [ ] **Step 5: Kaydet.** "postaci-core: renk takımı kitaplığı ve Yüksek karşıtlık"

### Task 5: Takım düzenleyicisi ve uygulamada seçili takım

**Files:**
- Create: `crates/postaci-core/src/theme/editor.rs`
- Modify: `crates/postaci-core/src/session.rs` (oturum kitaplığı taşır), `crates/postaci-app/src/{shell.rs,compose/window.rs,compose/editor.rs,mail/body.rs}`
- Kaynak: `ColorSetEditorViewModel.cs`, `ColorSetEditorTests.cs`, `CurrentColorSetTests.cs`, `ColorSetApplier.cs`

**Interfaces:**
- **`theme/editor.rs`:**
  - `pub struct ColorRow { key: &'static str, label: String, light: Option<String>, dark: Option<String> }`.
  - `pub struct ColorSetEditor` (`Clone`), şunlar üstünde: `ColorSetLibrary`, `Model<UserPreferences>` ve `Model<EditorState { error: Option<String> }>`.
  - Yöntemler:
    - `rows() -> Vec<ColorRow>` (KEYS sırasıyla),
    - `select(name)`: tercihe yazar; varsayılan takım için boş yazar,
    - `set_color(key, dark, value: Option<&str>)`: aynı renk hiçbir şey yapmaz; hazır takımda kopya,
    - `import(path)`, `export(path)`,
    - `can_delete()`, `delete()`,
    - `note(key, dark, value) -> Option<ColorNote { ok: bool, text: String }>` (oran arayüzün dilinde, "6,3"),
    - `dismiss_error()`.
  - Hata metinleri: `Settings_ColorSetImportFailed`, `…ExportFailed`, `…DeleteFailed`.
- **`MailSession`:** `color_sets: ColorSetLibrary` taşır. Açılışta tercihteki ad seçilir (`select(Some(&prefs.color_set))`). Oturumdan önce de bir kitaplık vardır (`Startup`, oturum açma sayfası için), oturum onu paylaşır.
- **Uygulama:**
  - `ThemeRoot`'a verilen takım `library.state()`'ten gelir (`use_model`).
  - Yazma pencereleri aynı kitaplığı izler.
  - Yazma düzenleyicisinin ve ileti gövdesinin koyu zemini (`messageBackground`), seçili takımın koyu değeridir. Bugün `default_palette()` sabit; ikisi de değişir.

- [ ] **Step 1: Testleri yaz:**
  - `core/theme/editor.rs` (C# testleri aynen):
    - `starts_with_the_current_set_and_the_rows_in_key_order`
    - `choosing_a_set_selects_it_and_stores_the_preference`
    - `changing_a_built_in_selects_its_copy`
    - `editing_the_copy_again_keeps_one_copy` (Review Focus 1)
    - `the_same_color_changes_nothing`
    - `import_error_names_the_key`
    - `import_selects_the_new_set_and_clears_the_error`
    - `delete_hidden_for_built_ins_and_returns_to_buzul`
    - `export_writes_the_selected_set`
    - `a_failed_save_is_an_error_not_a_crash` (Review Focus 2)
    - `notes_for_checked_keys_only`
  - `app/lib.rs` `theme_root::page_follows_the_current_set`: takım seçilince SSR'deki `--accent` değişir (C# `Page_follows_the_current_set`).
  - `app/mail/body.rs`: `the_dark_body_takes_the_sets_message_background`.
- [ ] **Step 2: Çalıştır, düştüğünü gör.**
- [ ] **Step 3: Uygula.**
- [ ] **Step 4: Çalıştır.** `cargo test -q --workspace`, clippy.
- [ ] **Step 5: Kaydet.** "Renk takımı düzenleyicisi; pencereler seçili takımla çizilir"

### Task 6: Sayfa yapısı, kısayol tablosu ve ayar arama

**Files:**
- Create: `crates/postaci-core/src/settings_page/{mod.rs,layout.rs,search.rs,shortcut_list.rs}`
- Modify: `crates/postaci-core/src/lib.rs`
- Kaynak: `SettingsPage.xaml` (kart sırası, başlık ve açıklama anahtarları, simgeler), `SettingsSearch.cs`, `SettingsSearchTests.cs`, `SettingsPolishTests.The_searched_words_are_marked_…`, `Helpers/Shortcuts.cs`, `SettingsPage.Sections.cs`

**Interfaces:**
- **`layout.rs`:**
  - `pub enum Section { Mail, Calendar, AutoReplies, Appearance, Fonts, Application, Account, About }`, `Section::ALL`, `title()`, `list_name()` (Otomatik yanıtlar kısa adı), `icon() -> &'static str` (Lucide adı).
  - `pub enum CardId { … }`: her kart ve alt kart için bir değer, ör. `MarkRead`, `RemoteImages`, `QuietHours`, `QuietRange`, `ColorSet`, `TransparentPanels`, `TitleBar`, `Shortcuts`, `Account`.
  - `pub struct Card { id: CardId, header: Option<S>, description: Option<S>, icon: &'static str, kind: CardKind, children: Vec<Card> }`. `CardKind` şunlardan biridir: `Plain`, `Expander`, `Vertical`, `Clickable`.
  - `pub enum Entry { Group(S), Card(Card), Restart(CardId) }`.
  - `pub fn section(s: Section, linux: LinuxCards) -> Vec<Entry>`. Sıra XAML'deki gibi; Linux kartları tasarımdaki yerde. `LinuxCards { start_at_login: bool }`: başlatma hizmeti yoksa kart çıkmaz.
- **`shortcut_list.rs`:** `pub struct ShortcutGroup { title: S, items: Vec<ShortcutEntry> }`, `pub struct ShortcutEntry { action: S, alternatives: Vec<Vec<&'static str>> }`, `pub fn shortcuts() -> Vec<ShortcutGroup>` (`Shortcuts.cs` aynen).
- **`search.rs`:**
  - `fold(text) -> String`: ç→c, ğ→g, ı/İ/I→i, ö→o, ş→s, ü→u, küçük harf; karakter başına bir karakter.
  - `matches(query, texts: &[&str]) -> bool`.
  - `match_ranges(query, text) -> Vec<(usize, usize)>`: karakter konumları, sıralı, örtüşenler birleşik.
  - `pub struct SearchResult { card: CardId, parent: Option<CardId>, section: Section, header: String, path: String, icon: &'static str, keys: Vec<&'static str>, marks: Vec<(usize, usize)> }`.
  - `pub fn search(query, linux: LinuxCards) -> Vec<SearchResult>`: en çok 12. Hesap kartı adres ve açıklamasıyla aranır; bunun için çağıran `account: (&str, &str)` verir. Kısayol satırları da sonuçtadır; kartları `CardId::Shortcuts`, alt sıraları `index`.

- [ ] **Step 1: Testleri yaz:**
  - `SettingsSearchTests` aynen: `matches_regardless_of_case_and_turkish_letters`, `a_match_in_the_description_counts`, `every_word_must_appear`, `an_empty_query_matches_nothing`, `missing_texts_are_skipped`, `fold_maps_turkish_letters`.
  - `the_searched_words_are_marked_in_a_result_even_without_turkish_letters` (Review Focus 6).
  - `every_card_of_the_xaml_is_in_its_section`: her bölümün başlık anahtarları XAML sırasıyla, sabit bir listeyle karşılaştırılır.
  - `results_say_where_the_setting_is`: "Sessiz saatler" sonucunun yeri "Posta › Yeni posta"; "Hafta sonu"nunki "Posta › Sessiz saatler".
  - `a_shortcut_is_found_by_its_keys_and_action`: "ctrl+p" ve "yazdir" Yazdır'ı bulur.
  - `start_at_login_is_hidden_without_a_service`.
  - `no_more_than_twelve_results`.
- [ ] **Step 2: Çalıştır, düştüğünü gör.**
- [ ] **Step 3: Uygula.**
- [ ] **Step 4: Çalıştır.** `cargo test -q -p postaci-core settings_page`.
- [ ] **Step 5: Kaydet.** "postaci-core: Ayarlar sayfasının yapısı, kısayol tablosu ve ayar arama"

### Task 7: Ayarlar görünüm modeli

**Files:**
- Create: `crates/postaci-core/src/settings_view.rs`
- Kaynak: `SettingsViewModel.cs` (`AccountText` dahil), `SettingsPolishTests.cs`, `FontSettingsTests.Font_choices_map_default_label_and_flag_restart_for_interface_changes`

**Interfaces:**
- **Sabitler:** `REFRESH_INTERVALS = [30, 60, 120, 300, 900]`, `UI_TEXT_SCALES = [90, 100, 115, 130]`, `READING_ZOOMS = [80, 90, 100, 110, 125, 150, 175, 200]`, `COMPOSE_FONT_SIZES = [9, 10, 11, 12, 14, 16, 18]`, `LANGUAGES = ["", "tr", "en"]`.
- **`pub struct SettingsViewModel`** (`Clone`, `Arc` içli):
  - **Kurucu:** `new(session: Arc<MailSession>, credentials: Arc<dyn CredentialStore>, fonts: Vec<String>, saver_error: Model<Option<String>>)`. Açılıştaki arayüz yazı tipi, boyut, dil ve başlık çubuğu tercihini saklar.
  - **İndeksler:** okuma ve yazma tercihe yazar, kayıt `PreferenceSaver`'ındır:
    - `mark_as_read_index`/`set_…`, `is_delay_enabled`, `set_mark_as_read_delay(Option<u32>)` (boş → 5, 1–120),
    - `refresh_index`, `theme_index`, `message_density_index`, `folder_density_index`, `language_index`,
    - `ui_text_scale_index`, `reading_zoom_index`, `compose_font_size_index`,
    - `title_bar_index` (0 kendi, 1 sistem).
  - **Yazı tipleri:** `font_choices()`: ilk "Varsayılan", sonra sıralı ve tekrarsız aileler. `ui_font_choice()`/`set_…`, `reading_font_choice()`, `compose_font_choice()`: "Varsayılan" ↔ boş.
  - **Özetler:** `interface_summary()`, `reading_summary()`, `compose_summary()`, `quiet_hours_summary()`.
  - **Etiket ve saat dönüşümleri:** `zoom_label(percent)` ("%100" / "100%"); `quiet_start()`/`set_quiet_start(NaiveTime)` (okunamayanda 18:00/09:00; `HH:mm`).
  - **Yeniden başlatma:** `is_restart_needed()` (arayüz yazı tipi ya da boyut), `is_language_restart_needed()`, `is_title_bar_restart_needed()`.
  - **Diğer alanlar:** `save_signature(html) -> bool` (değişmediyse false; boş HTML boş kaydedilir; eski düz imzayı siler); `set_meeting_hosts(&str)` (kırpılır).
  - **Hesap:** `account_email()`, `account_name()` (`name_from_address`), `account_description()`, `server_url()`.
  - **Parola:** `has_saved_password()`, `password_description()`, `forget_password()` (başarı şeridi `Settings_PasswordForgotten`).
  - **Olaylar:** `sign_out()`, kayıtlı parolayı siler ve `SettingsNotice::SignedOut` yayınlar; `restart()` `SettingsNotice::RestartRequested` yayınlar. `notices() -> broadcast::Receiver<SettingsNotice>`.
  - **Şeritler:** `state() -> &Model<SettingsState { info_message: Option<String> }>`; `error_message()` kaydetme hatasını verir.
- **Serbest işlevler:**
  - `account_text::description(&AccountSettings) -> String`, `account_text::name_from_address(&str) -> String`.
  - `fonts::parse_fc_list(output: &str) -> Vec<String>` (virgüllü adları ayırır, kırpar, tekrarları atar, `compare_text` ile sıralar).

- [ ] **Step 1: Testleri yaz:**
  - `SettingsPolishTests` aynen: `closed_cards_show_what_is_chosen`, `quiet_hours_show_off_or_their_range`, `the_signature_is_saved_only_when_it_changed`, `the_password_row_says_where_it_is_or_that_there_is_none` (Linux metni), `the_accounts_initials_come_from_the_words_of_its_address`.
  - `font_choices_map_default_label_and_flag_restart_for_interface_changes`.
  - Yeniler:
    - `the_delay_box_takes_one_to_a_hundred_and_twenty`
    - `an_unknown_refresh_interval_is_the_first_choice`
    - `an_unknown_language_is_the_system`
    - `the_title_bar_needs_a_restart`
    - `fc_list_output_becomes_a_sorted_font_list`: "DejaVu Sans,DejaVu Sans Condensed" satırı iki ad olur; tekrar atılır.
    - `signing_out_forgets_the_password_and_says_so` (`MemoryCredentialStore`)
    - `the_account_description_names_the_user_only_when_it_differs`
- [ ] **Step 2: Çalıştır, düştüğünü gör.**
- [ ] **Step 3: Uygula.**
- [ ] **Step 4: Çalıştır.** `cargo test -q -p postaci-core settings_view`.
- [ ] **Step 5: Kaydet.** "postaci-core: Ayarlar görünüm modeli"

### Task 8: Otomatik yanıt düzenleme ve demoda saklama

**Files:**
- Modify: `crates/postaci-core/src/auto_reply.rs`, `crates/postaci-demo/src/transport.rs` (ve gerekiyorsa `mailbox.rs`)
- Kaynak: `AutoReplyViewModel.cs`, `SettingsPolishTests.The_auto_reply_switch_does_not_repeat_on_or_off`

**Interfaces:**
- **`AutoReplyForm`:** `{ is_enabled, is_scheduled, start_date: Option<NaiveDate>, start_time: NaiveTime, end_date: Option<NaiveDate>, end_time: NaiveTime, internal_message: String, reply_to_external: bool, external_audience_index: usize, external_message: String }` (`PartialEq`).
  - Varsayılan: bugün 09:00 ile yarın 09:00 (oturum saatinden), dış kitle Herkese.
- **`AutoReplyState`'e eklenenler:**
  - `form: AutoReplyForm`, `saved: Option<AutoReplyForm>`,
  - `has_changes()` (`saved` var ve formdan farklı), `can_save()` (meşgul değil ve (değişiklik var ya da `saved` yok)),
  - `status_text()` (C# `Status`; zaman "gün ay saat").
- **`AutoReplyViewModel`'e eklenenler:**
  - `edit(|f: &mut AutoReplyForm|)`,
  - `copy_internal_reply()`,
  - `async save()`: denetim (`AutoReply_PickDates`, `Common_EndBeforeStart`, `AutoReply_InternalRequired`), yüklenmediyse önce `load()`, gönderim C#'taki gibi, başarıda `AutoReply_Saved` ya da `AutoReply_TurnedOff`.
  - `apply` formu da doldurur: HTML → düz metin (`mail_format`'taki dönüşüm), aralık yalnız `Scheduled`'da.
  - `turn_off` formdaki anahtarı da kapatır.
- **Demo:** `DemoTransport` kaydedilen ayarı bellekte tutar ve `GetUserOofSettings`'te onu döndürür. İlk değer bugünkü gibi kapalı.

- [ ] **Step 1: Testleri yaz** (`FakeEwsServer`, sabit saat):
  - `loading_fills_the_form_as_plain_text`
  - `the_range_is_filled_only_when_scheduled`
  - `turning_a_switch_back_leaves_nothing_to_save` (Review Focus 3)
  - `save_before_a_load_loads_first` (Review Focus 3)
  - `save_checks_dates_order_and_the_internal_text`: üç hata.
  - `save_sends_state_times_html_and_audience`: istek gövdesinde `OofState` `Scheduled`, yerel → UTC zamanlar, iki `Message` HTML, `ExternalAudience` `Known`; dış yanıt kapalıyken dış metin boş gider.
  - `a_saved_form_has_nothing_to_save_and_says_saved`
  - `turning_off_from_the_form_says_turned_off`
  - `the_status_says_until_or_starts_or_ended` (C# `Status` dalları)
  - `the_auto_reply_switch_does_not_repeat_on_or_off`
  - `copy_internal_reply_copies`
  - `postaci-demo`: `the_demo_keeps_the_auto_reply_it_was_given`.
- [ ] **Step 2: Çalıştır, düştüğünü gör.**
- [ ] **Step 3: Uygula.**
- [ ] **Step 4: Çalıştır.** `cargo test -q -p postaci-core auto_reply`, `cargo test -q -p postaci-demo`.
- [ ] **Step 5: Kaydet.** "Otomatik yanıt düzenleme; demo kaydedileni tutar"

### Task 9: Oturumu kapatmak ve yeniden başlatmak

**Files:**
- Create: `crates/postaci-app/src/restart.rs`
- Modify: `crates/postaci-app/src/{shell.rs,session.rs,compose/window.rs,args.rs}`
- Kaynak: C# `SettingsViewModel.SignOut`, `RestartRequested`; tasarım "Yeniden başlatma"

**Interfaces:**
- **`args.rs`:** `Args::to_args(&self) -> Vec<String>`. `parse(to_args(a)) == a` olmalı (`demo_latency` dahil değil, o yalnız sınamalarda).
- **`restart.rs`:** `pub fn command(exe: &Path, args: &Args) -> std::process::Command`. `pub async fn restart(saver: &PreferenceSaver) -> Result<(), String>`. Sırası: tercihleri yazar (`flush`), açık yazma pencerelerine taslak kapanışını yaptırır ve bekler, yeni süreci başlatır, başlarsa uygulamadan çıkar. Başlamazsa `Settings_LinuxRestartFailed`, "{hata}".
- **`compose/window.rs`:**
  - `close_all(save_drafts: bool)`: açık pencereleri bir kayıt üstünden bulur.
  - `save_drafts: true` Aşama 3'ün kapanış yolunu (taslak kaydı) çalıştırır, sormaz.
  - `false` oturum kapatılırken kullanılır: değişiklik varsa taslak yine kaydedilir, pencere kapanır.
- **`shell.rs`:** `SettingsNotice::SignedOut` gelince `Screen::Login(login(&args))` olur. İzleyici, akış ve yoklama `ShellView` düşünce durur (bugünkü `_watcher` düşmesiyle). Yazma pencereleri `close_all(false)` ile kapanır.

- [ ] **Step 1: Testleri yaz:**
  - `app/args.rs`: `restart_keeps_the_arguments` (Review Focus 5): `--demo --demo-language=en --demo-theme=dark --demo-login --demo-offline --demo-incoming=30 --demo-large --measure` gidip gelir.
  - `app/restart.rs`: `the_restart_runs_the_same_program_with_the_same_arguments` (`Command`'ın programı ve argümanları).
  - `app/lib.rs` `shell_sign_out`: `signing_out_forgets_the_password_and_shows_the_sign_in_page` (Review Focus 5; demo oturumu, `MemoryCredentialStore`, SSR'de oturum açma kartı).
- [ ] **Step 2: Çalıştır, düştüğünü gör.**
- [ ] **Step 3: Uygula.**
- [ ] **Step 4: Çalıştır.** `cargo test -q -p postaci-app`, clippy.
- [ ] **Step 5: Kaydet.** "postaci-app: oturumu kapatma ve yeniden başlatma"

### Task 10: Ayarlar sayfasının iskeleti, kartlar ve arama kutusu

**Files:**
- Create: `crates/postaci-app/src/settings/{mod.rs,page.rs,cards.rs,search.rs}`
- Modify: `crates/postaci-app/src/{shell.rs,shortcuts.rs,lib.rs,icons.rs}`, `assets/app.css`
- Kaynak: `SettingsPage.xaml` (çerçeve), `SettingsPage.Sections.cs`; mockup `#pg-set`, `.sl`, `.sli`, `.sc`, `.sg`, `.scard`

**Interfaces:**
- **Sayfa:** `#[component] SettingsPage(settings: Shared<SettingsViewModel>, auto_reply: Shared<AutoReplyViewModel>, colors: Shared<ColorSetEditor>) -> Element`.
  - `ShellView` görünüm modellerini `use_hook` ile kurar; sayfa değişince durum kalır.
  - Raydaki Ayarlar düğmesi etkinleşir; `Command::GoTo(Page::Settings)` sayfayı açar.
- **Kart bileşenleri** (`cards.rs`):
  - `SettingsCard { card: Card, control: Element }`.
  - `SettingsExpander { card, summary: Option<String>, control: Option<Element>, open: Signal<bool>, children: Element }`.
  - `Toggle { label, on, on_change }` (`role="switch"`, yanında Açık/Kapalı).
  - `Choice { label, options: Vec<String>, index, on_change }` (yerel `<select>`).
  - `InfoBar { kind, message, action: Option<(String, EventHandler)> }`.
  - `RestartBar`.
- **Bölmeler:** `data-pane="sections"` ve `"settings"` (F6 sırası `move_focus`'a eklenir).
- **Bölüm listesi:** `role="listbox"`, oklarla gezilir.
- **Başlık:** `aria-live="polite"`. Bölüm değişince içerik en üste kayar.
- **Arama kutusu** (`search.rs`):
  - Ctrl+E (Ayarlar sayfasındayken; `shortcuts::settings`).
  - Liste `role="listbox"`: simge, işaretli başlık (`<mark>`), yer, tuş kapakları.
  - Davranış: ok tuşları, Enter (seçili ya da ilk sonuç), Esc.
  - Seçilince: bölüm, açılır kart, `scrollIntoView` (üstten %20, JS ile) ve odak.

- [ ] **Step 1: Testleri yaz** (`lib.rs` `settings_page`, demo oturumundan SSR):
  - `the_sections_list_in_the_windows_order`
  - `the_first_section_is_mail_with_its_groups`
  - `a_closed_expander_shows_its_value`
  - `a_switch_says_on_or_off`
  - `the_save_error_bar_shows_only_with_text`
  - `the_rail_button_opens_settings` (Ctrl+... yok)
  - `shortcuts.rs`: `ctrl_e_on_settings_goes_to_the_search`
- [ ] **Step 2: Çalıştır, düştüğünü gör.**
- [ ] **Step 3: Uygula.** Bölümlerin içi bu görevde yalnız yapıdan gelen başlıklarla çizilir; denetimler sonraki görevlerde bağlanır.
- [ ] **Step 4: Çalıştır.** `cargo test -q -p postaci-app`, clippy.
- [ ] **Step 5: Kaydet.** "postaci-app: Ayarlar sayfası iskeleti ve ayar arama"

### Task 11: Posta, Takvim, Uygulama, Hesap ve Hakkında

**Files:**
- Create: `crates/postaci-app/src/settings/{mail.rs,calendar.rs,application.rs,account.rs,about.rs}`
- Modify: `crates/postaci-app/src/compose/editor.rs`, `crates/postaci-app/src/compose/view.rs`, `assets/app.css`
- Kaynak: `SettingsPage.xaml` (bu bölümler), `SettingsPage.xaml.cs` (imza düzenleyicisi, "Kaydedildi", sunucu adresi kopyalama, tanılama)

**Interfaces:**
- **Düzenleyici:** `Editor` `ComposeViewModel`'e değil bir `EditorHost`'a bağlanır.
  - `EditorHost { session: Arc<MailSession>, on_picture: Option<EventHandler<Picture>> }`.
  - Yazma penceresi bugünkü resim yapıştırma davranışını (`paste_picture`) `on_picture` ile verir.
  - İmzada resim metne gömülür (C# imza düzenleyicisi gibi), eke düşmez.
  - `editor_probe` değişmeden geçer.
- **İmza:** `on_event` içindeki `Input` olayında metin `save_signature`'a gider; true ise "Kaydedildi" 3 s görünür.
- **Toplantı adresleri:** `onblur`'da kaydedilir.
- **Uygulama:** kısayol listesi `shortcut_list::shortcuts()`'tan, tuş kapakları `.key`.
- **Hesap:**
  - Fotoğraf `DirectoryPhotos`'tan, yoksa `Avatar`.
  - "Oturumu kapat" `settings.sign_out()`.
  - Sunucu kopyalama mevcut pano yoluyla (kişi kartındaki gibi).
- **Hakkında:** "Tanılama günlüğünü aç" `desktop::open_file(&state_dir())`, klasör yoksa önce oluşturulur.

- [ ] **Step 1: Testleri yaz** (`lib.rs` `settings_page`):
  - `the_delay_box_shows_only_for_after_a_delay`
  - `quiet_hours_are_off_while_notifications_are_off`
  - `the_signature_editor_is_a_vertical_card`
  - `meeting_hosts_save_on_blur`: yalnız işleyici bağlı mı.
  - `start_at_login_is_not_shown_yet`
  - `the_shortcut_list_has_every_group`
  - `the_account_card_shows_address_and_description`
  - `delete_password_shows_only_when_saved`
  - `about_shows_the_version`
  - `app/compose/editor.rs`: `a_signature_picture_stays_in_the_text`.
- [ ] **Step 2: Çalıştır, düştüğünü gör.**
- [ ] **Step 3: Uygula.**
- [ ] **Step 4: Çalıştır.** `cargo test -q -p postaci-app`, `editor_probe`, `compose_probe`.
- [ ] **Step 5: Kaydet.** "postaci-app: Ayarlar'da posta, takvim, uygulama, hesap ve hakkında"

### Task 12: Otomatik yanıtlar bölümü

**Files:**
- Create: `crates/postaci-app/src/settings/auto_replies.rs`
- Modify: `assets/app.css`
- Kaynak: `SettingsPage.xaml` (`AutoRepliesSection`)

**Interfaces:**
- Consumes: Task 8, `calendar::fields::{DateBox, TimeSelect}`.
- Produces: bölüm. Anahtar kartının açıklaması `status_text()`. "Yalnızca bu zaman aralığında" ve "Kuruluş dışı" açılır kartlarının açıklığı anahtarlarına bağlıdır. Metin kutuları her tuşta `edit`'e yazar. Kaydet `can_save()`; kaydederken halka; `has_changes()` yazısı; düğmenin altında hata ve başarı şeritleri.

- [ ] **Step 1: Testleri yaz** (`lib.rs` `settings_page`):
  - `auto_replies_follow_the_windows_order`
  - `the_range_opens_with_its_switch`
  - `save_is_off_without_a_change`
  - `unsaved_changes_say_so`
- [ ] **Step 2–4:** Düştüğünü gör, uygula, geçtiğini gör.
- [ ] **Step 5: Kaydet.** "postaci-app: Ayarlar'da otomatik yanıtlar"

### Task 13: Görünüm ve Yazı tipleri bölümleri

**Files:**
- Create: `crates/postaci-app/src/settings/{appearance.rs,fonts.rs}`, `crates/postaci-app/src/font_list.rs`
- Modify: `assets/app.css`
- Kaynak: `SettingsPage.xaml` (`AppearanceSection`, `FontsSection`), `FontSettingsTests.cs`

**Interfaces:**
- **`font_list.rs`:** `pub async fn installed() -> Vec<String>`. `fc-list : family` çalıştırır ve çekirdeğin `parse_fc_list`'ine verir; hata olursa boş liste. Uygulama başında bir kez okunur (`use_hook`).
- **Görünüm:** tema, renk seti açılır kartı (içeriği Task 14), saydam paneller, pencere başlığı ve yeniden başlatma şeridi, koyu iletiler; listeler; dil ve yeniden başlatma şeridi.
- **Yazı tipleri:**
  - Üç açılır kart, özetleriyle.
  - Örnekler seçilen yazı tipi ve boyutla, satır içi `font-family`/`font-size` ile çizilir; yazı tipi adı `font::ui_font_stack` süzgecinden geçer.
  - Arayüz kartının altında yeniden başlatma şeridi.

- [ ] **Step 1: Testleri yaz:**
  - `lib.rs` `settings_page`:
    - `appearance_has_the_linux_cards_after_the_color_set`
    - `the_title_bar_restart_bar_shows_after_a_change`
    - `the_language_restart_bar_shows_after_a_change`
    - `fonts_show_their_summaries`
    - `the_interface_sample_takes_the_chosen_font`: `font-family` içinde seçilen ad var.
  - `FontSettingsTests`'in kalanları ilgili yerde eşlenir. Zaten varsa adları `core-eslesme.md`'ye yazılır, yoksa eklenir: `message_html.rs` `reading_preferences_set_default_font_and_zoom_in_head`, `reading_override_forces_font_on_all_elements_and_defaults_change_nothing`, `font_names_cannot_break_out_of_css`, `plain_text_messages_inherit_the_reading_font`; `compose` `new_messages_are_wrapped_in_the_compose_font`.
- [ ] **Step 2–4:** Düştüğünü gör, uygula, geçtiğini gör.
- [ ] **Step 5: Kaydet.** "postaci-app: Ayarlar'da görünüm ve yazı tipleri"

### Task 14: Renk takımı paneli

**Files:**
- Create: `crates/postaci-app/src/settings/color_set.rs`
- Modify: `assets/app.css`
- Kaynak: `SettingsPage.ColorSet.cs`, `ColorSetSwatches.cs`

**Interfaces:**
- **Takım listesi:** `ColorSetBox`, kendi liste kutusu.
  - Düğmeye basınca açılır. Satırlarda dört nokta (vurgu, meşgul, belirsiz, dışarıda; sayfanın temasında) ve ad.
  - `role="listbox"`, oklar, Enter, Esc, odak düğmeye döner.
- **Örnek şerit ve Linux panel örneği:** değerler `--sample-*` satır içi değişkenleri olarak verilir; CSS onları kullanır.
- **Renk satırları:** beş grup başlığıyla. Her kutucuk bir düğmedir; erişilebilir adı "{ad}, Açık".
- **`ColorPicker`:**
  - Kutucuğun altında açılır.
  - Onaltılık kutu (geçersiz giriş uygulanmaz, kutu hata durumuna geçer), `<input type="color">` düğmesi, saydamlık kaydırıcısı (yalnız `index >= SHARED`).
  - Not satırı `editor.note`.
  - Vurgu satırında "Varsayılan vurguyu kullan".
  - Önizleme yerel sinyalde tutulur; 300 ms durunca ya da kapanınca `set_color`. Açılış rengi değişiklik sayılmaz.
- **Düğmeler:**
  - İçe aktar `rfd` (`.json`), Dışa aktar `desktop::save_file_dialog(name + ".json")`.
  - Sil: soru diyaloğu (mevcut `ChoiceDialog` kalıbı), yalnız `can_delete()`.
  - Hata şeridi kapatılabilir.

- [ ] **Step 1: Testleri yaz** (`lib.rs` `color_set_panel`):
  - `the_set_list_shows_dots_and_names`
  - `rows_come_in_five_groups_with_light_and_dark`
  - `the_opacity_slider_is_only_for_linux_keys`
  - `delete_shows_only_for_a_users_set`
  - `the_pickers_first_color_changes_nothing` (Review Focus 1; seçici bileşeninin durum işlevi ayrı bir saf işlevle sınanır)
  - `an_invalid_hex_is_not_applied`
- [ ] **Step 2–4:** Düştüğünü gör, uygula, geçtiğini gör.
- [ ] **Step 5: Kaydet.** "postaci-app: renk takımı paneli ve renk seçici"

### Task 15: Önizleme ve pencere sınaması

**Files:**
- Modify: `crates/postaci-app/examples/preview.rs`
- Create: `crates/postaci-app/examples/settings_probe.rs`

**Interfaces:**
- Consumes: bütün önceki görevler; `contacts_probe.rs`'in yardımcıları, aynı kalıpla.
- Produces:
  - **Önizleme sayfaları:** `settings <bölüm> light|dark` (sekiz bölüm), `settings-search`, `color-picker`.
  - **`settings_probe` denetimleri** (her biri `name: ok|FAIL`; sınama kendi geçici ayar klasörüyle çalışır, gerçek ayarlara dokunmaz):
    - `rail_opens_settings`
    - `sections_switch`
    - `ctrl_e_searches_and_opens_appearance` ("gorunum")
    - `quiet_hours_expander_opens`
    - `dark_theme_darkens_the_window`
    - `choosing_a_set_changes_the_accent`
    - `editing_a_built_in_selects_its_copy`
    - `transparency_off_makes_panels_solid`
    - `auto_reply_save_shows_the_banner`
    - `the_signature_says_saved`
    - `the_shortcut_list_opens`
- [ ] **Step 1: Sınamayı yaz** ve çalıştır. Eksik bir şey çıkarsa düzeltilir; her düzeltme önce bir SSR ya da çekirdek testiyle.
- [ ] **Step 2: Üç kez çalıştır.** `cargo run -q -p postaci-app --example settings_probe` → 3 koşuda hepsi ok, çıkış 0. `contacts_probe` 12/12, `calendar_probe` 21/21, `compose_probe` 14/14.
- [ ] **Step 3: Önizlemeleri üret ve bak** (açık ve koyu; 1000×700). Her bölüm XAML düzeniyle ve mockup `#pg-set` ile karşılaştırılır. Yüksek karşıtlık takımıyla bir kez de bütün sayfalar.
- [ ] **Step 4: Kaydet.** "postaci-app: Ayarlar önizlemesi ve pencere sınaması"

### Task 16: Belgeler ve son denetim

**Files:**
- Modify:
  - `docs/core-eslesme.md`: bütün "Aşama 6" satırları Rust test adlarıyla. `SettingsViewModel.cs` ve `SettingsSearch.cs` için yeni bölümler; Aşama 7'ye kalan üyeler orada "Aşama 7".
  - `docs/gelistirme.md`: "## Aşama 6: Ayarlar". Pencere denetimi tablosu, görsel denetim ve gerçek sunucu kontrol listesi ("bekliyor"):
    - otomatik yanıt okuma,
    - açma, metin, aralık, kaydetme ve kapatma,
    - oturumu kapatıp yeniden açma,
    - KWallet'te parolanın silinmesi,
    - yeniden başlatma.
  - `README.md`: 6 satırı; sonraki "7–8".
  - `CLAUDE.md`: Durum ve Komutlar (`settings_probe`, `gen-strings.py`).

- [ ] **Step 1: Belgeleri yaz.** Eşleşme tablosunda "Aşama 6 (ayarlar" yazan satır kalmaz: `grep -c "Aşama 6 (ayarlar" docs/core-eslesme.md` → 0.
- [ ] **Step 2: Bütün denetim.** `cargo test --workspace --all-targets` ve `cargo clippy --workspace --all-targets -- -D warnings`. `settings_probe`, `contacts_probe`, `calendar_probe`, `compose_probe`, `editor_probe` hepsi ok.
- [ ] **Step 3: Kaydet.** "Belge: Aşama 6 eşleşme tablosu, pencere denetimi ve sunucu kontrol listesi"
