# Aşama 4a: Takvimi okumak ve yanıtlamak — uygulama planı

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Takvim sayfası Linux'ta Windows'taki gibi çalışsın: hafta, gün ve ay görünümü, küçük ay, etkinlik ayrıntısı, davete yanıt, silme ve iptal (geri almayla), arka planda eşitleme; posta sayfasında davet, iptal ve yanıt iletileri kendi toplantı şeridini göstersin.

**Architecture:** Önceki aşamaların üç katmanı aynen. Mantık `postaci-core`'un yeni `calendar` modülünde: metin yardımcıları, ızgara yerleşimi, küçük ayın günleri, `CalendarViewModel` ve posta sayfasının `MeetingBand`'i. Dioxus'a bağlı değildir. Demo sunucusu `postaci-demo`'da takvim işlemlerini yanıtlar. `postaci-app` takvim sayfasını HTML öğeleriyle çizer: her blok mutlak konumlu bir `div`'dir, yerini çekirdek hesaplar.

**Tech Stack:** Rust stable, edition 2024, Dioxus 0.7.10 desktop (WebKitGTK), tokio, chrono, regex, url. Yeni crate yok.

**Spec:** [`docs/superpowers/specs/2026-12-13-asama-4a-takvim-design.md`](../specs/2026-12-13-asama-4a-takvim-design.md) (onaylı kısa tasarım) ve üst belge [`2026-12-10-postaci-linux-design.md`](../specs/2026-12-10-postaci-linux-design.md): 6, 7.3, 7.5, 7.8, 9. Önceki plan: [`2026-12-13-asama-3-yazma.md`](2026-12-13-asama-3-yazma.md).

## Kapsam

**Bu aşamada:** kısa tasarımın "Kapsam" bölümünün tamamı.

**Tasarımla üç fark (C# kaynağı kazanır; tasarım belgesi bu planla birlikte düzeltildi):**

| Tasarımda | Kaynakta, planda | Kaynak |
|---|---|---|
| Gün görünümünün başlığı "Pazartesi, 14 Aralık 2026" | `D` biçimi: "14 Aralık 2026 Pazartesi" (en-GB "Monday, 14 December 2026", en-US "Monday, December 14, 2026"). Biçim, mevcut `long_date`'in saatsiz hâli. | `CalendarViewModel.RangeText` |
| Davetteki eke tıklayınca posta sayfasının "aç" yolu | Windows dosyayı açmaz, "Farklı kaydet" sorar (posta sayfasının `save_as` yolu). | `CalendarPage.OnInvitationAttachmentClick` |
| Demoda "Teams bağlantılı çevrimiçi toplantı" | Windows demosundaki gibi: Teams yalnızca yer adı. Katılma bağlantısı olan toplantı "Hızlı görüşme"dir ve şirketin Jitsi sunucusundadır. | `DemoMailbox.BuildEvents` |

**Sonraki aşamalara kalanlar** (eşleşme tablosuna gerekçesiyle yazılır):

| Ne | Aşama |
|---|---|
| Etkinlik diyaloğu (yeni, düzenle, seriyi düzenle), uygunluk görünümü, yineleme, sürükleyerek taşıma ve boyutlandırma, boş saate çift tıklama, Ctrl+N. `CalendarSyncTests.Changes_wait_while_an_event_is_being_dragged`, `CalendarEditingTests`'in düzenleme, taşıma ve oluşturma satırları, `DeleteUndoTests.Moving_a_meeting_asks_with_send_update_on_the_button`. | 4b |
| Hatırlatıcılar: `ReminderWatcher`, `ReminderTiming`, `RemindersTests`'in hatırlatıcı satırları. Davet bildirimindeki yanıt düğmeleri (`RespondFromNotificationAsync`). | 7 |
| Katılımcıya tıklayınca kişi kartı | 5 |
| Takvim ayarları (`meeting_hosts` düzenleme, hatırlatıcılar) | 6 |

## Global Constraints

- **Kaynak:** Davranışın doğruluk kaynağı `D:\dev\code\ExchangeMail`, `deneme/duzen` dalı, `96d1e71` işlemesi (`git -C D:/dev/code/ExchangeMail show 96d1e71:<yol>`): `src/ExchangeMail.ViewModels/{CalendarViewModel,MeetingInvitationViewModel,MeetingText,MeetingLink,MeetingPrep,StatusKind}.cs`, `MainViewModel.cs`'in toplantı üyeleri, `src/ExchangeMail.App/Views/{CalendarPage.xaml,CalendarPage.xaml.cs,CalendarPage.BusyDays.cs}`, `src/ExchangeMail.App/Controls/WeekGridView.cs`, `src/ExchangeMail.Demo/{DemoMailbox,DemoEwsHandler}.cs`, `tests/ExchangeMail.Core.Tests/*.cs`. Yerleşim, sıra ve metin XAML'den gelir. Kısa tasarımla çelişirse kaynak kazanır. Görünüm Buzul'dur.
- **Dal:** `asama-4a`. Dal `asama-3`'ün (PR #7) üstünde, tasarım belgesinin işlemesinden açıldı. PR #7 birleşince `main`'e taşınır (`git rebase --onto main asama-3 asama-4a`).
- **Katman kuralı:** `postaci-core`'da `dioxus`, `rfd`, `keyring` ve `ashpd` olmaz. Uygulama bileşenlerinde mantık olmaz: blok yerleşimi, "Sil" düğmesinin görünüp görünmemesi ve şerit durumları çekirdekte hesaplanır.
- **Metinler:** bütün arayüz metinleri resx anahtarlarından gelir (`Calendar_*`, `Meeting_*`, `Invite_*`, `Prep_*`, `Response_*`, `Duration_*`, `Mail_Meeting*`, `Common_*`; hepsi `strings/generated.rs`'te). Kodda arayüz metni yazılmaz. Testler Türkçe metinle doğrular.
- **Ölçüler:** küçük ay sütunu 316 px (264–480), gündem en az 360 px, ayrıntılar 400 px (280–900). Saat yüksekliği 48 px, saat sütunu 60 px, "şimdi" noktası 10 px, blok en az 20 px. Açılışta 07:30'a (360 px) kaydırılır. Takvim sayfası (ayrıntılarda) 44 px. Ay listesindeki durum şeridi 4 px, saat sütunu 96 px. Saydamlık: bitmiş etkinlik 0,65, iptal edilmiş 0,55.
- **Palet:** her renk `var(--anahtar)` ile gelir; `lib.rs`'teki `the_style_sheet_and_the_editor_script_carry_no_colors` testi `app.css`'i tarar.
  - Durum renkleri: `--status-busy`, `--status-tentative`, `--status-away`, `--status-free`, `--status-cancelled`.
  - Blok tonları `color-mix(in srgb, var(--status-…) 20%, transparent)`; seçili blokta %40 (C# `0x33` / `0x66`).
  - "Şimdi" çizgisi `--now-line`. Küçük aydaki nokta `--unread`, bugünün dairesinde `--on-accent`. Bugün sütunu `color-mix(… var(--accent) 6% …)`, hafta sonu `color-mix(… var(--text) 3% …)`.
  - Yanıt renkleri: kabul `--success`, belirsiz `--status-tentative`, yanıt yok `--muted`, ret `--importance`.
- **Saat dilimi:** Exchange UTC döndürür. Gösterim ve gün hesabı oturum saatinin diliminde yapılır (`session.clock.now().timezone()`, `clock::Zone`). Testler sabit +03:00 saatle çalışır (`Clock::fixed`). Tüm gün etkinliği yerel gece yarısından gece yarısına sayılır. Günler `NaiveDate`'tir.
- **Ağ:** Exchange dışında istek yok, telemetri yok. "Toplantıya katıl" bağlantıyı sistemin tarayıcısında açar (`desktop::open_uri`), uygulama o adrese istek göndermez.
- **Günlük:** yalnızca işlem adı, HTTP durumu, süre ve hata türü yazılır (`diagnostics::log`, `error_text::kind`). Konu, adres, yer ve gövde yazılmaz.
- **Gerçek hesap:** yalnızca Task 13'te, kullanıcının kendi girdiği parolayla. Yazma yalnızca kullanıcının deneme için açtığı etkinlikler ve kendine gönderdiği davetlerle yapılır. Ekran görüntüsü gerçek posta kutusundan alınmaz; görsel denetim `--demo` ile yapılır.
- **Testler:** ağa çıkmaz (`FakeEwsServer` ya da `DemoTransport`). Zamana bağlı testler `start_paused` ile çalışır. Demo posta kutusunu kullanan görünüm modeli testleri `postaci-demo`'da durur, çünkü demo çekirdeğe bağlıdır, tersi değil.
- **Derleme:** `cargo test --workspace --all-targets` ve `cargo clippy --workspace --all-targets -- -D warnings` WSL'de ve CI'da geçer. Çekirdek ve demo testleri Windows'ta da geçer.
- **Kayıt mesajları:** Türkçe, sonunda `Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>`.
- **C# → Rust kuralları:** Aşama 2 planındaki kurallar aynen:
  - Adlar eşleşir.
  - `[ObservableProperty]` bir durum alanı olur.
  - Olay `broadcast` olur.
  - "Son gelen kazanır" nesil sayacıyla yapılır.
  - `DateTime.Now` ve `DateTime.Today` yerine `MailSession::clock` kullanılır.
  - C# testi aynı hazır yanıtlar ve doğrulamalarla, snake_case adla taşınır.
  - "Soru soran yoksa C#'taki gibi sormadan devam edilir" (`ConfirmAsync is null`).

## Review Focus

1. **Hızlı gezinme:** ‹ › art arda basılınca yalnızca son istenen haftanın etkinlikleri görünmeli. Geç gelen eski yanıt ekrana çizilmemeli ve yükleme halkasını söndürmemeli. → Task 5, `the_last_week_asked_for_wins`.
2. **Saat dilimi ve gün sınırı:** UTC verilen tüm gün etkinliği (`2026-10-25T21:00Z`–`2026-10-26T21:00Z`, +03:00) yalnızca 26 Ekim'e düşmeli. Gece yarısında biten etkinlik ertesi güne nokta koymamalı. Gece yarısını aşan etkinlik iki günün sütununda bölünmüş görünmeli. → Task 1, `an_all_day_event_given_in_utc_marks_only_its_local_day`; Task 3, `an_event_over_midnight_shows_on_both_days`.
3. **Kalabalık saat:** aynı saate düşen beş toplantı beş ayrı sütuna sığmalı. Hiçbiri ötekinin üstüne binmemeli. Süresiz (başlangıç = bitiş) etkinlik görünmez olmamalı. → Task 3, `five_overlapping_events_take_five_columns`, `an_event_without_length_takes_fifteen_minutes`.
4. **Yinelenen etkinlikte vazgeçmek:** "yalnızca bu mu, tüm seri mi" sorusunda Vazgeç seçilince sunucuya hiçbir silme gitmemeli. Seri seçilince silinen şey asıl kayıt olmalı, tekrar değil. → Task 7, `cancelling_the_scope_question_deletes_nothing`, `cancelling_a_recurring_meeting_series_removes_every_occurrence`.
5. **Takvimdeyken parola reddi:** takvim yüklerken ya da arka planda denetlerken sunucu 401 verirse sayfa bunu bir kez söylemeli, uygulama bir kez oturum açmaya dönmeli, sonraki denetimler istek göndermemeli. → Task 5, `a_refused_password_is_told_once_and_nothing_more_is_sent`.

---

### Task 1: Takvim metin yardımcıları, durum türü, boş/çakışma

**Files:**
- Create: `crates/postaci-core/src/calendar/mod.rs` (`pub mod format;` ve sonraki görevlerin modülleri, gün yardımcıları), `crates/postaci-core/src/calendar/format.rs`, `crates/postaci-core/src/calendar/fixtures.rs` (`#[cfg(test)]`)
- Modify: `crates/postaci-core/src/lib.rs` (`pub mod calendar;`), `crates/postaci-core/src/format/culture.rs` (kısaltılmış ay adları), `crates/postaci-core/src/format/mail_format.rs` (`long_day`, `time_of_day`, `month_year`, `weekday_name`, `short_weekday_name` açık sarmalayıcılar; `long_date_in` `long_day_in`'i kullanır)
- Kaynak: `CalendarFormat` (`Duration`, `BusyDays`, `Response`, `ResponseKind`), `MeetingText` (`Month`, `Day`, `When`, `Duration`, `RelativeDay`), `TimeStatus`, `StatusKinds.Of`

**Interfaces:**
- Produces:
  - `calendar::day_start(day: NaiveDate, zone: Zone) -> Time`: yerel gece yarısı. Yaz saati boşluğunda `earliest()` kullanılır.
  - `calendar::local(t: &Time, zone: Zone) -> NaiveDateTime`.
  - `format::StatusKind { Busy, Tentative, Away, Free, Cancelled }` ve `StatusKind::of(status: FreeBusyStatus, cancelled: bool) -> StatusKind`.
  - `format::AttendanceKind { Accepted, Tentative, NoResponse, Declined }`.
  - `format::duration(start: NaiveDateTime, end: NaiveDateTime, all_day: bool) -> String`: "30 dk", "1 sa 30 dk", "1 gün 2 sa". Tüm günde bitiş günü dahil sayılır. Bitiş başlangıçtan sonra değilse boş.
  - `format::busy_days(events: &[CalendarEvent], from: NaiveDate, to: NaiveDate, zone: Zone) -> BTreeSet<NaiveDate>`.
  - `format::response_text(e: &CalendarEvent) -> &'static str` ve `format::response_kind(e: &CalendarEvent) -> Option<AttendanceKind>`.
  - `format::month_abbrev(start: &Time, zone: Zone) -> String`: "ARA", kültürün büyük harfiyle.
  - `format::day_number(start: &Time, zone: Zone) -> String`.
  - `format::when(start: &Time, end: &Time, all_day: bool, zone: Zone) -> String`.
  - `format::meeting_duration(start: &Time, end: &Time, all_day: bool, zone: Zone) -> String`: "(1 sa 30 dk)", boşluklar `\u{a0}`.
  - `format::relative_day(start: &Time, now: &DateTime<Zone>) -> &'static str`: "Bugün", "Yarın" ya da "".
  - `format::TimeStatus`:
    - `of(calendar: &[CalendarEvent], start: &Time, end: &Time, own: Option<&CalendarEvent>) -> TimeStatus`
    - `is_free()`, `status_text() -> &'static str`, `conflict_subject() -> String`, `conflict_detail(zone: Zone) -> String`, `describe(zone: Zone) -> String` (C# `ToString`).
  - `mail_format::long_day(d: NaiveDate) -> String` (`D`), `time_of_day(t: NaiveDateTime) -> String` (`t`), `month_year(year: i32, month: u32) -> String` (`Y`), `weekday_name(d) -> &'static str`, `short_weekday_name(d) -> &'static str`.
  - `fixtures` (yalnız testte):
    - `zone() -> Zone` (+03:00)
    - `at(y, m, d, h, min) -> Time` (+03:00)
    - `event(id: &str, subject: &str, start: Time, end: Time) -> CalendarEvent` (toplantı değil, `Busy`)
    - `calendar_view(events: &[CalendarEvent]) -> String` (`FindItem` gövdesi)
    - `appointment(e: &CalendarEvent, extra: &str) -> String` (`GetItem` gövdesi; `extra` katılımcı ve gövde öğeleri)

- [ ] **Step 1: Testleri yaz** (`format.rs` içinde; C# testlerinin metin kısımları ve yeni sınırlar):
  - `durations_read_like_windows`: 30 dk → "30 dk"; 90 dk → "1 sa 30 dk"; 26 sa → "1 gün 2 sa"; tüm gün 1–2 Aralık → "2 gün"; bitiş = başlangıç → "".
  - `busy_days_leave_out_cancelled_and_recurring_events`.
  - `an_event_ending_at_midnight_does_not_mark_the_next_day`.
  - `an_all_day_event_given_in_utc_marks_only_its_local_day` (Review Focus 2): `2026-10-25T21:00Z`–`2026-10-26T21:00Z`, `is_all_day`, +03:00 → yalnız 26 Ekim.
  - `the_band_says_when_and_where_the_meeting_is` (C# `MeetingInvitationTests`): "Perşembe 3 Aralık · 14:00 – 15:30" ve "(1\u{a0}sa\u{a0}30\u{a0}dk)".
  - `an_all_day_meeting_says_so_without_a_duration`: "… · Tüm gün", süre boş. İki günlükte "Perşembe 3 Aralık – 4 Aralık · Tüm gün".
  - `a_meeting_into_the_next_day_names_both_days`: `D f` biçimi.
  - `the_month_is_short_and_in_capitals`: "ARA"; Şubat → "ŞUB"; en-GB → "DEC".
  - `today_and_tomorrow_are_named`.
  - `the_time_is_free_when_only_the_meeting_itself_and_free_time_are_there` (C#).
  - `a_conflict_names_the_first_event_and_counts_the_rest` (C#): `describe` → "Çakışıyor: Bütçe toplantısı 14:00 – 15:30 ve 1 etkinlik daha".
  - `declined_cancelled_and_free_events_leave_the_time_free`.
  - `a_cancelled_event_is_cancelled_whatever_its_free_busy`: `StatusKind::of(Busy, true) == Cancelled`; `OOF → Away`; `WorkingElsewhere`, `NoData → Free`.
  - `responses_read_as_windows_and_the_organizer_has_no_pill`.
  - `the_long_day_follows_the_culture`: tr "14 Aralık 2026 Pazartesi", en-GB "Monday, 14 December 2026", en-US "Monday, December 14, 2026". Kültür testte `format::set_culture` ile değişir ve sonda Tr'ye döner; mevcut kültür testlerinin yolunu izle.
- [ ] **Step 2:** Düştüğünü gör: `cargo test -p postaci-core calendar::format`.
- [ ] **Step 3:** Yaz. `when` için C# `MeetingText.When`'in üç dalı aynen; çok günlü dalda bitiş `long_date` ile (`f`) yazılır.
- [ ] **Step 4:** Geçtiğini gör. Mevcut `format` testleri de geçer (`cargo test -p postaci-core format`).
- [ ] **Step 5: Kaydet.** `postaci-core: takvim metinleri, durum türü ve boş/çakışma`

### Task 2: Hazırlık kartı ve toplantı bağlantısı

**Files:**
- Create: `crates/postaci-core/src/calendar/prep.rs`, `crates/postaci-core/src/calendar/link.rs`
- Kaynak: `MeetingPrep.cs` (`AttendanceText`, `AttendancePills`, `PendingText`, `AttendeeMark`), `MeetingLink.cs`

**Interfaces:**
- Consumes: `format::AttendanceKind`.
- Produces:
  - `prep::AttendancePill { pub kind: AttendanceKind, pub text: String }`.
  - `prep::AttendeeMark { pub name: String, pub kind: AttendanceKind, pub answer: String, pub role: String }`:
    - `AttendeeMark::from(attendees: &[Attendee], self_address: Option<&str>) -> Vec<AttendeeMark>`
    - `accessible_name() -> String`
  - `prep::attendance_pills(attendees: &[Attendee]) -> Vec<AttendancePill>`, `prep::attendance_text(..) -> Option<String>`, `prep::pending_text(..) -> Option<String>`. Altı ad sınırı, sonra "+N".
  - `link::find_meeting_link(join_url: Option<&str>, location: Option<&str>, body: Option<&str>, extra_hosts: &[String]) -> Option<String>`.
  - `link::parse_hosts(setting: &str) -> Vec<String>`.

- [ ] **Step 1: Testleri yaz:**
  - `MeetingPrepTests` → `attendance_counts_without_the_organizer_and_zeros`, `attendance_as_pills`, `who_declined_and_who_has_not_answered`.
    - Dördüncü C# testi (`Every_kind_has_its_styles_in_App_xaml`) Task 11'de CSS kuralı testi olur: `every_attendance_kind_has_its_colors`.
  - `RemindersTests`'in bağlantı satırları → `known_meeting_services_and_jitsi_are_recognized`, `only_meeting_services_count_and_the_organizations_own_hosts_can_be_added`, `meeting_addresses_without_a_scheme_are_recognized`, `exchanges_join_address_comes_first_then_the_location`.
  - Ek: `an_address_inside_an_email_is_no_link` (`ali@zoom.us`), `html_entities_in_the_body_are_decoded` (`&amp;` içeren Teams adresi doğru çözülür).
- [ ] **Step 2:** Düştüğünü gör: `cargo test -p postaci-core calendar::`.
- [ ] **Step 3:** Yaz.
  - Düzenli ifade C#'takinin aynısıdır. Rust `regex` geriye bakmayı (`(?<!…)`) desteklemez. Bunun yerine eşleşmenin başlangıcından önceki karakter elle denetlenir: harf, rakam, `_`, `@`, `.`, `-` ya da `/` ise eşleşme atlanır.
  - Adres `url::Url` ile çözülür.
  - HTML varlıkları `message_html`'deki çözücüyle çözülür (yoksa `&amp; &lt; &gt; &quot; &#39; &#N;` için küçük bir yardımcı yazılır).
- [ ] **Step 4:** Geçtiğini gör.
- [ ] **Step 5: Kaydet.** `postaci-core: toplantı hazırlık kartı ve katılma bağlantısı`

### Task 3: Izgara yerleşimi ve küçük ayın günleri

**Files:**
- Create: `crates/postaci-core/src/calendar/layout.rs`, `crates/postaci-core/src/calendar/month.rs`
- Kaynak: `WeekGridView.LayoutDay`, `IsAllDayLike`, `Covers`, `Chip` (satır sayısı), `DayColumn` (şimdi çizgisi); `CalendarViewModel.GetRange`; `CalendarView`'in altı haftalık ızgarası

**Interfaces:**
- Produces:
  - `layout::{HOUR_HEIGHT: f64 = 48.0, TIME_COLUMN_WIDTH: f64 = 60.0, NOW_DOT_SIZE: f64 = 10.0, MIN_BLOCK_HEIGHT: f64 = 20.0, MORNING_TOP: f64 = 360.0}`.
  - `layout::is_all_day_like(e: &CalendarEvent) -> bool`: tüm gün ya da ≥ 24 sa.
  - `layout::covers(e: &CalendarEvent, day: NaiveDate, zone: Zone) -> bool`.
  - `layout::all_day_indices(events: &[CalendarEvent], day: NaiveDate, zone: Zone) -> Vec<usize>`.
  - `layout::Block { pub index: usize, pub top: f64, pub height: f64, pub column: usize, pub columns: usize }`:
    - `index` `events` içindeki sıradır.
    - `height` çizilecek yüksekliktir: `max(20, h - 2)`.
  - `layout::layout_day(events: &[CalendarEvent], day: NaiveDate, zone: Zone) -> Vec<Block>`.
  - `layout::BlockText { pub subject_lines: u32, pub show_time: bool }` ve `layout::block_text(height: f64) -> BlockText`.
    - 6 px dolgu, 16 px konu satırı, 15 px saat satırı.
    - `subject_lines` 1–3 arasında kalır.
    - Sığmazsa `show_time = false`.
  - `layout::now_line_top(time: NaiveTime) -> f64`.
  - `month::CalendarRange { Day, Week, Month }`.
  - `month::range_of(anchor: NaiveDate, range: CalendarRange, first_day: Weekday) -> (NaiveDate, NaiveDate)`: bitiş hariç.
  - `month::first_day_of_week() -> Weekday`: kültürden.
  - `month::month_grid(year: i32, month: u32, first_day: Weekday) -> Vec<NaiveDate>`: 42 gün; ayın ilk günü ilk satırda.
  - `month::weekday_headers(first_day: Weekday) -> Vec<&'static str>`: kısa adlar, "Pzt" sırasıyla.
- Algoritma (`layout_day`, C#'tan aynen; çizilmeyen tek karar budur):

```text
items = events, tüm gün benzeri olmayanlar; start = max(yerel başlangıç, gün), end = min(yerel bitiş, gün+1)
        tut: end > start  ya da  (start == end ve gün içinde)
sırala: start artan, sonra (end - start) azalan
küme boş değilse ve start >= küme_sonu → kümeyi bitir (her bloğa columns = sütun sayısı)
sütun = bitişi <= start olan ilk sütun; yoksa yeni sütun; o sütunun bitişi = etkin_bitiş (süresizde start + 15 dk)
küme_sonu = küme boşsa etkin_bitiş, değilse max(küme_sonu, etkin_bitiş)
top = (start - gün) saat * 48; height = max(20, (etkin_bitiş - start) saat * 48 - 2)
```

- [ ] **Step 1: Testleri yaz:**
  - `blocks_sit_at_their_times`: 09:00–10:30 → top 432, height 70.
  - `overlapping_events_share_the_width`: 09–11 ve 10–12 → iki sütun; 13–14 → yeni küme, tek sütun.
  - `a_column_freed_in_a_cluster_is_used_again`.
  - `five_overlapping_events_take_five_columns` (Review Focus 3).
  - `an_event_without_length_takes_fifteen_minutes` (Review Focus 3): height `max(20, 12 - 2) = 20`.
  - `an_event_over_midnight_shows_on_both_days` (Review Focus 2): 23:00–01:00 → ilk gün top 1104, ertesi gün top 0.
  - `all_day_and_long_events_go_to_the_all_day_row`: tüm gün etkinliği ve 25 saatlik etkinlik `all_day_indices`'te, `layout_day`'de yok.
  - `an_all_day_event_given_in_utc_sits_on_its_local_day`.
  - `the_block_text_fits_its_height`: satır sayısı `floor((h - 6 - 15) / 16)`; 20 → (1, false); 36 → (1, false); 40 → (1, true); 48 → (1, true); 70 → (3, true); 200 → (3, true).
  - `the_now_line_follows_the_clock`: 07:30 → 360.
  - `the_week_starts_on_the_cultures_first_day`: Çarşamba 16 Aralık 2026 → Pzt 14 – Pzt 21; `Weekday::Sun` → Paz 13 – Paz 20.
  - `a_day_and_a_month_range`.
  - `the_small_month_shows_six_weeks_from_the_first_day`: Aralık 2026, Pzt → ilk hücre 30 Kasım, 42 hücre.
  - `weekday_headers_start_on_the_first_day`.
- [ ] **Step 2:** Düştüğünü gör: `cargo test -p postaci-core calendar::layout calendar::month`.
- [ ] **Step 3:** Yaz.
- [ ] **Step 4:** Geçtiğini gör.
- [ ] **Step 5: Kaydet.** `postaci-core: takvim ızgarasının yerleşimi ve küçük ayın günleri`

### Task 4: Etkinlik satırı ve ayrıntı

**Files:**
- Create: `crates/postaci-core/src/calendar/entry.rs`
- Kaynak: `CalendarEntryViewModel`, `CalendarDetailViewModel`, `CalendarDay`
- Test: modül içi; C# `EventDetailCardTests` (8)

**Interfaces:**
- Consumes: Task 1–2.
- Produces:
  - `entry::CalendarEntry { pub event: CalendarEvent, pub day: NaiveDate }`. Yöntemler:
    - `day_header(today: NaiveDate) -> String`: "Bugün · Pazartesi, 14 Aralık".
    - `time_text(zone) -> String`, `start_text(zone) -> String`.
    - `subject() -> String`: "İptal edildi: " öneki, boşsa `Common_NoSubject`.
    - `opacity(now: &DateTime<Zone>) -> f32`.
    - `has_location()`, `location()`.
    - `response_text()`, `response_kind()`, `has_response_pill()`, `has_response_line()`.
    - `accessible_name(now: &DateTime<Zone>) -> String`.
    - `can_edit()`, `status() -> StatusKind`.
  - `entry::CalendarDetail` (C# `CalendarDetailViewModel`). `pub fn new(source: CalendarEventDetail, allow_remote: bool, is_series: bool, join_url: Option<String>, self_address: Option<String>, status: Option<TimeStatus>) -> CalendarDetail`. Alan adı `source`. Yöntemler C#'takilerin snake_case adlarıdır:
    - Kimlik ve başlık: `event()`, `subject()`, `join_url()`, `has_join_url()`, `join_tooltip()` (sunucu adıyla).
    - İzinler: `can_edit()`, `can_respond()`, `can_delete()`, `is_organizer()`.
    - Zaman: `month_text(zone)`, `day_text(zone)`, `when_text(zone)`, `duration_text(zone)`, `relative_day_text(now)`.
    - Yer: `place_text()`, `has_place()`.
    - Yanıt: `is_accepted()`, `is_tentative()`, `is_declined()`, `status() -> Option<&TimeStatus>`, `show_toolbar_separator()`.
    - Kişiler: `attendee_marks()`, `optional_attendee_marks()`, `has_attendees()`, `has_optional_attendees()`, `attendance_pills()`, `pending_text()`, `has_pending()`.
    - Ekler ve kart: `attachments() -> &[AttachmentInfo]`, `has_attachments()`, `has_people()`, `show_attachments_divider()`, `has_prep_card()`.
    - Gövde: `has_body()`, `body_html() -> String`: gövde HTML ise olduğu gibi, düz metinse `message_html::text_body` ile.

- [ ] **Step 1: Testleri yaz:**
  - `EventDetailCardTests` (8) → `a_plain_appointment_has_no_card`, `a_meeting_shows_its_people_without_lines`, `the_organizer_line_is_left_out_when_you_organize`, `the_organizer_comes_first_once_and_you_are_marked`, `your_own_meeting_says_you_organize_it_and_offers_no_answers`, `whether_the_time_is_free_shows_only_while_your_answer_is_awaited`, `files_alone_make_a_card_without_a_line_above_them`, `a_line_divides_the_people_from_the_files`.
  - Ek:
    - `only_your_own_events_your_meetings_and_cancelled_ones_can_be_deleted`: katılımcı olunan, iptal edilmemiş toplantıda `can_delete() == false`; iptal edilmişte `true`; kendi randevunda `true`.
    - `a_cancelled_entry_says_so_and_fades`: konu "İptal edildi: …"; saydamlık 0,55; bitmiş etkinlik 0,65; gelecek etkinlik 1.
    - `an_entry_before_the_range_is_listed_under_the_first_day` (`day_header` "Bugün · …" ve "Yarın · …").
- [ ] **Step 2:** Düştüğünü gör: `cargo test -p postaci-core calendar::entry`.
- [ ] **Step 3:** Yaz.
- [ ] **Step 4:** Geçtiğini gör.
- [ ] **Step 5: Kaydet.** `postaci-core: takvim satırı ve etkinlik ayrıntısı`

### Task 5: `CalendarViewModel`: yükleme, gezinme, seçim, küçük ayın noktaları, eşitleme

**Files:**
- Create: `crates/postaci-core/src/calendar/view_model.rs`
- Kaynak: `CalendarViewModel` (`InitializeAsync`, `GetRange`, `Today/Previous/Next`, `LoadAsync`, `Show`, `BackgroundRefreshAsync`, `ConcernsCalendarAsync`, `FindBusyDaysAsync`, `LoadDetailAsync`, `DetailOf`, `ShowEventAsync`, `DownloadAttachmentAsync`); `CalendarPage.BusyDays.cs`'in okuma kuralları (çekirdeğe taşınır)
- Test: modül içi, `FakeEwsServer`; C# `CalendarSyncTests` (Task 5'e düşen 6 test), `RemindersTests.The_calendar_offers_to_join_the_meeting_of_the_selected_event`

**Interfaces:**
- Consumes: Task 1–4; `Model`, `MailSession`, `UndoOffer`, `Confirmation`, `ConfirmFn` (`mail::main`).
- Produces:
  - `view_model::RecurrenceScope { Occurrence, Series }`.
  - `view_model::ScopeFn = Arc<dyn Fn(String, String) -> Pin<Box<dyn Future<Output = Option<RecurrenceScope>> + Send>> + Send + Sync>`: başlık ve soru alır; `None` vazgeçmektir.
  - `view_model::CalendarNotice { PasswordRefused }`: bir kez gönderilir.
  - `view_model::CalendarState` (`Clone, PartialEq, Default`). Alanlar:
    - `anchor: NaiveDate`, `range: CalendarRange` (varsayılan `Week`)
    - `events: Vec<CalendarEntry>`, `selected: Option<String>` (öğe kimliği), `detail: Option<CalendarDetail>`
    - `is_loading`, `is_loading_detail`, `error_message: Option<String>`, `status_text: String`, `undo: Option<UndoOffer>`
    - `shown_month: (i32, u32)`, `busy_days: BTreeSet<NaiveDate>`
    - `redraws: u64`: her `show` bir artırır; C#'taki `EventsReloaded`.
  - `CalendarState`'in yöntemleri:
    - `range_bounds(first_day: Weekday) -> (NaiveDate, NaiveDate)`
    - `range_text(first_day) -> String`: gün `long_day`, hafta `day_range(start, end - 1)`, ay `month_year`.
    - `is_grid_mode()`, `day_count()`, `is_empty()`, `selected_entry()`
    - `days(today: NaiveDate) -> Vec<(String, Vec<usize>)>`: ay listesinin başlıkları ve satır sıraları.
  - `CalendarViewModel` (`Clone`; `Arc<Inner>`). Yaratma ve erişim:
    - `new(session: Arc<MailSession>) -> Self`: `anchor` oturum saatinin bugünü, `shown_month` bugünün ayı.
    - `state() -> &Model<CalendarState>`, `notices() -> broadcast::Receiver<CalendarNotice>`.
    - `set_confirm(f)`, `set_ask_scope(f)`.
  - Yükleme ve gezinme:
    - `async initialize()`: yalnız ilk çağrıda yükler.
    - `async load()`, `async refresh()`.
    - `async go_to_today()`, `async previous()`, `async next()`.
    - `async set_range(r: CalendarRange)`, `async go_to_day(day: NaiveDate)`: `anchor`'ı değiştirir, `shown_month`'ı ona getirir, yükler.
  - Seçim ve ayrıntı:
    - `async select(id: Option<&str>)`: ayrıntıyı okur; son gelen kazanır.
    - `close_detail()`: `select(None)`'un eşzamanlı kısayolu.
    - `async show_event(item_id: &str, start: Time)`.
  - Küçük ay:
    - `async show_month(year: i32, month: u32)`: `shown_month`'ı ayarlar. O ayın noktalarını bir kez okur: ilk günden 7 gün öncesinden, ayın bitişinden 14 gün sonrasına. Hata olursa ay "okunmadı" sayılır ve günlüğe yazılır.
    - `previous_month()` ve `next_month()` da `show_month`'ı çağırır.
  - Eşitleme:
    - `async background_refresh()`
    - `async concerns_calendar(events: &[MailboxEvent]) -> bool`
  - Durum satırı ve ek:
    - `dismiss_error()`, `show_status(String)`, `show_error(String)`
    - `async download_attachment(info: &AttachmentInfo) -> Result<AttachmentContent, EwsError>`
- Kurallar:
  - **Gezinme:** `load` her çağrıda nesli artırır. Yanıt geldiğinde nesil değiştiyse yanıt atılır ve `is_loading`'e dokunulmaz.
  - **`show` (C# `Show`):**
    - Seçili etkinlik aynı kimlikle yeniden geldiyse seçili kalır.
    - Etkinlik değişmediyse (aynı `CalendarEvent`, değişiklik anahtarı dahil) ve ayrıntısı o etkinliğinse ayrıntı yeniden okunmaz. Aksi hâlde okunur.
    - `status_text` "{n} etkinlik" olur; etkinlik yoksa boş.
    - Aralığın günleri için `busy_days` güncellenir: aralıktakiler silinir, `busy_days(events)` eklenir.
    - `redraws` artar.
  - **`background_refresh`:**
    - `initialize` olmadan bir şey yapmaz.
    - Çalışırken yeniden çağrılırsa bittikten sonra bir kez daha çalışır.
    - `is_loading` iken bir şey yapmaz.
    - Bu arada aralık ya da nesil değiştiyse sonucu atar.
    - Etkinlikler aynıysa `show` çağrılmaz.
    - Hata günlüğe yazılır (`"Calendar background refresh"`, tür), ekrana gelmez.
  - **`concerns_calendar`:**
    - `initialize` olmadan `false`.
    - Boş grup `true`.
    - Takvim klasörünün kimliği bir kez `get_folder_id("calendar")` ile okunur; okunamazsa `true`.
  - **Hata:**
    - `PasswordRefused` → `error_message = Mail_PasswordRefused` ve `CalendarNotice::PasswordRefused` (yalnız ilk kez).
    - Yükleme hatası → `Calendar_LoadFailed`; ayrıntı hatası → `Calendar_OpenFailed`.
  - **Ayrıntı (`DetailOf`):**
    - `link::find_meeting_link(join_url, location, body, parse_hosts(meeting_hosts))`.
    - `self_address = account.email`.
    - `status = TimeStatus::of(events, start, end, Some(&event))`.
    - `allow_remote = preferences.always_show_remote_images`.
  - **`show_event`:** etkinliğin yerel gününe gider (`go_to_day`; aynı günse `load`). Sonra şu sırayla seçer: kimlik, yoksa aynı başlangıç, yoksa önceki seçim.

- [ ] **Step 1: Testleri yaz** (`fixtures` ile, saat `Clock::fixed(at(2026,12,16,10,0))`):
  - `CalendarSyncTests` →
    - `an_event_added_elsewhere_shows_up_at_the_next_check`
    - `nothing_is_redrawn_when_nothing_changed` (`redraws` değişmez)
    - `the_selected_event_stays_selected_with_its_details_when_another_changes` (`GetItem` sayısı değişmez)
    - `the_details_come_back_when_the_list_dropped_the_selection_while_reloading`. Rust'ta liste seçimi bırakmaz. Test değiştirilmiş etkinliğin ayrıntısının yeniden okunduğunu doğrular. Kayda `Ruling:` düşülür.
    - `nothing_is_read_before_the_calendar_was_opened`
    - `only_changes_in_the_calendar_folder_concern_it`
  - `RemindersTests` → `the_calendar_offers_to_join_the_meeting_of_the_selected_event`.
  - Yeni:
    - `the_first_open_loads_this_week_once`: iki kez `initialize`, tek `FindItem`. İstekteki `CalendarView` `StartDate`/`EndDate` +03:00'te 14 Aralık 00:00 – 21 Aralık 00:00.
    - `previous_next_and_today_move_by_the_range`: hafta 7 gün, gün 1, ay 1 ay; her biri bir `FindItem`.
    - `the_last_week_asked_for_wins` (Review Focus 1): ilk `FindItem` `FakeReply::After(200 ms, …)` ile eski haftayı, ikincisi hemen yeni haftayı döndürür. `next` iki kez beklenmeden başlatılır. Sonunda olaylar yeni haftanınkidir ve `is_loading == false`. `start_paused`.
    - `the_range_text_names_the_day_the_week_or_the_month`: "16 Aralık 2026 Çarşamba", "14–20 Aralık 2026", "Aralık 2026".
    - `selecting_reads_the_details_and_the_newest_selection_wins`: yavaş ilk `GetItem`.
    - `a_failed_load_says_so_and_can_be_dismissed`: "Takvim yüklenemedi: …".
    - `the_small_month_reads_each_month_once_and_a_failure_is_tried_again`.
    - `the_loaded_range_refreshes_its_busy_days`.
    - `showing_an_event_goes_to_its_day_and_selects_it`.
    - `a_refused_password_is_told_once_and_nothing_more_is_sent` (Review Focus 5): `FindItem` 401. `notices`'ten tek `PasswordRefused`. Ardından `background_refresh` ve `load` sunucuya yeni istek göndermez (`server.operations().len()` değişmez). İkinci bildirim yok.
- [ ] **Step 2:** Düştüğünü gör: `cargo test -p postaci-core calendar::view_model`.
- [ ] **Step 3:** Yaz. Durum yapısı ve nesil sayaçları `mail::main`'deki `Work` düzenini izler: kilit await boyunca tutulmaz, görevler `AbortHandle` ile durdurulur.
- [ ] **Step 4:** Geçtiğini gör; `cargo test -p postaci-core` tamamı.
- [ ] **Step 5: Kaydet.** `postaci-core: takvim görünüm modeli, gezinme, ayrıntı ve eşitleme`

### Task 6: Demo takvimi

**Files:**
- Modify: `crates/postaci-demo/src/mailbox.rs` (`DemoEvent`, `DemoMailbox.events`, `DemoMessage.meeting_event_id`, `deleted_events`), `crates/postaci-demo/src/transport.rs` (`FindItem` `CalendarView`, `GetItem` etkinlik/seri/toplantı iletisi, `DeleteItem`, `MoveItem` etkinlik, `CreateItem` `AcceptItem`/`TentativelyAcceptItem`/`DeclineItem`/`RemoveItem`, `GetFolder` `calendar`)
- Kaynak: `DemoMailbox.BuildEvents` ve olayların iletilerle bağı, `DemoEwsHandler`'ın `#region Calendar` bölümü ile `Respond`, `MeetingFields` ve `MoveItem` dalları
- Test: `transport.rs` testleri; C# `DemoMailboxTests` → `the_working_week_lies_in_the_week_the_calendar_shows`, `calendar_week_contact_list_and_directory_are_filled` (yalnız takvim kısmı; kişiler Aşama 5)

**Interfaces:**
- Produces:
  - `DemoEvent { pub id, pub subject, pub start: DateTime<FixedOffset>, pub end, pub location, pub organizer: DemoPerson, pub attendees: Vec<DemoPerson>, pub is_all_day: bool, pub free_busy: &'static str, pub my_response: &'static str, pub body_html: String, pub series_id: Option<String>, pub is_cancelled: bool }` ve `is_recurring()`.
  - `DemoMailbox.events: Vec<DemoEvent>`. Olaylar C#'taki 17 etkinliğin aynısıdır, aynı günlere düşer: "bu hafta"nın pazartesisi kültürün ilk gününe göre bulunur.
  - Gelen Kutusu'ndaki davet, iptal ve yanıt iletileri `meeting_event_id` ile şu olaylara bağlanır:
    - davet → "Müşteri hazırlığı" (`NoResponseReceived`)
    - iptal → iptal edilmiş "Tedarikçi değerlendirmesi"
    - yanıt → "Haftalık özet"
  - Seri asıl kaydının kimliği `series:<series_id>` biçimindedir; `GetItem` onu serinin ilk tekrarıyla yanıtlar.
- Davranışlar (C#'taki gibi):
  - Yanıtlanan davet Silinmiş Öğeler'e gider.
  - Ret ve `RemoveItem` olayı takvimden çıkarır.
  - Kabul olayı `Accept`/`Busy`, belirsiz `Tentative`/`Tentative` yapar.
  - Silinmiş Öğeler'e taşınan olay `deleted_events`'te tutulur, `calendar`'a geri taşınınca döner.
  - `DeleteItem` bir seriyi asıl kaydıyla bütünüyle siler.
  - Katılımcıların yanıtları C#'taki sırayla dağılır (`i % 3 == 2` belirsiz, öteki kabul).
- [ ] **Step 1: Testleri yaz:**
  - `the_working_week_lies_in_the_week_the_calendar_shows`: Türkçe ve en-US kültürüyle.
  - `the_calendar_week_is_filled`: bu hafta ≥ 10 etkinlik; bir tüm gün etkinliği, bir iptal edilmiş, bir Jitsi bağlantılı, bir yinelenen var.
  - `answering_the_invitation_files_it_and_the_meeting_takes_the_answer`.
  - `declining_takes_the_meeting_off_the_calendar`.
  - `an_event_moved_to_deleted_items_comes_back`.
  - `deleting_a_series_by_its_master_removes_every_occurrence`.
  - `a_meeting_message_carries_its_meeting`: `client.get_meeting_invitation` saat, yer ve takvim kimliğini döndürür.
- [ ] **Step 2:** Düştüğünü gör: `cargo test -p postaci-demo`.
- [ ] **Step 3:** Yaz. `mailbox.rs`'in baştaki "takvim kendi aşamasında gelir" yorumu ve `find_item`'daki boş takvim dalı güncellenir.
- [ ] **Step 4:** Geçtiğini gör; `cargo test -p postaci-demo` tamamı (eski testler de).
- [ ] **Step 5: Kaydet.** `postaci-demo: takvim haftası, davet yanıtları ve takvim işlemleri`

### Task 7: Silme, iptal, geri alma ve yanıt verme

**Files:**
- Modify: `crates/postaci-core/src/calendar/view_model.rs`
- Create: `crates/postaci-demo/src/calendar_tests.rs` (`#[cfg(test)] mod calendar_tests;` `lib.rs`'e)
- Kaynak: `CalendarViewModel.DeleteAsync`, `RestoreAsync`, `RespondAsync`, `Answered`
- Test:
  - `view_model.rs` içinde `FakeEwsServer` ile: `CalendarEditingTests`'in silme ve iptal satırları, yanıt.
  - `calendar_tests.rs` içinde demo ile: `DeleteUndoTests`'in takvim satırları.

**Interfaces:**
- Consumes: Task 5 (`set_confirm`, `set_ask_scope`, `UNDO_LASTS`), Task 6 (demo).
- Produces:
  - `async delete()`.
  - `async undo()` ve `dismiss_undo()`.
  - `async respond(response: MeetingResponse)`.
- Kurallar:
  - **Sınıflama:** `cancel_meeting = is_organizer && is_meeting && !is_cancelled`; `undoable = !cancel_meeting && !is_recurring`.
  - **Soru:** yinelenende kapsam sorusu sorulur, ve bu soru aynı zamanda onaydır. Başlık ve soru, iptalse `Calendar_RecurringCancel*`, değilse `Calendar_RecurringDelete*` anahtarlarından gelir. Yinelenen olmayan bir toplantıyı iptal etmek önce onay ister (`Calendar_CancelMeetingTitle`, `Calendar_CancelMeetingQuestion`, düğmede `Calendar_CancelMeetingTitle`).
  - **Geri alınabilen silme:** `move_items_to([id], "deleteditems")` çağrılır, seçim bırakılır, takvim yüklenir. `Mail_UndoDeleted` metniyle geri alma önerilir; öneri `UNDO_LASTS` sonra kendiliğinden kapanır.
  - **Geri al:** öğe `move_items_to([yeni_id], "calendar")` ile geri taşınır ve takvim yüklenir.
  - **Geri alınamayan silme:** seri seçildiyse silinecek kimlik `get_recurring_master`'ınkidir. `delete_appointment(id, cancel_meeting)` çağrılır, seçim bırakılır, takvim yüklenir.
  - **Hatalar:** silme hatası `Common_DeleteFailed` ile gösterilir; geri alma hatası iletinin kendisiyle (posta listesindeki gibi).
  - **Yanıt:** verilmiş yanıt yeniden gönderilmez; durum bir kez güncellenir, böylece düğmeler geçerli yanıtı gösterir. Başarıda takvim yüklenir ve `status_text` `Meeting_Accepted`, `Meeting_TentativeSent` ya da `Meeting_Declined` olur. Hatada `Meeting_ResponseFailed` gösterilir.
- [ ] **Step 1: Testleri yaz:**
  - `FakeEwsServer` (`view_model.rs`):
    - `cancelling_a_recurring_meeting_series_removes_every_occurrence` (C#): `GetItem` asıl kayıt için çağrılır; `DeleteItem` `MASTER` kimliğiyle ve `SendMeetingCancellations="SendToAllAndSaveCopy"` ile gider.
    - `cancelling_the_scope_question_deletes_nothing` (C# `Cancelling_the_choice_opens_no_editor_and_deletes_nothing`'in silme kısmı; Review Focus 4): `DeleteItem` ve `MoveItem` sayısı 0.
    - `choosing_the_occurrence_deletes_only_that_occurrence`.
    - `an_answer_already_given_is_not_sent_again`.
    - `a_failed_answer_shows_and_the_buttons_keep_the_answer_that_holds`.
    - `answering_reloads_and_says_what_was_sent`.
    - `the_undo_offer_closes_by_itself` (`start_paused`).
  - Demo (`calendar_tests.rs`):
    - `deleting_an_own_event_asks_nothing_and_undo_puts_it_back` (C#)
    - `cancelling_a_meeting_still_asks_with_the_action_on_the_button_and_offers_no_undo` (C#)
    - `removing_a_cancelled_meeting_asks_nothing_and_can_be_undone`
- [ ] **Step 2:** Düştüğünü gör: `cargo test -p postaci-core calendar::view_model` ve `cargo test -p postaci-demo calendar_tests`.
- [ ] **Step 3:** Yaz.
- [ ] **Step 4:** Geçtiğini gör.
- [ ] **Step 5: Kaydet.** `postaci-core: takvimde silme, iptal, geri alma ve yanıt`

### Task 8: Posta sayfasındaki toplantı şeridi

**Files:**
- Create: `crates/postaci-core/src/calendar/band.rs`
- Modify:
  - `crates/postaci-core/src/mail/list.rs`: `MailState.invitation: Option<MeetingBand>` ve şerit yöntemleri.
  - `crates/postaci-core/src/mail/main.rs`: toplantı iletisi açılınca toplantı okunur; `is_meeting_message` `band`'e taşınır; `MailEvent::ShowInCalendar`.
  - `crates/postaci-core/src/mail/actions.rs`: yanıt, takvimden kaldırma, takvimde gösterme.
  - `crates/postaci-demo/src/calendar_tests.rs`.
- Kaynak: `MeetingInvitationViewModel.cs` (`MeetingReply` dahil); `MainViewModel`'in `IsMeetingRequest`, `IsMeetingCancellation`, `IsMeetingReply`, `ShowsMeetingBand`, `MeetingBandName`, `InvitationAsync`, `RespondToMeetingAsync`, `RemoveFromCalendarAsync` üyeleri
- Test: `band.rs` içinde; `main.rs`/`actions.rs` testlerinde `FakeEwsServer` ile; demo ile `calendar_tests.rs`. C# `MeetingInvitationTests` (Task 1'de taşınanlar dışındakiler), `MeetingCancellationTests` (7), `MeetingReplyTests` (5).

**Interfaces:**
- Consumes: Task 1 (`TimeStatus`, `when`, `meeting_duration`, `month_abbrev`, `day_number`), Task 6.
- Produces:
  - `band::is_invitation(class: &str) -> bool`, `band::is_cancellation(class: &str) -> bool`, `band::reply_response_of(class: &str) -> Option<ResponseType>`, `band::is_meeting_message(class: &str) -> bool`.
  - `band::MeetingReply { pub responder: String, pub response: ResponseType }`.
  - `band::MeetingBand`:
    - Yaratma: `new(meeting: MeetingInvitation, calendar: &[CalendarEvent], is_cancellation: bool, reply: Option<MeetingReply>) -> MeetingBand`.
    - Tür: `is_cancellation()`, `is_reply()`, `is_invitation()`.
    - Yanıt metni: `reply_text()`, `reply_kind() -> AttendanceKind`.
    - Takvimden kaldırma: `is_removed_from_calendar()`, `can_remove_from_calendar()`, `mark_removed_from_calendar()`.
    - Boş/çakışma: `show_status()`, `status() -> &TimeStatus`.
    - Görünüm: `day_opacity() -> f32`, `month_text(zone)`, `day_text(zone)`, `when_text(zone)`, `duration_text(zone)`, `place_text()`, `has_place()`.
    - Verilmiş yanıt: `response() -> ResponseType`, `is_answered()`, `show_buttons()`, `answered_text()`, `change_response()`.
    - Takvime geçiş: `calendar_item_id() -> String`, `calendar_start() -> Time`.
    - Erişilebilirlik: `accessible_name(zone) -> String`.
  - `MailState`'e eklenenler:
    - `invitation: Option<MeetingBand>`
    - `is_meeting_request()`, `is_meeting_cancellation()`, `is_meeting_reply()`: açık iletinin sınıfından.
    - `shows_meeting_band()`, `meeting_band_name() -> &'static str`.
  - `MainViewModel`'e eklenenler:
    - `async respond_to_meeting(response: MeetingResponse)`
    - `async remove_from_calendar()`
    - `change_response()`
    - `show_in_calendar()`: `MailEvent::ShowInCalendar { item_id: String, start: Time }` gönderir.
- Kurallar:
  - **Toplantının okunması:** toplantı iletisinin ayrıntısı geldikten sonra `get_meeting_invitation(id)` ve `find_appointments(start, end)` okunur. Ancak bundan sonra `current` ile `invitation` birlikte konur. Hata olursa `invitation = None` olur ve günlüğe yazılır (`"Reading a meeting invitation's meeting"`). Davette şerit bu durumda yalnız düğmeleri gösterir.
  - **Yanıtlayan:** `MeetingReply.responder` iletinin göndereninin adıdır (`from.display`).
  - **Kesinti:** Başka satır seçilirse toplantı okuması nesil sayacıyla kesilir.
  - **Yanıt verme:** Düz satır `remove_from_list` ile listeden çıkar. Konuşma satırında yanıt `current.detail.item_id`'ye gönderilir ve liste baştan okunur. Durum satırı `Meeting_*` metnini gösterir.
  - **Takvimden kaldırma:** `remove_meeting_from_calendar(current id)` çağrılır. Ardından şerit `mark_removed_from_calendar` olur ve durum satırı `Meeting_RemovedFromCalendar` gösterir. Hatada hata şeridi çıkar.
- [ ] **Step 1: Testleri yaz:**
  - `MeetingInvitationTests` →
    - `an_answer_given_elsewhere_shows_instead_of_the_buttons_until_changed`
    - `not_answered_yet_shows_the_buttons`
    - `opening_an_invitation_shows_its_meeting_with_the_message` (`FakeEwsServer`)
    - `the_demo_invitation_is_for_a_meeting_in_the_calendar_and_answering_it_files_it_away` (demo)
  - `MeetingCancellationTests` →
    - `while_the_meeting_is_in_the_calendar_the_band_offers_to_remove_it`
    - `a_meeting_already_off_the_calendar_shows_as_removed`
    - `an_invitation_still_asks_for_an_answer`
    - `removing_from_the_calendar_answers_the_cancellation_with_remove_item`
    - `a_cancellation_without_the_meetings_times_takes_them_from_its_calendar_item`
    - `the_demo_cancellation_is_for_a_cancelled_meeting_that_removing_takes_off_the_calendar` (demo)
    - `opening_a_cancellation_shows_its_band_and_removing_the_meeting_says_so`
  - `MeetingReplyTests` →
    - `a_reply_is_known_by_its_class`
    - `other_messages_are_no_replies`
    - `the_band_says_who_answered_what_and_offers_nothing_to_do`
    - `tentative_and_declined_answers_read_as_such`
    - `opening_a_reply_shows_its_band`
  - Yeni:
    - `a_recurring_meetings_calendar_item_is_found_by_time_and_organizer`
    - `answering_from_a_conversation_row_reloads_the_list`
    - `show_in_calendar_tells_the_app_the_meeting_and_its_start`
- [ ] **Step 2:** Düştüğünü gör: `cargo test -p postaci-core calendar::band mail::` ve `cargo test -p postaci-demo calendar_tests`.
- [ ] **Step 3:** Yaz.
- [ ] **Step 4:** Geçtiğini gör. `cargo test -p postaci-core` tamamı geçer; mevcut posta testleri bozulmaz.
- [ ] **Step 5: Kaydet.** `postaci-core: posta sayfasında toplantı şeridi, yanıt ve takvimden kaldırma`

### Task 9: Kabuk, takvim sayfası, küçük ay, gündem kartı, eşitleme

**Files:**
- Create:
  - `crates/postaci-app/src/calendar/mod.rs`: `CalendarPage`, sütunlar, ayırıcılar, sayfa kısayolları, diyalog sunucuları.
  - `crates/postaci-app/src/calendar/month.rs`: `MiniMonth`.
  - `crates/postaci-app/src/calendar/agenda.rs`: `AgendaCard`. Başlık, araç satırı, hata şeridi, geri alma çubuğu ve sayı satırını içerir; gövde yer tutucusu Task 10'da dolar.
- Modify:
  - `crates/postaci-app/src/lib.rs`: `pub mod calendar;` ve CSS testleri.
  - `crates/postaci-app/src/shell.rs`: takvim düğmesi açılır, Ctrl+2, `CalendarViewModel` yaratılır, eşitleme ve `ShowInCalendar` dinlenir, `CalendarNotice::PasswordRefused`.
  - `crates/postaci-app/src/shortcuts.rs`: `CalendarCommand`, `Pane::{Month, Agenda, Detail}`.
  - `crates/postaci-app/src/mail/mod.rs`: `Splitter` ve `ConfirmDialog` `pub(crate)` olur; `Drag` genelleşir.
  - `crates/postaci-app/assets/app.css`.
- Kaynak: `CalendarPage.xaml` (sol sütun, gündem kartı, sütun tanımları), `CalendarPage.xaml.cs` (`ShowDetailPane`, `SyncMonthView`, `OnPaneAccelerator`), `CalendarPage.BusyDays.cs`, `ShellPage`'in takvim bağı

**Interfaces:**
- Consumes: Task 5 (`CalendarViewModel`, `CalendarState`, `show_month`, `go_to_day`…), Task 8 (`MailEvent::ShowInCalendar`).
- Produces:
  - `calendar::SIDEBAR: Column = Column { default: 316.0, min: 264.0, max: 480.0 }`, `calendar::DETAIL: Column = Column { default: 400.0, min: 280.0, max: 900.0 }`. Genişlikler `calendar_sidebar_width` ve `calendar_detail_pane_width`'te tutulur.
  - `calendar::CalendarPage(calendar: Shared<CalendarViewModel>) -> Element`:
    - Grid: `SIDEBAR px var(--gap) minmax(360px,1fr)`.
    - Seçim varken sona `var(--gap) DETAIL px` eklenir. Ayrıntı yokken o sütun ve ayırıcısı çizilmez.
    - Bölmeler `data-pane="month"`, `"agenda"`, `"detail"`.
  - `shortcuts::CalendarCommand { Refresh, CloseDetail, Undo }` ve `shortcuts::calendar(press: KeyPress, focus: Focus) -> Option<CalendarCommand>`:
    - F5 → `Refresh`
    - Esc → `CloseDetail`
    - Ctrl+Z, metin alanında değilken → `Undo`
  - `shell::move_focus`'un bölme listesi `navigation, folders, list, reading, month, agenda, detail` olur. Sayfada bulunmayan bölmeler zaten atlanır.
  - `calendar::Scoper`: `Asker` gibi, `ScopeFn`'i sayfadaki `ScopeDialog`'a bağlar. Diyalog düğmeleri `Calendar_ThisOccurrence`, `Calendar_WholeSeries` ve `Common_Cancel` metinlerini taşır. Esc ve dış tıklama vazgeçmektir.
- Bağlar (`shell.rs`):
  - `CalendarViewModel` kabukla birlikte yaratılır. Sayfa ilk açıldığında `initialize` çağrılır.
  - Düzenli denetimde `mail.background_refresh()` ile birlikte `calendar.background_refresh()` çağrılır.
  - İzleyicinin geri çağrısında, posta kontrolünün yanında `concerns_calendar` sorulur (`tokio::spawn` içinde) ve `true` ise `background_refresh` yapılır.
  - `MailEvent::ShowInCalendar` gelince sayfa `Page::Calendar` olur ve `initialize`, ardından `show_event` çağrılır.
  - `CalendarNotice::PasswordRefused` posta sayfasınınki gibi oturum açmaya döndürür. İkisi birden gelirse dönüş bir kez yapılır.
- Küçük ay (`MiniMonth`):
  - ‹ ›, ay başlığı (`month_year`), kısa gün adları ve 42 hücre.
  - Önceki ve sonraki ayın günleri soluk (`muted`). Bugün `--accent` daire içinde, seçili gün (`anchor`) çerçeveli.
  - Noktalı günün altında 4 px nokta.
  - Hücre tıklanınca `go_to_day`. ‹ › ile `show_month`. Bileşen ilk çizildiğinde `show_month(shown_month)` çağrılır.
  - Hücrenin erişilebilir adı `day_month_year`'dır (nokta için metin yok, Windows'taki gibi).
- Gündem kartı (`AgendaCard`), sırasıyla:
  - Başlıkta `range_text` (21 px yarı kalın) ve sağda yükleme halkası.
  - Araç satırı: Bugün, ‹ (`Calendar_Previous`), › (`Calendar_Next`), Gün/Hafta/Ay bölümlü seçici (`Calendar_Day`, `Calendar_Week`, `Calendar_Month`), Yenile (F5 ipucuyla).
  - Hata şeridi kapatılabilir (`dismiss_error`).
  - Gövde.
  - Geri alma çubuğu: posta sayfasınınki gibi; `undo`, `dismiss_undo`.
  - Sayı satırı (`status_text`, boşsa çizilmez).
  - Sol sütunda kartın üstünde devre dışı "Yeni etkinlik" düğmesi (`Calendar_NewEvent`) durur.
- [ ] **Step 1: Testleri yaz:**
  - `shortcuts.rs`: `calendar_keys`. F5, Esc, Ctrl+Z; metin alanında Ctrl+Z `None`.
  - `lib.rs` CSS kuralları:
    - `the_small_month_marks_busy_days_with_the_unread_color`: `.mm-dot` `background:var(--unread)`; `.mm-day.today .mm-dot` `var(--on-accent)`.
    - `the_calendar_columns_have_their_limits`: `calendar::SIDEBAR`, `calendar::DETAIL`; `restored(0)` 316 ve 400.
- [ ] **Step 2:** Düştüğünü gör: `cargo test -p postaci-app shortcuts calendar`.
- [ ] **Step 3:** Yaz. Gövde yer tutucusu boş bir `div { class: "agenda-body" }` olabilir; Task 10 doldurur.
- [ ] **Step 4:** Geçtiğini gör; `cargo clippy -p postaci-app --all-targets -- -D warnings`. `cargo run -p postaci-app -- --demo` ile Ctrl+2 takvimi açar, küçük ayda noktalar görünür, ‹ › haftayı değiştirir. Görsel denetim Task 12'deki önizlemeyle yapılır.
- [ ] **Step 5: Kaydet.** `postaci-app: takvim sayfası, küçük ay, gündem kartı ve eşitleme`

### Task 10: Hafta ızgarası ve ay listesi

**Files:**
- Create: `crates/postaci-app/src/calendar/grid.rs` (`WeekGrid`), `crates/postaci-app/src/calendar/list.rs` (`AgendaList`)
- Modify: `crates/postaci-app/src/calendar/agenda.rs` (gövde `is_grid_mode`'a göre), `crates/postaci-app/assets/app.css`, `crates/postaci-app/src/lib.rs` (CSS testleri)
- Kaynak: `WeekGridView.cs` (`Render`, `TimeLabels`, `DayColumn`, `Chip`), `CalendarPage.xaml` (ajanda listesi şablonu, boş durum)

**Interfaces:**
- Consumes: Task 3 (`layout_day`, `all_day_indices`, `block_text`, `now_line_top`, sabitler), Task 4 (`CalendarEntry`), Task 5 (`select`).
- Produces:
  - `grid::block_style(b: &Block) -> String`: `top:{top}px;height:{height}px;left:calc(2px + (100% - 4px) * {column} / {columns});width:calc((100% - 4px) / {columns} - 2px)`. C#'taki 10 px en küçük genişlik `min-width:10px` ile verilir.
  - `grid::status_class(kind: StatusKind) -> &'static str`: `"busy" | "tentative" | "away" | "free" | "cancelled"`.
- Izgara:
  - **Başlık satırı:** saat sütunu boş. Haftada "Pzt 14" (`short_weekday_name` + gün), günde "Pazartesi, 14 Aralık". Bugünün adı `--accent` zeminli etikette.
  - **"Tüm gün" satırı:** yalnız bir gün tüm gün etkinliği taşıyorsa görünür. Saat sütununda `Calendar_AllDay` yazar. Tek satırlık bloklar.
  - **Kaydırılan gövde:** 24 × 48 px. 01:00–23:00 etiketleri 12 px'te, %70 saydam, `top = h*48 - 8`. Saat çizgileri `--line` rengindedir. Bugün ve hafta sonu tonları vardır.
  - **Bloklar:**
    - Her blok `button`'dur. Sınıfı `blk {status}`; seçili blokta `on`.
    - Saydamlık `opacity(now)`.
    - `title` ve `aria-label` `accessible_name(now)`.
    - Konu `-webkit-line-clamp: subject_lines` ile kesilir. Alt satırda `start_text` ve yer varsa " · yer" yazar; `show_time` yanlışsa bu satır yoktur.
  - **"Şimdi" çizgisi:** yalnız bugün sütunundadır: 2 px yükseklik, `--now-line`. Başında sütun kenarına ortalanmış 10 px nokta durur.
  - **Kaydırma:** ızgara ilk çizildiğinde gövde `MORNING_TOP`'a kaydırılır. Bu, sayfa açıldığında bir kez yapılır (`document::eval` ile `scrollTop`). Hafta değişince kaydırma korunur (C#'taki `_scrolledToMorning`).
  - **Saat:** her dakika başında yeniden çizim için bir sinyal artırılır. Görev, bileşen bırakılınca durur.
  - **Tıklama:** blok tıklanınca `select(Some(id))`. Boş alana çift tıklamak ve sürüklemek hiçbir şey yapmaz (4b).
- Ay listesi:
  - Gün başlıkları (`days(today)`) seçilemez `div`'dir.
  - Satır `button`'dur: 4 px durum şeridi, 96 px saat sütunu (`time_text`), kalın konu, yer.
  - Toplantıda yanıt satırı (`has_response_line`) ya da rozet (`has_response_pill`: renkli nokta ve metin).
  - Seçili satır `--selection` zeminle gösterilir, yanında çizgi yoktur. Saydamlık `opacity(now)`.
  - Boş durumda soluk takvim simgesi ve `Calendar_NoEvents`.
- [ ] **Step 1: Testleri yaz:**
  - `grid.rs`:
    - `a_block_is_placed_by_its_layout`: `block_style(&Block{top:432.0,height:70.0,column:1,columns:2,..})` beklenen metni verir.
    - `every_status_has_a_class`.
  - `lib.rs` CSS:
    - `blocks_take_a_light_tint_of_their_status`: `.blk.busy` `color-mix(in srgb, var(--status-busy) 20%, transparent)`; `.blk.busy.on` `40%`.
    - `the_now_line_takes_its_palette_color`: `.now-line` ve `.now-dot` `var(--now-line)`; `.now-dot` 10 px.
    - `the_hours_are_48_px_and_the_time_column_60_px`.
    - `the_agenda_strip_is_4_px_and_its_time_column_96_px`.
- [ ] **Step 2:** Düştüğünü gör: `cargo test -p postaci-app calendar lib`.
- [ ] **Step 3:** Yaz.
- [ ] **Step 4:** Geçtiğini gör; clippy.
- [ ] **Step 5: Kaydet.** `postaci-app: hafta ızgarası ve ay listesi`

### Task 11: Ayrıntı bölmesi, diyaloglar ve davetin ekleri

**Files:**
- Create: `crates/postaci-app/src/calendar/detail.rs` (`DetailPane`), `crates/postaci-app/src/calendar/dialogs.rs` (`ScopeDialog`)
- Modify: `crates/postaci-app/src/calendar/mod.rs`, `crates/postaci-app/src/mail/attachments.rs` (indirme yoluna bağlı olmayan `save_as_with`), `crates/postaci-app/assets/app.css`, `crates/postaci-app/src/lib.rs`
- Kaynak: `CalendarPage.xaml` (ayrıntı araç çubuğu, başlık, hazırlık kartı, `BodyView`), `CalendarPage.xaml.cs` (`OnJoinMeeting`, `OnInvitationAttachmentClick`, `OnCloseDetail`), `Dialogs.AskScopeAsync`

**Interfaces:**
- Consumes: Task 4 (`CalendarDetail`), Task 7 (`delete`, `respond`), `mail::body::{MessageFrame, body_options}`, `message_html::prepare`, `desktop::open_uri`.
- Produces:
  - `attachments::save_as_with<F>(info: &AttachmentInfo, download: F) -> Result<Option<PathBuf>, String>` (`F: Future<Output = Result<AttachmentContent, EwsError>>`): dosya seçici, indirme, yazma. `None` vazgeçmektir. Posta sayfasının `save_as`'ı da bunu kullanır.
  - `calendar::detail::DetailPane(calendar: Shared<CalendarViewModel>) -> Element`.
- Ayrıntı bölmesi (seçim yokken soluk simge ve `Calendar_SelectEvent`; ayrıntı yüklenirken ince halka). Araç çubuğu, sırasıyla:
  - "Toplantıya katıl" (`Meeting_Join`): yalnız `has_join_url`; ipucu `join_tooltip`; `desktop::open_uri`.
  - Düzenle: `can_edit` ise görünür, devre dışıdır.
  - `Calendar_YourResponse`, Kabul et / Belki / Reddet geçiş düğmeleri (`aria-pressed`): yalnız `can_respond`.
  - Ayırıcı (`show_toolbar_separator`).
  - "Sil / iptal et" (`Calendar_DeleteOrCancel`): yalnız `can_delete`.
  - Sağda ✕ (`close_detail`).
- İçerik, sırasıyla:
  - Konu.
  - 44 px takvim sayfası: ay kısaltması vurgu şeridinde, gün numarası.
  - `when_text` ve `duration_text`.
  - `relative_day_text` rozeti ve `place_text`.
  - Boş/çakışma satırı (`status()`): yeşil ya da sarı nokta, metin, kalın konu, ayrıntı.
  - Hazırlık kartı, `has_prep_card` iken:
    - `Calendar_AttendeesLabel` ve hapların yanı.
    - `pending_text`.
    - `attendee_marks` noktalı ve rollü; `Calendar_OptionalLabel` ile isteğe bağlılar.
    - Ayırıcı.
    - `Prep_Attachments` ve dosya kartları. Tıklayınca `save_as_with(info, calendar.download_attachment(info))`. Başarıda `show_status(Mail_SavedTo)`, hatada `show_error(Mail_AttachmentSaveFailed)`.
  - Gövde: `has_body` ise `MessageFrame`. Belge `prepare(&detail.body_html(), &body_options(...))` ile hazırlanır: okuma bölmesinin tercihleri, `allow_remote` ve koyu gövde kuralları aynen.
- `ScopeDialog`: `ConfirmDialog`'un görünümünde başlık, soru ve üç düğme. Odak ilk düğmededir.
- [ ] **Step 1: Testleri yaz:**
  - `lib.rs` CSS:
    - `every_attendance_kind_has_its_colors` (C# `Every_kind_has_its_styles_in_App_xaml`): `.att-dot.accepted` `var(--success)`, `.tentative` `var(--status-tentative)`, `.noresponse` `var(--muted)`, `.declined` `var(--importance)`.
    - `the_calendar_page_is_44_px`.
  - `calendar::detail`: `the_invitation_body_goes_through_the_message_frame`. Belgeyi `prepare` hazırlar; `<script>` içeren gövdede çıktı `<script` içermez ve CSP başlığı vardır. Çerçevenin `sandbox`'ı `mail::body::SANDBOX`'tır.
  - `attachments.rs`: `save_as_with` dosya seçici açtığı için birim testi yok. Posta sayfasının mevcut ek testleri geçmeye devam eder.
- [ ] **Step 2:** Düştüğünü gör.
- [ ] **Step 3:** Yaz.
- [ ] **Step 4:** Geçtiğini gör; clippy. `--demo` ile:
  - "Hızlı görüşme" "Toplantıya katıl"ı gösterir.
  - "Müşteri hazırlığı" yanıt düğmelerini ve boş/çakışma satırını gösterir.
  - Kendi etkinliğini silmek geri alınabilir.
  - "Haftalık özet"i silmek kapsamı sorar.
- [ ] **Step 5: Kaydet.** `postaci-app: etkinlik ayrıntısı, yanıt, silme diyalogları ve davetin ekleri`

### Task 12: Okuma bölmesinde toplantı şeridi, önizleme ve pencere sınaması

**Files:**
- Create:
  - `crates/postaci-app/src/mail/meeting.rs` (`MeetingBandView`)
  - `crates/postaci-app/examples/calendar_probe.rs`
- Modify:
  - `crates/postaci-app/src/mail/reading.rs`: şerit başlığın altında, ekin üstünde.
  - `crates/postaci-app/src/mail/mod.rs`
  - `crates/postaci-app/examples/preview.rs`: `calendar light|dark out.html [day|month|detail|empty|error]` ve `mail … invite|cancel|reply`.
  - `crates/postaci-app/assets/app.css`
- Kaynak: `MailPage.xaml`'in toplantı şeridi (`MeetingBand`), `CalendarPage` görünümü

**Interfaces:**
- Consumes: Task 8 (`MailState::invitation`, `shows_meeting_band`, `respond_to_meeting`, `remove_from_calendar`, `change_response`, `show_in_calendar`), Task 9–11.
- Şerit (`role="group"`, `aria-label` `meeting_band_name`):
  - Takvim sayfası: iptalde `day_opacity` ile soluk.
  - `when_text` ve `duration_text`: iptalde üstü çizili.
  - `place_text`.
  - **Davette:**
    - Boş/çakışma satırı.
    - `show_buttons` iken Kabul et / Belki / Reddet.
    - `is_answered` iken `answered_text` ve "Yanıtı değiştir" (`Invite_ChangeResponse`).
    - "Takvimde göster" (`Invite_ShowInCalendar`).
  - **İptalde:**
    - `Mail_MeetingCancelled`.
    - `can_remove_from_calendar` iken "Takvimden kaldır"; kaldırılmışsa `Meeting_RemovedFromCalendar`.
  - **Yanıtta:** `reply_text` ve yanıt türünün renkli işareti (✓, ?, ✕ simgeleri `icons.rs`'teki çizgi simgelerden).
  - Toplantı okunamamış davette yalnız düğmeler görünür (`invitation == None`, `is_meeting_request`).
- `calendar_probe` (`compose_probe`'un düzeni: demo, gerçek pencere, `document::eval` ile denetim, `ad: ok|FAIL`, çıkış kodu). Denetimler:
  - `ctrl_2_opens_the_calendar`
  - `the_grid_opens_at_half_past_seven`: gövdenin `scrollTop` değeri 360 ± 1.
  - `a_block_sits_at_its_time`: demodaki "Operasyon toplantısı" bloğunun `offsetTop` değeri 432.
  - `the_now_line_is_on_today`
  - `f6_walks_month_agenda_details`: bir blok seçiliyken F6 odağı month → agenda → detail → navigation sırasıyla taşır.
  - `esc_closes_the_details`
  - `show_in_calendar_selects_the_meeting`: posta sayfasında davet açılır, "Takvimde göster" tıklanır, "Müşteri hazırlığı" seçili olur.
- [ ] **Step 1: Sınamayı ve önizleme modlarını yaz.**
- [ ] **Step 2:** Çalıştır ve oku. WSL'de `cargo run -q -p postaci-app --example calendar_probe`. Henüz şerit yoksa `show_in_calendar_selects_the_meeting` FAIL olur.
- [ ] **Step 3:** Şeridi yaz.
- [ ] **Step 4:** Probe çıkışı 0. Önizleme HTML'leri açık ve koyu, Türkçe ve İngilizce üretilir ve yerleşim tarayıcı bölmesinde gözle denetlenir:
  - hafta
  - gün
  - ay
  - ayrıntı
  - boş
  - hata
  - davet, iptal ve yanıt şeritleri

  `cargo test --workspace --all-targets` ve clippy geçer.
- [ ] **Step 5: Kaydet.** `postaci-app: okuma bölmesinde toplantı şeridi, takvim önizlemesi ve pencere sınaması`

### Task 13: Belgeler, gerçek sunucu listesi ve son denetim

**Files:**
- Modify: `docs/core-eslesme.md` (takvim satırları: 4a'da yapılanlar dosya ve test adıyla; 4b, 5, 6 ve 7'ye kalanlar gerekçesiyle), `docs/gelistirme.md` (yeni "## Aşama 4a: Takvim" bölümü), `README.md` (aşama tablosu)

- [ ] **Step 1:** Eşleşme tablosunu güncelle. Taşınan her C# testi Rust adıyla yazılır. Kalanlar "Kapsam" tablosundaki aşamalarıyla yazılır. Hatırlatıcı satırları "Aşama 4"ten "Aşama 7"ye taşınır.
- [ ] **Step 2:** `gelistirme.md`'ye şunları ekle:
  - komutlar (`calendar_probe`, preview modları)
  - pencere denetim tablosu
  - gerçek sunucu kontrol listesi ("bekliyor" satırlarıyla). Liste, kullanıcının Outlook'ta ya da telefonda açtığı bir deneme etkinliğiyle yapılır:
    - hafta açılır ve deneme etkinliği doğru gün ve saatte görünür
    - Outlook'ta yapılan değişiklik bir dakika içinde gelir
    - kendine gönderilen davette şerit görünür ve "Kabul et" çalışır
    - deneme etkinliği silinir ve geri alınır
    - "Takvimde göster" çalışır
    - yalnız sayılar, süreler ve sunucu sürümü not edilir
- [ ] **Step 3:** README'deki aşama satırını "4a bitti; gerçek sunucu denetimi bekliyor. 4b: etkinlik oluşturma ve değiştirme" yap.
- [ ] **Step 4:** Son denetim: WSL'de `cargo test --workspace --all-targets`, `cargo clippy --workspace --all-targets -- -D warnings`, `calendar_probe` ve `compose_probe` (bozulmadığını görmek için). Windows'ta `cargo test -p postaci-core -p postaci-demo`.
- [ ] **Step 5: Kaydet.** `Belge: Aşama 4a eşleşme tablosu, pencere denetimi ve sunucu kontrol listesi`
