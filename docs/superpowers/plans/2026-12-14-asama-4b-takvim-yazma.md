# Aşama 4b: Takvime yazmak — uygulama planı

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Takvimde etkinlik ve toplantı oluşturmak, kendi etkinliğini, bir tekrarını ya da seriyi düzenlemek, ızgarada sürükleyerek taşımak ve alt kenarından bitişini değiştirmek Windows'taki gibi çalışsın.

**Architecture:** Önceki aşamaların üç katmanı aynen. EWS işlemleri Aşama 1'den hazır (`create_appointment`, `update_appointment`, `move_appointment`, `get_recurring_master`, `get_availability`, `resolve_names`); yeni EWS kodu yazılmaz. Kurallar `postaci-core::calendar`'ın üç yeni saf modülünde (`form`, `availability`, `drag`) ve `CalendarViewModel`'in yeni işlemlerinde. Demo sunucusu takvim yazmalarını ve uygunluğu yanıtlar. `postaci-app` diyaloğu takvim sayfasının içinde kipli olarak, uygunluk çizelgesini ve sürüklemeyi HTML öğeleriyle çizer.

**Tech Stack:** Rust stable, edition 2024, Dioxus 0.7.10 desktop (WebKitGTK), tokio, chrono. Yeni crate yok.

**Spec:** [`docs/superpowers/specs/2026-12-14-asama-4b-takvim-yazma-design.md`](../specs/2026-12-14-asama-4b-takvim-yazma-design.md) (onaylı tasarım) ve üst belge [`2026-12-10-postaci-linux-design.md`](../specs/2026-12-10-postaci-linux-design.md) 7.5. Önceki plan: [`2026-12-14-asama-4a-takvim.md`](2026-12-14-asama-4a-takvim.md).

## Kapsam

**Bu aşamada:** tasarımın "Kapsam" bölümünün tamamı. Tasarımdaki "karar: tasarımcının" satırları (adıma denk düşmeyen saat, yazma sürerken Kaydet'in ve sürüklemenin kapalı olması) bağlayıcıdır.

**Sonraki aşamalara kalanlar** (eşleşme tablosuna gerekçesiyle yazılır): katılımcı etiketine ve uygunluk satırına tıklayınca kişi kartı, kişi kartından "Toplantı" (Aşama 5); anımsatıcı bildirimleri (Aşama 7).

## Global Constraints

- **Kaynak:** davranışın doğruluk kaynağı `D:\dev\code\ExchangeMail`, `deneme/duzen` dalı, `96d1e71` (`git -C D:/dev/code/ExchangeMail show 96d1e71:<yol>`): `src/ExchangeMail.App/Views/{AppointmentDialog.xaml,AppointmentDialog.xaml.cs,CalendarPage.xaml.cs}`, `src/ExchangeMail.App/Controls/{AvailabilityView.cs,WeekGridView.cs}`, `src/ExchangeMail.ViewModels/CalendarViewModel.cs` (`CreateAsync`, `EditAsync`, `LoadSeriesAsync`, `UpdateAsync`, `MoveAsync`, `ResizeAsync`, `GetAvailabilityAsync`, `FindNamesAsync`, `AvailabilityLabel`, `IsBusy`), `src/ExchangeMail.Demo/DemoEwsHandler.cs` (`CreateEvents`, `UpdateItem`, `Changed`, `Availability`), `tests/ExchangeMail.Core.Tests/{CalendarEditingTests,CalendarSyncTests,DeleteUndoTests}.cs`. Tasarımla çelişirse kaynak kazanır, tasarımdaki "karar: tasarımcının" satırları hariç.
- **Dal:** `asama-4b`, `asama-4a`'nın (PR #8) üstünde, tasarım işlemesinden (`56d8ad5`) açıldı. PR #8 birleşince `git rebase --onto main asama-4a asama-4b`.
- **Katman kuralı:** `postaci-core`'da `dioxus`, `rfd`, `keyring`, `ashpd` olmaz. Arayüz bileşenlerinde kural olmaz: yuvarlama, denetim, düğme adı, yüzde konumlar, yakalama adımı ve sınırlar çekirdekte hesaplanır.
- **Metinler:** bütün arayüz metinleri resx anahtarlarından (`Appointment_*`, `Calendar_*`, `Recurrence_*`, `Availability_*`, `FreeBusy_*`, `Response_*`, `Common_*`, `Compose_Send`, `Compose_RecipientsPlaceholder`, `AutoReply_PickDates`; hepsi `strings/generated.rs`'te). Kodda arayüz metni yazılmaz. Testler Türkçe metinle doğrular.
- **Ölçüler:** form 600 px, diyalog en çok 720 px; açıklama kutusu 110 px; tarih kutusu 150 px. Uygunluk: 07:00–20:00, satır 24 px, ad sütunu 170 px, şerit 3 px, satır arası 4 px, ad ile çizelge arası 8 px. Sürükleme: eşik 4 px, alt kenar şeridi 6 px, adım 15 dk. Izgara: saat 48 px (`HOUR_HEIGHT`), blok en az 20 px.
- **Palet:** her renk `var(--anahtar)`; uygunluk blokları ızgaradaki blok sınıflarını (`status_class`) ve tonlarını kullanır. `lib.rs`'teki `the_style_sheet_and_the_editor_script_carry_no_colors` testi `app.css`'i tarar.
- **Saat dilimi:** formdaki tarih ve saatler oturum saatinin diliminde yereldir (`session.clock.now().timezone()`), Exchange'e `Time` olarak yazılır. Testler sabit +03:00 saatle çalışır.
- **Ağ ve günlük:** Exchange dışında istek yok. Günlüğe yalnız işlem adı, HTTP durumu, süre ve hata türü yazılır (`diagnostics::log`, `error_text::kind`); konu, adres, yer, gövde yazılmaz.
- **Gerçek hesap:** yalnız Task 12'de, kullanıcının kendi girdiği parolayla. Yazma yalnız denetim için oluşturulan etkinliklerle; katılımcılı denemede tek katılımcı kullanıcının kendisidir; her deneme etkinliği sonunda silinir.
- **Testler:** ağa çıkmaz (`FakeEwsServer` ya da `DemoTransport`). Demo posta kutusunu kullanan görünüm modeli testleri `postaci-demo`'dadır.
- **Derleme:** WSL'de ve CI'da `cargo test --workspace --all-targets` ve `cargo clippy --workspace --all-targets -- -D warnings` geçer. Çekirdek ve demo testleri Windows'ta da geçer.
- **Kayıt mesajları:** Türkçe, sonunda `Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>`.
- **C# → Rust kuralları:** Aşama 2 planındakiler aynen. Ek: C#'taki `EditRequested` olayı `begin_edit`'in dönüş değeri olur; `IsBusy` geri çağrısı `set_dragging(bool)` olur; `ConfirmAsync is null` iken sormadan devam edilir.

## Review Focus

1. **Outlook'ta 10:10'a kurulmuş etkinliğin yalnız konusunu değiştirmek:** kaydetmek saatleri yazmamalı, toplantıysa güncelleme saat değişikliği taşımamalı. → Task 1, `an_off_step_time_is_offered_and_kept`, `saving_only_the_subject_writes_no_times`.
2. **Tüm gün etkinliğini değiştirmeden kaydetmek:** bitiş gününün bir gün geri gösterilip yeniden bir gün ileri yazılması saatleri "değişmiş" saydırmamalı. → Task 1, `an_unchanged_all_day_event_writes_no_times`.
3. **Haftanın son gününden sağa sürüklemek:** blok görünen günlerin dışına çıkmamalı; bırakınca son güne taşınmalı. → Task 3, `a_move_stays_inside_the_days_shown`.
4. **Gece yarısını aşan etkinliğin ilk gün parçası:** alt kenardan bitiş değiştirilmemeli (şerit yok), yalnız taşınabilmeli; son gün parçası gece yarısını aşmamalı. → Task 3, `only_the_last_days_part_resizes`, `a_resize_stops_at_midnight_and_keeps_fifteen_minutes`.
5. **Başka haftaya oluşturmak:** "Yeni etkinlik" ile gelecek ayın bir gününe kaydedilen etkinlik görünmeli: gündem o güne gitmeli ve etkinlik listede olmalı. → Task 5, `creating_an_event_in_another_week_goes_to_it`.

---

### Task 1: Etkinlik formu

**Files:**
- Create: `crates/postaci-core/src/calendar/form.rs`
- Modify: `crates/postaci-core/src/calendar/mod.rs` (`pub mod form;`)
- Kaynak: `AppointmentDialog.xaml.cs` (kurucu, `UpdateRepeatChoices`, `UpdateDuration`, `UpdatePrimaryButton`, `ForEdit`, `TryBuild`, `BodyChanged`, `AttendeesChanged`), `CalendarViewModel.UpdateAsync`'in `timesChanged`'i

**Interfaces:**
- Consumes: `calendar::format::duration`, `calendar::{day_start, local}`, `calendar::entry::CalendarDetail` (`source`, `is_series`, `event`), `compose::recipients::same_addresses`, `format::recipients::parse`, `compose::html::plain_text_to_html`, `message_html::html_to_plain_text`, `postaci_ews::model::{NewAppointment, RecurrencePattern, RecurrenceKind, FreeBusyStatus}`.
- Produces:
  - `pub const REMINDER_MINUTES: [Option<i32>; 6] = [None, Some(5), Some(15), Some(30), Some(60), Some(1440)]` (varsayılan sıra 2).
  - `pub const SHOW_AS: [FreeBusyStatus; 4] = [Free, Tentative, Busy, OOF]` (varsayılan sıra 2).
  - `pub const REPEATS: [Option<RecurrenceKind>; 6] = [None, Some(Daily), Some(Weekdays), Some(Weekly), Some(Monthly), Some(Yearly)]`.
  - `pub enum EditorKind { New, Event, Meeting, Series }`.
  - `pub struct AppointmentForm` — açık alanlar: `kind: EditorKind`, `subject: String`, `attendees: String` (alıcı kutusunun değeri), `all_day: bool`, `start_date: Option<NaiveDate>`, `start_time: NaiveTime`, `end_date: Option<NaiveDate>`, `end_time: NaiveTime`, `location: String`, `repeat: usize`, `repeat_until: Option<NaiveDate>`, `reminder: usize`, `show_as: usize`, `body: String`, `error: Option<String>`. Gizli: düzenlemede ilk açıklama, ilk katılımcılar, ilk başlangıç/bitiş/tüm gün (`Time` ve `bool`), seçenek listesine eklenecek adım dışı saatler.
  - `AppointmentForm::new(suggested: NaiveDateTime, attendees: Option<&str>) -> AppointmentForm`: başlangıç `round_up_to_half_hour(suggested)`, bitiş 30 dk sonra.
  - `AppointmentForm::for_edit(detail: &CalendarDetail, zone: Zone) -> AppointmentForm`: tasarımın "Düzenlemede doldurma" maddesi; `kind` seride `Series`, toplantıda `Meeting`, değilse `Event`.
  - `title(&self) -> &'static str` (`Calendar_NewEvent`, `Appointment_EditEvent`, `Appointment_EditMeeting`, `Appointment_EditSeries`), `is_edit()`, `dates_locked()` (seri), `shows_series_hint()` (seri), `shows_repeat()` (`New`), `shows_repeat_until()` (`New` ve `repeat > 0`), `shows_times()` (`!all_day`).
  - `duration_text(&self) -> String`: `format::duration`; tarih yoksa "".
  - `primary_label(&self) -> &'static str`: katılımcı yok → `Common_Save`; var ve düzenleme → `Appointment_SendUpdate`; var ve yeni → `Compose_Send`.
  - `repeat_options(&self) -> Vec<String>`: `Recurrence_None`, `Recurrence_Daily`, `Recurrence_Weekdays`, `fmt(Recurrence_Weekly, [gün adı])`, `fmt(Recurrence_Monthly, [ayın günü])`, `fmt(Recurrence_Yearly, [day_month])`; gün `start_date`'ten, o boşsa formun oluşturulduğu günden.
  - `time_options(&self) -> Vec<NaiveTime>`: 00:00'dan 23:45'e 96 adım; düzenlenen etkinliğin adım dışı başlangıç ve bitiş saatleri sıralı yerlerine eklenir.
  - `selected_times(&self, zone: Zone) -> Option<(Time, Time)>`: tüm günde ya da tarih eksikken `None` (uygunluk bandı için).
  - `build(&self, zone: Zone) -> Result<NewAppointment, String>`: tasarımın "Kaydederken denetim" sırası ve metinleri; `required_attendees` geçerli adresler; tüm gün `day_start(start_date)`'ten `day_start(end_date + 1)`'e.
  - `body_changed(&self) -> bool`, `attendees_changed(&self) -> bool` (`same_addresses`), `times_changed(&self, built: &NewAppointment) -> bool` (ilk başlangıç, bitiş ve tüm gün ile karşılaştırma; yeni formda her zaman `true`).
  - `pub fn round_up_to_half_hour(t: NaiveDateTime) -> NaiveDateTime`, `pub fn reminder_index(minutes: Option<i32>) -> usize`, `pub fn suggested_start(anchor: NaiveDate, now: NaiveDateTime) -> NaiveDateTime` (gündemin günü bugünse şimdi, değilse o günün 09:00'u).

- [ ] **Step 1: Testleri yaz** (`form.rs` içinde; değerler C#'tan, saat dilimi +03:00):
  - `a_new_event_starts_at_the_next_half_hour_for_thirty_minutes`: 10:05 → 10:30–11:00; 10:30 → 10:30–11:00; 23:50 → ertesi gün 00:00–00:30.
  - `the_new_event_button_suggests_now_today_and_nine_on_other_days`.
  - `the_primary_button_says_what_happens`: katılımcısız yeni "Kaydet", katılımcılı yeni "Gönder", katılımcılı düzenleme "Güncellemeyi gönder", katılımcısız düzenleme "Kaydet".
  - `the_repeat_choices_name_the_start_day`: 14 Aralık 2026 Pazartesi → "Her hafta (Pazartesi)", "Her ay (ayın 14. günü)", "Her yıl (14 Aralık)"; başlangıç 15 Aralık olunca seçili sıra korunur, adlar "Salı", "15" ve "15 Aralık" olur.
  - `the_last_date_shows_only_with_a_repeat_and_only_for_a_new_event`.
  - `the_length_beside_the_end`: 10:30–11:00 "30 dk"; tüm gün 1–2 Aralık "2 gün"; bitiş önce → "".
  - `editing_fills_the_form_from_the_event`: konu, yer, katılımcılar (`"Can Demir <can@x.com>; "` biçiminde), açıklamanın düz metni, durum sırası, başlık "Toplantıyı düzenle".
  - `an_all_day_event_shows_its_last_day_as_the_end`: Exchange 1–3 Aralık gece yarısı → bitiş tarihi 2 Aralık.
  - `the_reminder_maps_to_the_next_choice`: `None` → 0, 15 → 2, 20 → 3 (30 dk), 2000 → 5.
  - `a_series_locks_its_dates_and_hides_the_repeat`.
  - `an_off_step_time_is_offered_and_kept` (Review Focus 1): 10:10–10:55 etkinliği → `time_options` 98 öğe, içinde 10:10 ve 10:55; `start_time` 10:10.
  - `saving_only_the_subject_writes_no_times` (Review Focus 1): aynı etkinlikte yalnız konu değişir → `build` başlangıcı 10:10, `times_changed` `false`.
  - `an_unchanged_all_day_event_writes_no_times` (Review Focus 2).
  - `the_checks_come_in_order`: boş konu → "Konu girin." (`Appointment_SubjectRequired`); geçersiz katılımcı "a@; b" → `Appointment_InvalidAttendees` ile adresler; bitiş = başlangıç → `Common_EndBeforeStart`; son tekrar başlangıçtan önce → `Appointment_RepeatUntilBeforeStart`; tarih yok → `AutoReply_PickDates`.
  - `an_all_day_event_runs_midnight_to_midnight`: 1–2 Aralık tüm gün → `start` 1 Aralık 00:00 +03:00, `end` 3 Aralık 00:00.
  - `the_description_is_kept_unless_changed` ve `reordered_attendees_are_not_a_change`.
  - `subject_and_location_are_trimmed_and_the_body_becomes_html`.
- [ ] **Step 2:** Düştüğünü gör: `cargo test -p postaci-core calendar::form`.
- [ ] **Step 3:** Yaz.
- [ ] **Step 4:** Geçtiğini gör; `cargo test -p postaci-core` de geçer.
- [ ] **Step 5: Kaydet.** `postaci-core: etkinlik formu (diyaloğun kuralları)`

### Task 2: Uygunluk çizelgesinin hesabı

**Files:**
- Create: `crates/postaci-core/src/calendar/availability.rs`
- Modify: `crates/postaci-core/src/calendar/mod.rs`
- Kaynak: `AvailabilityView.cs` (`Fraction`, `Track`, `MoveProposal`, `PlaceBand`, açıklama), `CalendarViewModel.AvailabilityLabel`

**Interfaces:**
- Consumes: `calendar::format::StatusKind::of`, `calendar::local`, `postaci_ews::model::{AttendeeAvailability, BusyInterval, FreeBusyStatus}`, `format::mail_format::time_of_day`.
- Produces:
  - `pub const FIRST_HOUR: u32 = 7; pub const LAST_HOUR: u32 = 20; pub const ROW_HEIGHT: f64 = 24.0; pub const NAME_WIDTH: f64 = 170.0;`
  - `pub const LEGEND: [FreeBusyStatus; 3] = [Busy, Tentative, OOF]`.
  - `pub fn status_text(s: FreeBusyStatus) -> &'static str`: `Tentative` → `Response_Tentative`, `OOF` → `FreeBusy_Away`, `WorkingElsewhere` → `Availability_WorkingElsewhere`, `NoData` → `Availability_NoInfo`, diğerleri → `FreeBusy_Busy`.
  - `pub fn availability_label(address: &str, self_address: &str, names: &HashMap<String, String>) -> String` (büyük/küçük harf duyarsız; kendisi → `Availability_You`).
  - `pub struct AvailabilityBlock { pub left: f64, pub width: f64, pub status: StatusKind, pub tooltip: String }` (yüzde; `width` en az 0; şerit arayüzde çizilir).
  - `pub struct AvailabilityRow { pub address: String, pub label: String, pub picture_name: String, pub blocks: Vec<AvailabilityBlock>, pub error: Option<String> }`.
  - `pub fn rows(people: &[AttendeeAvailability], day: NaiveDate, zone: Zone, self_address: &str, names: &HashMap<String, String>) -> Vec<AvailabilityRow>`: sıra sunucunun sırası (kullanıcı ilk istenir).
  - `pub struct Band { pub left: f64, pub width: f64, pub label: String }` ve `pub fn band(times: Option<(Time, Time)>, day: NaiveDate, zone: Zone) -> Option<Band>`: etiket "10:00–10:30".
  - `pub fn hour_lines() -> Vec<f64>`: 08:00…19:00'ın yüzdeleri.
  - `pub fn hint(day: NaiveDate) -> String`: "{long_day} · 07:00–20:00".

- [ ] **Step 1: Testleri yaz:**
  - `blocks_sit_on_the_seven_to_eight_window`: 07:00–08:00 → left 0, width 100/13; 13:30–14:00 → left 6.5/13·100.
  - `blocks_outside_the_window_are_clipped`: 06:00–07:30 → left 0, width 0.5/13·100; 21:00–22:00 → width 0.
  - `the_band_follows_the_times_and_is_gone_all_day`.
  - `rows_are_named_you_the_picked_name_or_the_address`.
  - `a_person_the_server_could_not_answer_keeps_the_error`.
  - `statuses_read_like_windows`.
- [ ] **Step 2:** Düştüğünü gör: `cargo test -p postaci-core calendar::availability`.
- [ ] **Step 3:** Yaz.
- [ ] **Step 4:** Geçtiğini gör.
- [ ] **Step 5: Kaydet.** `postaci-core: uygunluk çizelgesinin yerleşimi`

### Task 3: Sürüklemenin hesabı

**Files:**
- Create: `crates/postaci-core/src/calendar/drag.rs`
- Modify: `crates/postaci-core/src/calendar/mod.rs`
- Kaynak: `WeekGridView.cs` (`SnapMinutes`, `DragThreshold`, `ResizeEdge`, `IsOnResizeEdge`, `ResizeMinutes`, `Snap`, `canvas.DoubleTapped`)

**Interfaces:**
- Consumes: `calendar::layout::HOUR_HEIGHT`, `calendar::local`.
- Produces:
  - `pub const SNAP_MINUTES: i64 = 15; pub const DRAG_THRESHOLD: f64 = 4.0; pub const RESIZE_EDGE: f64 = 6.0;`
  - `pub fn is_drag(dx: f64, dy: f64) -> bool` (ikisinden biri eşiği geçerse).
  - `pub fn can_resize_on(event: &CalendarEvent, day: NaiveDate, zone: Zone) -> bool`: etkinlik bu günün sonunda ya da önce bitiyorsa.
  - `pub fn on_resize_edge(y_in_block: f64, block_height: f64) -> bool`.
  - `pub fn snap_move(dx: f64, dy: f64, day_width: f64, day_index: usize, day_count: usize) -> (i64, i64)` → (gün, dakika); gün `-day_index..=day_count-1-day_index` aralığına sıkıştırılır; dakika 15'lik adıma `f64::round_ties_even` ile yuvarlanır (C# `Math.Round` yarımı çifte yuvarlar). `resize_minutes` da aynı yuvarlamayı kullanır.
  - `pub fn resize_minutes(dy: f64, event: &CalendarEvent, day: NaiveDate, zone: Zone) -> i64`: C# `ResizeMinutes` aynen (en az 15 dk, bloğun gününün gece yarısını aşmaz).
  - `pub fn slot_at(y: f64) -> NaiveTime`: yarım saate aşağı yuvarlanır, 00:00–23:30.

- [ ] **Step 1: Testleri yaz:**
  - `a_small_move_is_a_click`: (3, 3) `false`, (5, 0) `true`.
  - `moves_snap_to_fifteen_minutes`: dy 13 px (16,25 dk) → 15; dy 6 px (7,5 dk, tam yarım adım) → 0; dy 18 px (22,5 dk) → 30.
  - `a_move_stays_inside_the_days_shown` (Review Focus 3): son gün (6/7) dx +3 gün → 0 gün; ilk gün dx −2 gün → 0.
  - `only_the_last_days_part_resizes` (Review Focus 4): 22:00–01:00 etkinliğinde ilk gün `false`, ikinci gün `true`.
  - `a_resize_stops_at_midnight_and_keeps_fifteen_minutes` (Review Focus 4): 10:00–10:30'da dy −100 px → −15; 23:00–23:30'da dy +100 px → +30.
  - `a_double_click_takes_the_half_hour`: y 0 → 00:00; y 47 → 00:30; y 1200 → 23:30.
- [ ] **Step 2:** Düştüğünü gör: `cargo test -p postaci-core calendar::drag`.
- [ ] **Step 3:** Yaz.
- [ ] **Step 4:** Geçtiğini gör.
- [ ] **Step 5: Kaydet.** `postaci-core: sürükleyerek taşıma ve bitiş değiştirmenin hesabı`

### Task 4: Demo takvimine yazmak ve uygunluk

**Files:**
- Modify: `crates/postaci-demo/src/transport.rs` (`CreateItem` takvim öğesi, `UpdateItem` takvim alanları, `GetUserAvailabilityRequest`), `crates/postaci-demo/src/mailbox.rs` (`DemoEvent.reminder_minutes: Option<i32>`; `event_element` bunu yazar), `crates/postaci-demo/src/calendar_tests.rs`
- Kaynak: `DemoEwsHandler.cs` (`CreateEvents`, `UpdateItem`, `Changed`, `Availability`)

**Interfaces:**
- Consumes: Aşama 1'in istek biçimleri (`postaci-ews/src/ops/calendar.rs`: `create_appointment`, `update_appointment`, `move_appointment`, `get_availability`).
- Produces (yalnız demo davranışı):
  - Yeni takvim öğesi `DemoEvent` olur; düzenleyen "ben", yanıt `Organizer`, katılımcılar `People`'dan adresle bulunanlar. Yinelenen öğe C#'taki gibi tekrarlarına açılır (son tarih yoksa 90 gün, en çok 100), hepsi yeni bir `series_id` paylaşır; dönen kimlik ilk tekrarınki.
  - `UpdateItem` bir etkinlikte konu, yer, başlangıç, bitiş, tüm gün, gövde, zorunlu katılımcılar, anımsatıcı ve durumu değiştirir. Seri kimliğinde (`series_master` anahtarı) C#'taki gibi her tekrarı aynı kaydırmayla taşır, yeni süreyi verir, konuyu ve yeri yazar.
  - `GetUserAvailabilityRequest`: C# `Availability` aynen (tüm gün etkinlikleri sayılmaz). Ek (tasarım "Demo"): `People`'da olmayan adres için `ResponseClass="Error"`, `ErrorMailRecipientNotFound`.
- [ ] **Step 1: Testleri yaz** (`calendar_tests.rs`, `DemoTransport` istemcisiyle doğrudan EWS çağrısı):
  - `a_new_event_is_in_the_calendar`.
  - `a_weekday_series_skips_the_weekend`: C# `A_new_weekday_series_shows_its_occurrences_as_one_series`'in posta kutusu yarısı: pazartesi 08:00, 15 dk, `Weekdays`, son gün +10 → 9 tekrar, tek `series_id`, hafta sonu yok.
  - `updating_an_occurrence_changes_only_it` ve `updating_the_series_moves_every_occurrence`.
  - `moving_sets_the_new_times`.
  - `availability_has_the_peoples_meetings_and_an_error_for_a_stranger`.
- [ ] **Step 2:** Düştüğünü gör: `cargo test -p postaci-demo`.
- [ ] **Step 3:** Yaz.
- [ ] **Step 4:** Geçtiğini gör; mevcut demo testleri de geçer.
- [ ] **Step 5: Kaydet.** `postaci-demo: takvime yazma ve uygunluk`

### Task 5: `CalendarViewModel`: oluşturma, düzenleme, taşıma, uygunluk

**Files:**
- Modify: `crates/postaci-core/src/calendar/view_model.rs`, `crates/postaci-core/src/compose/recipients.rs` (öneri ve ad bulma serbest işlevlere taşınır), `crates/postaci-core/src/compose/view_model.rs` (bunları kullanır), `crates/postaci-demo/src/calendar_tests.rs`
- Kaynak: `CalendarViewModel.cs` 366–527, `CalendarSyncTests.Changes_wait_while_an_event_is_being_dragged`, `CalendarEditingTests`'in düzenleme satırları, `DeleteUndoTests.Moving_a_meeting_asks_with_send_update_on_the_button`

**Interfaces:**
- Consumes: Task 1 (`AppointmentForm::times_changed` arayüzde kullanılır; bu görev `NewAppointment` ve bayrakları alır), Task 4.
- Produces:
  - `compose::recipients::suggest(client: &EwsClient, field_text: &str) -> impl Future<Output = Vec<MailboxAddress>>` ve `compose::recipients::find_name(client: &EwsClient, address: &str) -> impl Future<Output = Option<String>>`: `ComposeViewModel::suggest_recipients`/`find_name`'in gövdesi; onlar artık bunları çağırır (davranış aynı, mevcut testler geçer).
  - `CalendarViewModel`:
    - `async fn create(&self, appointment: NewAppointment) -> bool`: `begin_action` alınamazsa `false`. Başarıda `anchor` etkinliğin yerel gününe, `load`, sonra `status_text` (`Calendar_MeetingCreated` katılımcı varsa, değilse `Calendar_EventCreated`). Hata `fmt(Calendar_CreateFailed, [describe])` → `error_message`, `false`. Parola reddi 4a'daki yoldan.
    - `async fn begin_edit(&self) -> Option<CalendarDetail>`: `detail.can_edit()` değilse `None`; yinelenen etkinlikte kapsam sorusu (`Calendar_RecurringEditTitle`/`Question`); `Series` → `get_recurring_master` ve `is_series = true` ayrıntı (hata `Calendar_SeriesLoadFailed`); vazgeçmek `None`. Soru soran yoksa tekrar.
    - `async fn update(&self, original: &CalendarDetail, changes: NewAppointment, body_changed: bool, attendees_changed: bool, times_changed: bool) -> bool`: `notify = original.event().is_meeting || !changes.required_attendees.is_empty()`; `update_appointment`; `load`; seçili etkinliğin ayrıntısı yeniden; `Calendar_MeetingUpdated`/`Calendar_EventUpdated`; hata `Calendar_UpdateFailed`.
    - `async fn move_event(&self, id: &str, new_start: NaiveDateTime)` ve `async fn resize_event(&self, id: &str, new_end: NaiveDateTime)`: C# `MoveAsync`/`ResizeAsync` aynen; toplantıda `Confirmation { title: Calendar_MoveMeetingTitle | Calendar_ResizeMeetingTitle, question: fmt(..Question, [g | t biçimi]), confirm: Appointment_SendUpdate }`; vazgeçince `redraws` artırılır (blok yerine döner); `begin_action` alınamazsa yalnız `redraws` artar.
    - `async fn availability(&self, attendees: &[String], day: NaiveDate) -> Result<Vec<AttendeeAvailability>, String>`: kullanıcı başta, tekrarsız, büyük/küçük harf duyarsız; gün 00:00–24:00; hata `describe` metni.
    - `async fn find_names(&self, addresses: &[String]) -> HashMap<String, String>` (aynı anda; bulunmayan yazılmaz), `async fn suggest_attendees(&self, field_text: &str) -> Vec<MailboxAddress>`, `async fn find_name(&self, address: &str) -> Option<String>`, `fn account_email(&self) -> String`.
    - `fn set_dragging(&self, dragging: bool)`: `Work.dragging`; `check_once` sürükleme sürerken okumaz ve okuma döndükten sonra yine sürükleme sürüyorsa çizmez.
- [ ] **Step 1: Testleri yaz.** Demo testleri (`postaci-demo/src/calendar_tests.rs`, C#'tan aynen):
  - `editing_the_series_of_an_occurrence_changes_every_occurrence`: "Haftalık özet" son tekrarı, kapsam `Series`; düzenleyici serinin ilk tekrarının başlangıcını alır; bir saat sonraya ve "Haftalık değerlendirme"ye güncellenir; iki tekrar da 16:00'da, bir saat, yeni konuyla.
  - `choosing_the_occurrence_edits_only_that_occurrence`.
  - `cancelling_the_choice_opens_no_editor_and_deletes_nothing`.
  - `resizing_an_event_keeps_its_start_and_sets_the_new_end`: "Kampanya planlaması" +30 dk; hata yok, `status_text` "Etkinliğin süresi değiştirildi.".
  - `moving_a_meeting_asks_with_send_update_on_the_button`: soru `false` döner; iki soru (`Calendar_MoveMeetingTitle`, `Appointment_SendUpdate`), (`Calendar_ResizeMeetingTitle`, `Appointment_SendUpdate`); posta kutusunda saat değişmez.
  - `a_new_weekday_series_shows_its_occurrences_as_one_series`: listede o hafta 5 yinelenen tekrar.
  - `changes_wait_while_an_event_is_being_dragged`.
  - `creating_an_event_in_another_week_goes_to_it` (Review Focus 5): 20 Kasım 2026 10:00 etkinliği → `anchor` 20 Kasım, listede var, `status_text` `Calendar_EventCreated`.
  Çekirdek testleri (`view_model.rs`, `FakeEwsServer`):
  - `an_update_writes_only_what_changed`: `body_changed=false`, `attendees_changed=false`, `times_changed=false` → `UpdateItem` gövdesinde `Body`, `RequiredAttendees`, `Start` yok.
  - `a_write_waits_for_the_one_under_way`: `CreateItem` `FakeReply::After(100ms)`; iki `create` `join!` → biri `false`, tek `CreateItem`.
  - `availability_asks_for_the_user_first_once`: katılımcılar `["Ben@x.com", "elif@x.com"]`, kullanıcı `ben@x.com` → istekte iki adres, ilki kullanıcı.
  - `ComposeViewModel`'in mevcut öneri testleri değişmeden geçer.
- [ ] **Step 2:** Düştüğünü gör: `cargo test -p postaci-core calendar::view_model` ve `cargo test -p postaci-demo`.
- [ ] **Step 3:** Yaz.
- [ ] **Step 4:** Geçtiğini gör; `cargo test -p postaci-core -p postaci-demo` tümü geçer.
- [ ] **Step 5: Kaydet.** `postaci-core: takvimde oluşturma, düzenleme, taşıma ve uygunluk`

### Task 6: Alıcı kutusunu katılımcılar için de kullanmak

**Files:**
- Modify: `crates/postaci-app/src/compose/recipient_box.rs`, `crates/postaci-app/src/compose/view.rs` (çağrılar)
- Kaynak: `RecipientBox.xaml.cs` (`SuggestAsync`, `NameFor` atamaları)

**Interfaces:**
- Consumes: Task 5 (`CalendarViewModel::{suggest_attendees, find_name}`), `ComposeViewModel::{suggest_recipients, find_name, set_to, set_cc, set_bcc}`.
- Produces:
  - `pub trait RecipientSource: 'static { fn suggest(&self, typed: String) -> Pin<Box<dyn Future<Output = Vec<MailboxAddress>>>>; fn find_name(&self, address: String) -> Pin<Box<dyn Future<Output = Option<String>>>>; }` ve `ComposeViewModel`, `CalendarViewModel` için sarmalayıcılar.
  - `RecipientBox(source: Rc<dyn RecipientSource>, value: String, on_change: EventHandler<String>, marks: HashMap<String, RecipientMark>, id: String, label: String, placeholder: Option<String>, trailing: Option<Element>) -> Element`. Yazma penceresi kendi `to/cc/bcc` değerini, `set_*` ile `on_change`'i ve `recipient_marks`'ı verir; katılımcılar boş `marks` verir.
- [ ] **Step 1:** Mevcut `compose_probe`'u çalıştır ve sonucu not et (taban).
- [ ] **Step 2:** Bileşeni yeniden yaz; davranış değişmez.
- [ ] **Step 3:** `cargo test -p postaci-app` ve WSL'de `compose_probe` önceki gibi geçer; clippy temiz.
- [ ] **Step 4: Kaydet.** `postaci-app: alıcı kutusu yazma penceresinden bağımsız`

### Task 7: Tarih ve saat alanları

**Files:**
- Create: `crates/postaci-app/src/calendar/fields.rs`
- Modify: `crates/postaci-app/src/calendar/month.rs` (ay ızgarası `MonthGrid` olarak ayrılır; `MiniMonth` onu kullanır), `crates/postaci-app/src/calendar/mod.rs`, `crates/postaci-app/assets/app.css`, `crates/postaci-app/src/lib.rs` (testler)
- Kaynak: `AppointmentDialog.xaml` (`CalendarDatePicker`, `TimePicker MinuteIncrement=15 ClockIdentifier=24HourClock`)

**Interfaces:**
- Consumes: `calendar::month::{month_grid, weekday_headers, first_day_of_week}`, `format::mail_format::{day_month_year, month_year}`.
- Produces:
  - `MonthGrid(year: i32, month: u32, today: NaiveDate, selected: Option<NaiveDate>, busy: Rc<BTreeSet<NaiveDate>>, on_pick: EventHandler<NaiveDate>, on_month: EventHandler<(i32, u32)>) -> Element`: 4a'nın küçük ay görünümü ve sınıfları (`mm-*`) aynen.
  - `DateBox(value: Option<NaiveDate>, label: String, disabled: bool, placeholder: Option<String>, on_change: EventHandler<Option<NaiveDate>>) -> Element`: 150 px kutu, tıklayınca altında `MonthGrid` açılır (Esc ve dışarı tıklama kapatır); kutu `day_month_year` gösterir; elle yazılan tarih `parse_day(text) -> Option<NaiveDate>` (çekirdekte `format::mail_format`'a eklenir, "14.12.2026" ve "14 Aralık 2026" kabul eder) ile okunur.
  - `TimeSelect(value: NaiveTime, options: Vec<NaiveTime>, label: String, on_change: EventHandler<NaiveTime>) -> Element`: `select` öğesi, "HH:MM".
- [ ] **Step 1:** `parse_day` için çekirdek testi yaz: `typed_days_are_read_in_both_forms` (tr "14.12.2026", "14 Aralık 2026"; boş ve "31.02.2026" → `None`). Düştüğünü gör.
- [ ] **Step 2:** `parse_day`'i ve bileşenleri yaz; `MiniMonth`'u `MonthGrid`'e taşı.
- [ ] **Step 3:** Testler ve WSL'de `calendar_probe` önceki gibi geçer (küçük ay değişmedi); clippy temiz.
- [ ] **Step 4: Kaydet.** `postaci-app: tarih kutusu, saat seçimi ve ayrı ay ızgarası`

### Task 8: Etkinlik diyaloğu ve oluşturma/düzenleme akışı

**Files:**
- Create: `crates/postaci-app/src/calendar/appointment.rs`
- Modify: `crates/postaci-app/src/calendar/mod.rs` (düğme, Ctrl+N, diyaloğun açılması), `crates/postaci-app/src/calendar/detail.rs` (Düzenle etkin), `crates/postaci-app/src/calendar/grid.rs` (boş saate ve bloğa çift tıklama), `crates/postaci-app/src/shortcuts.rs` (`CalendarCommand::NewEvent`), `crates/postaci-app/assets/app.css`, `crates/postaci-app/src/lib.rs`
- Kaynak: `AppointmentDialog.xaml`, `CalendarPage.xaml.cs` (`OnNewEvent`, `CreateEventAsync`, `EditEventAsync`, `EditWhenLoadedAsync`)

**Interfaces:**
- Consumes: Task 1, 5, 6, 7; 4a'nın diyalog sınıfları (`.dialog`, `.dialog-buttons`, hata şeridi).
- Produces:
  - `pub enum EditorRequest { New { start: NaiveDateTime }, Edit(CalendarDetail) }`; `CalendarPage` bir `Signal<Option<EditorRequest>>` tutar.
  - `AppointmentDialog(calendar: Shared<CalendarViewModel>, request: EditorRequest, on_close: EventHandler<()>) -> Element`: `AppointmentForm` bir sinyalde; alanlar tasarımın sırası ve grupları; `role="dialog"`, `aria-modal="true"`, `aria-labelledby="appt-title"`; açılınca odak `#appt-subject`; Enter (açıklama dışında) birincil, Esc İptal; birincil düğme `state.is_acting` iken devre dışı. Form gövdesi diyaloğa sığmazsa kendi içinde kayar, başlık ve düğmeler sabit kalır. Diyalog açıkken tuşlar sayfaya geçmez (`stop_propagation`): F6, Ctrl+Z, Ctrl+N ve F5 sayfayı etkilemez; Tab diyaloğun içinde döner. Birincil: `form.build(zone)`; hata → `form.error`; değilse yeni için `calendar.create`, düzenleme için `calendar.update(original, built, body_changed, attendees_changed, times_changed)`; `true` dönerse kapanır, `false` ise açık kalır (sayfanın hata şeridi hatayı söyler).
  - `shortcuts::calendar`: `(true, "n" | "N") => Some(CalendarCommand::NewEvent)` (her odakta).
  - Izgara: `wg-col` boşluğuna `ondoubleclick` → `slot_at(offsetY)` ile `EditorRequest::New`; bloğa `ondoubleclick` → seç ve ayrıntı yüklenince (`is_loading_detail` biter ve `detail` o kimlikse; en çok 5 s, seçim değişirse vazgeç) `begin_edit`; `Some(detail)` → `EditorRequest::Edit`.
  - Ayrıntıdaki Düzenle: `begin_edit` → `EditorRequest::Edit`.
- [ ] **Step 1: Testleri yaz:** `shortcuts.rs`'te `ctrl_n_makes_a_new_event`; `lib.rs`'te diyaloğun SSR çıktısı için `the_appointment_dialog_has_its_fields_in_windows_order` (Konu, Katılımcılar, Tüm gün, Başlangıç, Bitiş, Uygunluğu göster, Konum, Yinele, Anımsatıcı, Durumum, Açıklama sırasıyla; başlık "Yeni etkinlik"; birincil "Kaydet").
- [ ] **Step 2:** Düştüğünü gör: `cargo test -p postaci-app` (WSL).
- [ ] **Step 3:** Yaz. Uygunluk düğmesi bu görevde yalnız yer tutar (Task 9 doldurur).
- [ ] **Step 4:** Geçtiğini gör; clippy temiz.
- [ ] **Step 5: Kaydet.** `postaci-app: etkinlik diyaloğu, yeni etkinlik ve düzenleme`

### Task 9: Uygunluk çizelgesi

**Files:**
- Create: `crates/postaci-app/src/calendar/availability.rs`
- Modify: `crates/postaci-app/src/calendar/appointment.rs`, `crates/postaci-app/assets/app.css`, `crates/postaci-app/src/lib.rs`
- Kaynak: `AvailabilityView.cs`, `AppointmentDialog.xaml.cs` (`LoadAvailabilityAsync`, `FollowForm`)

**Interfaces:**
- Consumes: Task 2 (`rows`, `band`, `hour_lines`, `hint`, `LEGEND`, `status_text`), Task 5 (`availability`, `find_names`, `account_email`), alıcı alanının etiketli adları (`RecipientField::from_value(..).pills` adı olanlar).
- Produces: `AvailabilityView(rows: Vec<AvailabilityRow>, band: Option<Band>) -> Element` (satır: 24 px, solda 170 px baş harfli yuvarlak ve ad, `title` adres ya da hata; sağda saat çizgileri, bloklar `blk {status_class}` tonuyla ve 3 px şeritle, hata satırında soluk "Bilgi yok"; bant tüm satırları keser, saat etiketi üst satırda; altta açıklama). Diyalog: "Uygunluğu göster" bir nesil sayacıyla okur (`find_names` ile `availability` `join!`), halka yalnız okurken, sonra ipucu `hint(day)`, hata `fmt(Appointment_AvailabilityFailed, [hata])`; bir kez açıldıktan sonra gün ya da katılımcı değişince yeniden okur, yalnız saat değişince `band`'i yeniden hesaplar; açılınca `scrollIntoView`.
- [ ] **Step 1: Testi yaz:** `lib.rs`'te `the_availability_rows_draw_their_blocks_and_band` (SSR: iki satır, ilk satır "Siz", bir blok `left:` yüzdesiyle, bant etiketi "10:00–10:30", açıklamada üç öğe).
- [ ] **Step 2:** Düştüğünü gör.
- [ ] **Step 3:** Yaz.
- [ ] **Step 4:** Geçtiğini gör; renk testi ve clippy temiz.
- [ ] **Step 5: Kaydet.** `postaci-app: uygunluk çizelgesi`

### Task 10: Izgarada sürükleme ve bitiş değiştirme

**Files:**
- Modify: `crates/postaci-app/src/calendar/grid.rs`, `crates/postaci-app/src/calendar/mod.rs` (`set_dragging`), `crates/postaci-app/assets/app.css`
- Kaynak: `WeekGridView.cs` (`OnChipPressed`, `OnChipMoved`, `OnChipReleased`, `CancelDrag`, `Restore`)

**Interfaces:**
- Consumes: Task 3, Task 5 (`move_event`, `resize_event`, `set_dragging`, `state.is_acting`, `state.redraws`).
- Produces: saatli `Chip`'e `onpointerdown` (sol düğme; `is_acting` değilse ve `entry.can_edit()` ise sürükleme adayı, `on_resize_edge` ve `can_resize_on` ile tür), `onpointermove`, `onpointerup`, `onlostpointercapture` (JS `setPointerCapture` bir `document::eval` ile). Sürüklerken bloğun `transform` ya da `top/height`'i yerel bir sinyalden çizilir; `set_dragging(true)` başlarken, `false` biterken. Eşik geçilmeden bırakmak tıklamadır (seçer). Bırakınca `snap_move`/`resize_minutes` sonucu sıfırsa yerine döner; değilse `move_event(id, start + gün + dakika)` ya da `resize_event(id, end + dakika)`. Yakalama kaybı sürüklemeyi iptal eder. İmleç: üzerine gelince alt şeritte `ns-resize`; sürüklerken `move` ya da `ns-resize` (sınıfla). Düzenlenemeyen ve tüm gün blokları yalnız seçer.
- [ ] **Step 1: Testi yaz:** `lib.rs`'te `only_editable_timed_blocks_are_draggable` (SSR: kendi saatli etkinliğinin bloğunda `data-drag="1"`, toplantı davetinde ve tüm gün bloğunda yok).
- [ ] **Step 2:** Düştüğünü gör.
- [ ] **Step 3:** Yaz.
- [ ] **Step 4:** Geçtiğini gör; clippy temiz.
- [ ] **Step 5: Kaydet.** `postaci-app: ızgarada sürükleyerek taşıma ve bitiş değiştirme`

### Task 11: Önizleme ve pencere sınaması

**Files:**
- Modify: `crates/postaci-app/examples/preview.rs` (`appointment light|dark out.html [new|edit-series|availability|error]`), `crates/postaci-app/examples/calendar_probe.rs`

**Interfaces:**
- Consumes: Task 8–10, `--demo`.
- Pencere sınamasına eklenecek denetimler (4a'nın sıkılaştırılmış düzeniyle: okuma `wait_js` ile, tıklama okumadan sonra):
  - `ctrl_n_opens_a_new_event`: `#appt-title` "Yeni etkinlik", odak `#appt-subject`.
  - `a_new_event_shows_in_the_grid`: konu "Sınama etkinliği" yazılır, Kaydet; diyalog kapanır, aynı adlı blok görünür.
  - `edit_changes_the_event`: blok seçilir, Düzenle, konu "Sınama etkinliği 2", Kaydet; blok yeni adla.
  - `editing_a_series_asks_the_scope`: "Haftalık özet", Düzenle, `#scope-title` görünür, "Tüm seri" → başlık "Seriyi düzenle", tarih kutuları devre dışı; İptal.
  - `availability_opens_with_you_first`: yeni etkinlikte katılımcı olarak demo kişisi, "Uygunluğu göster" → ilk satır "Siz", en az bir blok.
  - `dragging_moves_an_event`: "Sınama etkinliği 2" bloğu `PointerEvent`'lerle 48 px aşağı sürüklenir → `offsetTop` 48 artar.
  - `moving_a_meeting_asks_first`: "Kampanya planlaması" sürüklenir → soru "Güncellemeyi gönder" düğmesiyle; İptal → blok eski yerinde.
  - `a_double_click_on_an_empty_hour_opens_a_new_event`: boş bir 14:00 hücresine `dblclick` → başlangıç saati 14:00.
  - Sonunda sınamanın oluşturduğu etkinlik silinir (demo kalıcı değil ama sıra bağımsız kalsın).
- [ ] **Step 1:** Sınamayı ve önizleme modlarını yaz.
- [ ] **Step 2:** WSL'de `cargo run -q -p postaci-app --example calendar_probe` çalıştır ve oku; FAIL'lerin nedenini bul, kodu düzelt.
- [ ] **Step 3:** Sınama art arda üç koşuda çıkış 0. Önizlemeler (açık, koyu; tr ve en) tarayıcı bölmesinde gözle denetlenir: yeni etkinlik, seri düzenleme (şerit ve kilitli tarihler), uygunluk açık, hata şeridi.
- [ ] **Step 4: Kaydet.** `postaci-app: etkinlik diyaloğu önizlemesi ve pencere sınaması`

### Task 12: Belgeler, gerçek sunucu listesi ve son denetim

**Files:**
- Modify: `docs/core-eslesme.md` (4b satırları dosya ve test adıyla; 5 ve 7'ye kalanlar gerekçesiyle), `docs/gelistirme.md` (yeni "## Aşama 4b: Takvime yazmak" bölümü), `README.md` (aşama tablosu), `docs/superpowers/specs/2026-12-10-postaci-linux-design.md` (7.5'te "08–18" → "07–20")

- [ ] **Step 1:** Eşleşme tablosunda "Aşama 4b" yazan her satırı Rust adıyla doldur (`CreateAsync` → `create`, `EditRequested` → `begin_edit`'in dönüşü, `IsBusy` → `set_dragging`, …). `CalendarEditingTests`, `CalendarSyncTests`, `DeleteUndoTests` satırları test adlarıyla. Kişi kartı satırları Aşama 5'te kalır.
- [ ] **Step 2:** `gelistirme.md`'ye komutları, pencere denetimi tablosunu (Task 11'in satırları) ve "Aşama 4b gerçek sunucu denetimi" listesini "bekliyor" satırlarıyla ekle:
  - yeni etkinlik oluşturulur ve Outlook'ta ya da telefonda doğru saatte görünür
  - düzenlenir (konu, saat), değişiklik Outlook'ta görünür
  - sürüklenerek taşınır ve bitişi değiştirilir
  - kullanıcının kendisini katılımcı yaptığı toplantı "Gönder" ile oluşturulur; davet gelir
  - iş günleri serisi (son tarih iki hafta sonra) oluşturulur, bir tekrar ve tüm seri ayrı ayrı düzenlenir
  - uygunluk çizelgesi kullanıcının kendi meşgul bloklarını gösterir
  - bütün deneme etkinlikleri silinir; yalnız sayılar, süreler ve sunucu sürümü not edilir
- [ ] **Step 3:** README satırını "4b bitti; gerçek sunucu denetimi bekliyor" yap.
- [ ] **Step 4:** Son denetim: WSL'de `cargo test --workspace --all-targets`, `cargo clippy --workspace --all-targets -- -D warnings`, `calendar_probe` ve `compose_probe`. Windows'ta `cargo test -p postaci-core -p postaci-demo`.
- [ ] **Step 5: Kaydet.** `Belge: Aşama 4b eşleşme tablosu, pencere denetimi ve sunucu kontrol listesi`
