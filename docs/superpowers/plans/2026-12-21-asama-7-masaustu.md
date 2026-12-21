# Aşama 7: Masaüstü uyumu — uygulama planı

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Postacı masaüstüyle Windows'taki gibi konuşsun:

- yeni posta bildirimleri, düğmeleriyle, sessiz saatlere uyarak,
- anımsatıcılar (Katıl, Ertele, Kapat, Hazırlan),
- sistem tepsisi ve kapatınca tepsiye küçültme,
- görev çubuğu rozeti,
- oturum açılışında başlatma (`--tray`),
- tek örnek,
- iletiyi yazdırma.

**Architecture:** Önceki aşamaların üç katmanı aynen. EWS işlemleri hazır (`get_reminders`, `dismiss_reminder`, `snooze_reminder`, `find_appointments`, `get_appointment`, `get_meeting_invitation`); yeni EWS kodu yazılmaz.

Çekirdekte (`postaci-core`), D-Bus'sız ve Dioxus'suz:

- `notifications` modülü:
  - `quiet` (sessiz saatler) ve `text` (metin temizliği);
  - `content`: bildirimlerin başlık, gövde ve düğmeleri;
  - `center`: hangi bildirimin gösterileceği, hangisinin kapatılacağı, düğmenin ne yapacağı. Masaüstüne `Notifier` arayüzünden konuşur.
- `reminders` modülü: `timing` ve `watcher`.
- `startup`: autostart dosyasının içeriği ve durumu (saf işlevler).
- `MainViewModel` bildirimden gelen eylemlerle büyür.

`postaci-app`'te masaüstü uçları:

- `desktop/notify_dbus.rs`: `Notifier`'ın `zbus` uygulaması;
- `desktop/badge.rs`: LauncherEntry;
- `desktop/instance.rs`: tek örnek;
- `desktop/autostart.rs`: dosyayı yazmak ve silmek;
- `tray.rs`: `ksni`;
- `mail/print.rs`: yazdırma penceresi.

Kabuk (`shell.rs`) bunları oturumla birlikte kurar ve kapatır.

**Tech Stack:** Rust stable (rustup), edition 2024, Dioxus 0.7.10 desktop (WebKitGTK, wry 0.53 `print()`), tokio, chrono.

Yeni doğrudan bağımlılıklar; kullanıcı 2026-12-21'de onayladı:

- `ksni` 0.3.9 (indirildi; `zbus` 5 kullanır, varsayılan özelliği `tokio`);
- `zbus` 5 (`Cargo.lock`'ta 5.19 var; `default-features = false`, `features = ["tokio"]`);
- `unicode-segmentation` 1 (`Cargo.lock`'ta 1.14 var; `postaci-core`'a).

Simge dönüştürme aracı Python 3 ve PIL (Fedora'da var).

**Spec:** [`docs/superpowers/specs/2026-12-21-asama-7-masaustu-design.md`](../specs/2026-12-21-asama-7-masaustu-design.md) (onaylı tasarım) ve üst belge [`2026-12-10-postaci-linux-design.md`](../specs/2026-12-10-postaci-linux-design.md): 5.2, 5.4 (yazdırma), 7.5 (anımsatıcılar), 7.9. Önceki plan: [`2026-12-18-asama-6-ayarlar.md`](2026-12-18-asama-6-ayarlar.md).

## Kapsam

**Bu aşamada:** tasarımın "Kapsam" bölümünün tamamı.

Tasarımcının kararları bağlayıcıdır:

- Ertele'nin varsayılan süreyi kullanması,
- düğme sırası (Katıl, Ertele, Kapat, Hazırlan),
- tek renkli tepside tema simgeleri,
- tepsi yokken küçültülmüş açılış,
- demonun bildirim ve tepsi göstermesi ama autostart, rozet ve tek örneğe girmemesi,
- yeniden başlatmada adın önce bırakılması.

**Sonraki aşamaya kalanlar:**

- Flatpak Background portalı ve kesin D-Bus kimliği (Aşama 8),
- uygulamanın kendi simgesi (Aşama 8),
- GNOME ve X11'de baştan sona deneme (Aşama 8).

## Global Constraints

- **Kaynak:** davranışın doğruluk kaynağı C# deposu, commit `96d1e71`.
  - Depo: `gh repo clone ordaolmayanadam/postaci`. Bu oturumda `/tmp/claude-1000/s/672157253198/scratchpad/src/postaci` altında; yoksa yeniden indirilir.
  - Okuma: `git -C <depo> show 96d1e71:<yol>`.
  - Dosyalar:
    - `src/ExchangeMail.App/Services/{NotificationService,TrayIcon,StartupTaskService}.cs`
    - `src/ExchangeMail.App/{App.xaml.cs,MainWindow.xaml.cs,Program.cs}`
    - `src/ExchangeMail.App/Views/{ShellPage.xaml.cs,MailPage.xaml.cs}`
    - `src/ExchangeMail.App/Helpers/HtmlViewer.cs` (yazdırma)
    - `src/ExchangeMail.ViewModels/{QuietHours,NotificationText,ReminderTiming,ReminderWatcher,MainViewModel}.cs`
    - `tests/ExchangeMail.Core.Tests/{QuietHoursTests,NotificationTextTests,ReminderTimingTests,RemindersTests,AppStartupTests}.cs` ve `MainViewModel`'in bildirim testleri
  - Tasarımla çelişirse kaynak kazanır. Tasarımda Linux için açıkça değiştirilen satırlar bunun dışındadır: Ertele, düğme sırası, metin kuralları, autostart durumu, demo.
- **Dal:** `asama-7`, `main`'den açıldı (tasarım işlemesi üstünde).
- **Katman kuralı:**
  - `postaci-core`'da `dioxus`, `zbus`, `ksni`, dosya sistemine yazan autostart kodu ve süreç başlatma olmaz.
  - Autostart dosyasının içeriği ve okunması çekirdekte saf işlevdir; yazmak ve silmek arayüzdedir.
  - Arayüzde kural olmaz: sessiz saat, bildirim içeriği, eylem eşlemesi, anımsatıcı zamanlaması ve tepsi menüsünün hangi öğelerinin etkin olduğu çekirdekte ya da saf işlevlerde.
- **Masaüstü arayüzleri:**
  - Bildirim (`Notifier`), rozet, tek örnek ve autostart birer arayüzün arkasındadır.
  - Testler sahteleriyle çalışır; gerçek oturum veriyoluna çıkmaz.
  - D-Bus kodunun ileti düzeni, bellek içi eşler arası (`p2p`) bir `zbus` bağlantısıyla sınanabiliyorsa öyle sınanır. Yoksa ileti kuran saf işlevler sınanır; gerçek veriyolu yalnız pencere sınamasında, özel bir `dbus-run-session` içinde kullanılır.
- **Metinler:**
  - Bütün metinler resx anahtarlarından gelir: `Notification_*`, `Reminder_*`, `Tray_*`, `Mail_*`, `Meeting_*`, `Common_*`.
  - Yeni Linux anahtarları `Linux.resx` ve `Linux.en.resx`'e girer: `Settings_LinuxTrayUnavailable`, `Notification_LinuxDemo`.
  - `generated.rs` yalnız `tools/gen-strings.py` ile yazılır.
  - Testler Türkçe metinle doğrular.
- **Ölçüler ve süreler:**
  - Önizleme en çok 140 karakter.
  - Çoklu bildirimde en çok 3 gönderen.
  - Rozet en çok 99.
  - Anımsatıcı denetimi 1 dk.
  - Katılım satırı ve davet okuma en çok 2 s bekler.
  - Ertele seçenekleri: önündeki toplantıda 15, 10, 5 dk ve başlangıç; diğerlerinde 5, 10, 15, 30, 60 dk. Varsayılan 5.
- **Palet:** yeni renk yok. Renkli tepsi simgesi Windows'un dosyasından gelir ve uygulamaya gömülür. `kararlar.md`'ye istisna olarak yazılır; `app.css` renk testi değişmez.
- **Saat:** sessiz saatler ve anımsatıcılar oturum saatiyle (`session.clock`). Testler sabit +03:00 saatle ve `tokio::time::pause` ile.
- **Ağ ve günlük:**
  - Exchange dışında istek yok.
  - Günlüğe yalnız işlem adı ve hata türü yazılır (`diagnostics::log`). Bildirim metni, gönderen, konu, yer ve bağlantı yazılmaz; "anımsatıcı: ertele" gibi eylem adı yazılır.
- **Gerçek hesap:** yalnız Task 16'da, kullanıcının kendi elinde. Anımsatıcı yalnız deneme için açılan bir etkinlikte ertelenir ve kapatılır; bildirim kişinin kendine gönderdiği postayla denenir.
- **Demo:**
  - Gerçek `~/.config/autostart`'a yazmaz.
  - Rozet göndermez.
  - Tek örnek adı almaz.
  - Bildirim başlıklarına `Notification_LinuxDemo` eklenir.
- **Testler:**
  - Ağa çıkmaz (`FakeEwsServer` ya da `DemoTransport`).
  - Dosya yazan testler geçici klasörde çalışır.
  - Süreç başlatan kod birim testinde çalıştırılmaz.
- **Derleme:** `cargo test --workspace --all-targets` ve `cargo clippy --workspace --all-targets -- -D warnings` geçer.
- **Kayıt mesajları:** Türkçe, sonunda `Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>`.
- **C# → Rust kuralları:** önceki planlardakiler aynen. Ekler:
  - C# `NotificationService`'in olayları (`MessageRequested`, `ReminderActionRequested`, ...) tek bir `NoticeCommand` yayınına döner.
  - Windows bildirim etiketleri (`Tag`, `Group`) yerine sunucunun verdiği kimlik ve uygulamanın kendi tablosu kullanılır.
  - `AppNotificationActivatedEventArgs` ve uygulamayı bildirimden başlatma Linux'ta yoktur; `TryTakeLaunch*` taşınmaz ("değişti" diye eşlenir).

## Review Focus

1. **Başka yerde okunan ya da silinen posta.** Bildirimi kalkmalı. Birden çok iletiyi kapsayan bildirim ancak hepsi okununca kalkmalı. → Task 7 `a_notice_goes_once_all_its_messages_are_read`.
2. **Sessiz saatler.**
   - Gece yarısını aşan aralık doğru olmalı.
   - Hafta sonu ve toplantı sessizliği çalışmalı.
   - Sessizken yalnız yüksek önemli posta, o da ayar açıksa bildirilmeli.
   - Takvim yalnız gerektiğinde sorulmalı; okunamazsa sessiz sayılmamalı.
   → Task 2, Task 7 `quiet_hours_hold_back_all_but_high_importance`.
3. **Anımsatıcının tekrarlanmaması.**
   - Exchange anımsatıcı zamanını oynattığında yeniden bildirilmemeli.
   - Ertelenen süresi dolunca yeniden gelmeli; kapatılan hiç gelmemeli.
   - Başka yerde kapatılanın bildirimi kalkmalı.
   - Parola reddedilince istek gitmemeli.
   → Task 5.
4. **Kötü metinler.** Denetim karakterli, `<b>`/`&` içeren ya da emojinin ortasından bölünecek gönderen, konu ve önizleme bildirimi bozmamalı. İşaretleme destekleyen sunucuda biçim enjekte edilmemeli. → Task 3.
5. **`--tray` açılışı.**
   - Pencere hiç görünmemeli.
   - Parola gerekiyorsa görünmeli.
   - Tepsi yoksa küçültülmüş açılmalı.
   - İkinci `--tray` açılışı çalışan pencereyi öne getirmemeli.
   → Task 11, Task 13.
6. **Tek örnek ve yeniden başlatma.** "Şimdi yeniden başlat" yeni süreci kendine teslim etmemeli: ad, yeni süreç başlamadan bırakılmalı. → Task 11 `a_restart_lets_go_of_the_name_first`.
7. **Demo gerçek masaüstünü kirletmemeli.** Demo autostart'a yazmamalı, rozet göndermemeli, tek örnek adını almamalı. → Task 11, Task 12.
8. **Bildirim düğmesi, oturum kapandıktan sonra ya da ileti listede yokken.** Okundu yap ve Sil, listede olmayan iletide doğrudan sunucuya gitmeli. Oturum kapatıldıysa eylem yok sayılmalı ve günlüğe yazılmalı. → Task 6, Task 10.

---

### Task 1: Bağımlılıklar ve Linux metinleri

**Files:**
- Modify:
  - `Cargo.toml` (çalışma alanı)
  - `crates/postaci-app/Cargo.toml`: `ksni`, `zbus`
  - `crates/postaci-core/Cargo.toml`: `unicode-segmentation`
  - `crates/postaci-core/strings/Linux.resx`, `Linux.en.resx`
  - `crates/postaci-core/src/strings/generated.rs` (üretilir)

- [ ] **Step 1: Bağımlılıkları ekle.** `cargo add` ile ekle; `Cargo.lock`'ta yalnız `ksni` yeni olmalı. Kontrol: `git diff Cargo.lock`.
- [ ] **Step 2: Metinleri ekle.**
  - `Settings_LinuxTrayUnavailable`: "Masaüstünüzde sistem tepsisi yok; pencereyi kapatmak Postacı'yı kapatır." / "Your desktop has no system tray; closing the window quits Postacı."
  - `Notification_LinuxDemo`: "(demo)".
  - `python3 tools/gen-strings.py --source-git <C# deposu> --commit 96d1e71`.
- [ ] **Step 3: Çalıştır.** `cargo test -q -p postaci-core strings`: `every_key_has_turkish_and_english_text` yeni anahtarlarla geçer. Clippy.
- [ ] **Step 4: Kaydet.** "Bağımlılıklar (ksni, zbus, unicode-segmentation) ve Aşama 7 metinleri"

### Task 2: Sessiz saatler

**Files:**
- Create: `crates/postaci-core/src/notifications/{mod.rs,quiet.rs}`
- Kaynak: C# `QuietHours.cs`, `QuietHoursTests.cs`

**Interfaces:**
- `quiet::is_quiet(p: &UserPreferences, now: NaiveDateTime, busy: Option<bool>) -> bool`
- `quiet::needs_calendar(p, now) -> bool`
- `quiet::to_notify(items: &[MailSummary], quiet: bool, high_importance: bool) -> Vec<MailSummary>`
- `quiet::is_busy(events: &[CalendarEvent], now: Time) -> bool`
- Saatler tercihteki `"HH:mm"` metninden okunur; okunamazsa aralık yok sayılır.

- [ ] **Step 1: Testleri yaz.** C#'taki on iki test aynı adların snake_case karşılıklarıyla:
  - `a_range_over_midnight`, `a_range_within_a_day`, `off_means_never_quiet_by_the_clock`, `the_same_start_and_end_is_no_range`
  - `weekends`, `meetings`, `broken_times_mean_no_range`, `the_calendar_is_asked_only_when_it_matters`
  - `while_quiet_only_high_importance_mail_is_shown_when_allowed`, `defaults`, `busy_or_away_now_counts`
- [ ] **Step 2: Çalıştır, düştüğünü gör.**
- [ ] **Step 3: Uygula.**
- [ ] **Step 4: Çalıştır.** `cargo test -q -p postaci-core notifications`.
- [ ] **Step 5: Kaydet.** "postaci-core: sessiz saatler"

### Task 3: Bildirim metni ve içerikleri

**Files:**
- Create: `crates/postaci-core/src/notifications/{text.rs,content.rs}`
- Kaynak: C# `NotificationText.cs`, `NotificationTextTests.cs`, `NotificationService.ShowNewMail`, `ShowReminder`, `WhenText`

**Interfaces:**
- **Metin:**
  - `text::clean(s: &str) -> String`: denetim karakterleri (`\n` ve `\t` dışında) çıkar; temizse aynı metin.
  - `text::shorten(s, max: usize) -> String`: grafem kümeleriyle keser, "…" ekler.
  - `text::markup(s) -> String`: `&`, `<`, `>` kaçışı (`body-markup` olan sunucu için).
- **İçerik:** `Notice { title, body: Vec<String>, actions: Vec<(ActionKey, String)>, urgency: Urgency, category: &'static str, resident: bool }`
  - `ActionKey`: `Default`, `MarkRead`, `Delete`, `Respond(MeetingResponse)`, `Join`, `Snooze`, `Dismiss`, `Prepare`.
  - Anahtarın D-Bus'taki adı ayrı bir işlevle (`"default"`, `"read"`, `"delete"`, `"accept"`, `"tentative"`, `"decline"`, `"join"`, `"snooze"`, `"dismiss"`, `"prepare"`).
- **Kurucular:**
  - `content::new_mail(items: &[MailSummary], invitation: Option<&MeetingInvitation>) -> Notice`
  - `content::reminder(due: &DueReminder, attendance: Option<&str>, now: Time) -> Notice`
  - `content::info(title, text) -> Notice`
  - Demo eki (`Notification_LinuxDemo`) bir parametredir.

- [ ] **Step 1: Testleri yaz.**
  - **`NotificationTextTests`, değişti:**
    - `control_characters_are_left_out`
    - `what_is_allowed_stays_as_it_is`
    - `shortening_never_splits_an_emoji`
    - `shortening_keeps_a_joined_emoji_whole_or_leaves_it_out` (👨‍👩‍👧, bayrak)
    - `short_text_is_not_shortened_and_is_cleaned`
  - **Yeni:**
    - `markup_characters_are_escaped_for_servers_that_read_markup`
    - `one_message_says_who_what_and_offers_read_and_delete`: başlık gönderen; ad yoksa `Notification_NewMessage`; konu yoksa `Common_NoSubject`; önizleme 140.
    - `an_invitation_says_when_and_where_and_offers_answers`
    - `several_messages_count_and_name_three_senders`: tekil/çoğul, yinelenen ad bir kez.
    - `a_reminder_says_how_long_until_and_lists_join_snooze_dismiss_prepare`: sıra; bağlantısızda Katıl yok; görevde Hazırlan yok; bugün değilse tarih; kritik ve `resident`.
    - `the_demo_says_so_in_the_title`
- [ ] **Step 2: Çalıştır, düştüğünü gör.**
- [ ] **Step 3: Uygula.** `DueReminder` Task 5'te tanımlanır. Bu görevde `reminders/mod.rs`'te yalnız tipi açılır (alanları: `reminder: EventReminder`, `join_url: Option<String>`, `key()`).
- [ ] **Step 4: Çalıştır.**
- [ ] **Step 5: Kaydet.** "postaci-core: bildirim metinleri ve içerikleri"

### Task 4: Anımsatıcı zamanlaması

**Files:**
- Create: `crates/postaci-core/src/reminders/{mod.rs,timing.rs}`
- Kaynak: C# `ReminderTiming.cs`, `ReminderTimingTests.cs`

**Interfaces:**
- `timing::starts_in(start: Time, now: Time) -> String`
- `timing::snooze_choices(start, now, is_meeting) -> (Vec<SnoozeChoice>, String)`
- `timing::snooze_delay(value: Option<&str>, start, now) -> Duration`
- `timing::default_snooze(start, now, is_meeting) -> Duration`: Linux; seçeneklerin varsayılanıyla `snooze_delay`.

- [ ] **Step 1: Testleri yaz.**
  - `the_reminder_says_how_long_until_the_start`
  - `a_meeting_ahead_snoozes_until_minutes_before_it_starts`
  - `a_meeting_under_way_or_a_task_snoozes_for_a_while`
  - `the_snooze_button_takes_the_default_choice` (Linux)
  - C#'taki `An_invitation_is_answered_from_its_notification` testi Task 6'da karşılanır.
- [ ] **Step 2–4:** Kırmızı, uygula, yeşil.
- [ ] **Step 5: Kaydet.** "postaci-core: anımsatıcı zamanlaması"

### Task 5: Anımsatıcı izleyicisi

**Files:**
- Create: `crates/postaci-core/src/reminders/watcher.rs`
- Kaynak: C# `ReminderWatcher.cs`, `RemindersTests.cs`, `ShellPage.AttendanceOfAsync`

**Interfaces:**
- `ReminderWatcher::new(session: Arc<MailSession>) -> ReminderWatcher` (`Clone`, `Arc<Inner>`).
- `events() -> broadcast::Receiver<ReminderEvent>`; `ReminderEvent::Due(DueReminder)` | `Gone(String)`.
- `check().await` (tek denetim) ve `run(cancel)` (dakikada bir).
- `dismiss(id).await`, `snooze(id, delay).await`.
- `attendance(&DueReminder).await -> Option<String>`: 2 s sınırlı.
- Toplantı bağlantısı: `calendar::link::find_meeting_link` ve tercihteki `meeting_hosts`.
- Parola reddi: istemci zaten durur. İzleyici `PasswordRefused` görünce döngüyü bitirir.

- [ ] **Step 1: Testleri yaz** (`FakeEwsServer`, `start_paused`):
  - `due_reminders_are_reported_once_with_their_meeting_and_come_back_after_snoozing`
  - `a_reminder_is_shown_once_even_when_exchange_moves_its_time_and_not_again_after_dismissing`
  - `a_reminder_dismissed_elsewhere_is_gone`
  - `reminders_of_events_that_are_over_are_left_alone`
  - `reminders_stop_checking_once_the_password_is_refused`
  - `attendance_is_left_out_when_exchange_is_slow`
- [ ] **Step 2–4:** Kırmızı, uygula, yeşil.
- [ ] **Step 5: Kaydet.** "postaci-core: anımsatıcı izleyicisi"

### Task 6: Posta görünüm modelinin bildirim eylemleri

**Files:**
- Modify: `crates/postaci-core/src/mail/{main.rs,actions.rs,connection.rs}`
- Kaynak: C# `MainViewModel.{MarkReadFromNotificationAsync,DeleteFromNotificationAsync,RespondFromNotificationAsync,InvitationForNotificationAsync,OpenInboxMessageAsync,OpenWhenLoaded}`

**Interfaces:**
- `mark_read_from_notification(id: &str).await`: satır listede varsa onu okundu yapar; yoksa sunucuya gönderir, `MessagesRead` yayınlar ve arka planda yeniler.
- `delete_from_notification(id).await`: seçim bozulmaz; listede yoksa sunucuya gider. Silinmiş Öğeler sayısı artar.
- `respond_from_notification(id, response).await`: durum metni (`Meeting_Accepted`, ...).
- `invitation_for_notification(&MailSummary).await -> Option<MeetingInvitation>`: 2 s sınırlı.
- `open_inbox_message(id).await` ve `open_when_loaded(id)`: liste yüklenince bir kez açar.

- [ ] **Step 1: Testleri yaz:**
  - `started_from_a_notification_the_message_opens_once_the_inbox_is_loaded`
  - `mark_as_read_on_a_notification_updates_the_row`
  - `mark_as_read_on_a_notification_for_a_message_not_in_the_list_asks_the_server`
  - `delete_on_a_notification_leaves_the_selection_alone`
  - `an_invitation_is_answered_from_its_notification`
  - `a_slow_invitation_makes_a_plain_notification`
- [ ] **Step 2–4:** Kırmızı, uygula, yeşil.
- [ ] **Step 5: Kaydet.** "postaci-core: bildirimden gelen posta eylemleri"

### Task 7: Bildirim merkezi

**Files:**
- Create: `crates/postaci-core/src/notifications/center.rs`
- Kaynak: C# `ShellPage.{OnNewMail,IsBusyNowAsync,OnNotificationClicked,OnMailAction,OnInviteAction,OnReminderAction}`, `NotificationService` kimlik tablosu

**Interfaces:**
- **Arayüz:**
  ```rust
  pub trait Notifier: Send + Sync {
      fn capabilities(&self) -> Capabilities;   // actions, body_markup
      fn show(&self, notice: &Notice) -> BoxFuture<Option<u32>>;
      fn close(&self, id: u32) -> BoxFuture<()>;
  }
  ```
  - Sunucudan gelen olaylar merkeze `NotifierEvent::{Action { id, key }, Closed { id }, Token { id, token }}` olarak verilir.
- **Merkez:** `NotificationCenter::new(session, notifier, demo: bool)`.
  - `new_mail(items, mail: &MainViewModel).await`:
    - tercih ve sessiz saat denetimi;
    - takvim gerekiyorsa son 1 dakikayı kapsayan `find_appointments`; hata olursa sessiz değil;
    - tek davet için `invitation_for_notification`.
  - `messages_read(ids)`, `reminder_due(due, attendance)`, `reminder_gone(key)`, `info(title, text)`.
  - `event(e) -> Option<NoticeCommand>`.
- **Komutlar:** `NoticeCommand`: `OpenMessage(String)`, `OpenInbox`, `MarkRead(String)`, `Delete(String)`, `Respond(String, MeetingResponse)`, `OpenCalendar`, `Prepare { id, start }`, `Snooze { id, delay }`, `Dismiss(ItemId)`, `Join(String)`. Düğmeli eylemlerde komutla birlikte bildirim kapatılır.
- Sunucu düğme desteklemiyorsa içerik düğmesiz gider; `body_markup` varsa gövde kaçışlanır.
- `show_notifications` kapalıyken posta bildirimi yok. `show_reminders` kapalıyken anımsatıcı bildirimi yok.

- [ ] **Step 1: Testleri yaz** (sahte `Notifier`):
  - `new_mail_is_shown_unless_notifications_are_off`
  - `quiet_hours_hold_back_all_but_high_importance`
  - `the_calendar_is_asked_only_for_meetings_and_a_failure_is_not_quiet`
  - `a_notice_goes_once_all_its_messages_are_read`
  - `buttons_become_commands_and_close_their_notice`
  - `a_click_opens_the_message_or_the_inbox`
  - `a_server_without_actions_gets_no_buttons`
  - `markup_is_escaped_only_for_servers_that_read_it`
  - `a_reminder_gone_elsewhere_closes_its_notice`
  - `reminders_follow_their_own_switch`
  - `an_event_for_an_unknown_notice_is_ignored`
- [ ] **Step 2–4:** Kırmızı, uygula, yeşil.
- [ ] **Step 5: Kaydet.** "postaci-core: bildirim merkezi"

### Task 8: D-Bus bildirim sunucusuna bağlanmak

**Files:**
- Create: `crates/postaci-app/src/desktop/notify_dbus.rs`. `desktop.rs`, `desktop/mod.rs` olur; içindeki `open_url`, `open_file` yerinde kalır.
- Kaynak: freedesktop Notifications 1.2: `Notify`, `CloseNotification`, `GetCapabilities`, `ActionInvoked`, `NotificationClosed`, `ActivationToken`

**Interfaces:**
- `DbusNotifier::connect().await -> Option<DbusNotifier>`: oturum veriyolu yoksa ya da sunucu yanıt vermezse `None`. Uygulama bildirimsiz çalışır, günlüğe yazar.
- `Notifier` uygulaması:
  - `app_name` "Postacı";
  - `app_icon` kurulumdaki simge adı (`internet-mail`, Aşama 8'de değişir);
  - ipuçları `desktop-entry`, `category`, `urgency`, `resident`;
  - zaman aşımı `-1`.
- Sinyaller bir görevde dinlenir ve `NotifierEvent` olarak bir kanala yazılır.
- `zbus` p2p ile sınanabiliyorsa bellek içi sahte sunucu kullanılır. Değilse ileti kuran saf işlevler: `hints(&Notice)` ve `actions(&Notice, caps)`.

- [ ] **Step 1: Testleri yaz:**
  - `hints_carry_urgency_category_and_desktop_entry`
  - `actions_go_as_key_label_pairs_default_first`
  - p2p olursa: `a_notice_reaches_the_server_and_its_action_comes_back`
- [ ] **Step 2–4:** Kırmızı, uygula, yeşil.
- [ ] **Step 5: Kaydet.** "postaci-app: freedesktop bildirimleri"

### Task 9: Demo posta kutusunda anımsatıcılar

**Files:**
- Modify: `crates/postaci-demo/src/{mailbox.rs,transport.rs}`, testler `crates/postaci-demo/src/calendar_tests.rs` ya da yeni `reminders_tests.rs`
- Kaynak: EWS `GetReminders`, `PerformReminderAction` (fikstürler `postaci-ews/src/ops/reminders.rs` testlerinden)

**Interfaces:**
- **Takvim:** demo takvimine açılıştan 12 dk sonra başlayan, 15 dk anımsatıcılı, Jitsi bağlantılı bir toplantı eklenir ("Haftalık durum").
- **`GetReminders`:** penceredeki, kapatılmamış anımsatıcıları verir. Ertelenen yeni zamanında gelir.
- **`PerformReminderAction`:** `Dismiss` ve `Snooze` bellekte tutulur.

- [ ] **Step 1: Testleri yaz:**
  - `the_demo_has_a_meeting_whose_reminder_is_due_soon`
  - `dismissed_and_snoozed_reminders_are_remembered`
- [ ] **Step 2–4:** Kırmızı, uygula, yeşil.
- [ ] **Step 5: Kaydet.** "postaci-demo: anımsatıcılar"

### Task 10: Kabukta bildirimler ve anımsatıcılar

**Files:**
- Modify: `crates/postaci-app/src/{shell.rs,session.rs,main.rs,window.rs}`, `crates/postaci-app/src/calendar/*` (Hazırlan: toplantıyı seçili açmak)
- Kaynak: C# `ShellPage.xaml.cs` (kurulum ve söküm), `MainWindow.BringToFront`

**Interfaces:**
- **Kurulum:**
  - `ShellView` oturumla birlikte bir `NotificationCenter` ve bir `ReminderWatcher` kurar.
  - `MailEvent::NewMailArrived` merkezin `new_mail`'ine, `MessagesRead` `messages_read`'ine gider.
  - İzleyicinin `Due` olayı katılım satırıyla `reminder_due`'ya, `Gone` olayı `reminder_gone`'a gider.
- **Komutlar:**
  - `OpenMessage`: pencereyi öne getirir, Posta'ya geçer, `open_inbox_message`.
  - `OpenInbox`: pencereyi öne getirir, gelen kutusunu açar.
  - `MarkRead`, `Delete`, `Respond`: `MainViewModel`'in bildirim yöntemleri.
  - `OpenCalendar`: Takvim.
  - `Prepare`: mevcut `ShowInCalendar` yolu.
  - `Snooze`, `Dismiss`: izleyiciye.
  - `Join`: `desktop::open_url`.
- **Öne getirme:** `window::bring_to_front(token: Option<String>)`. Görünür yapar, küçültmeyi kaldırır, `XDG_ACTIVATION_TOKEN` varsa GTK penceresine `set_startup_id` verir, sonra `present`. Planlama notu: tao `WindowExtUnix::gtk_window()`.
- **Söküm:** oturum kapanınca (ya da parola reddedilince) izleyici durur, merkez açık bildirimlerini kapatır, rozet sıfırlanır. Sonradan gelen eylem yok sayılır.
- Uygulama düzeyinde tek bir `DbusNotifier` olur (`Startup`'ta); oturumlar onu paylaşır.

- [ ] **Step 1: Testleri yaz:**
  - `lib.rs` `shell_notices`: sahte `Notifier` ile SSR'de kurulan kabuk; `NewMailArrived` sahte notifier'a bir bildirim düşürür. `OpenMessage` komutu sayfayı Posta'ya geçirir.
  - `signing_out_stops_the_reminders_and_closes_the_notices`.
- [ ] **Step 2–4:** Kırmızı, uygula, yeşil. `compose_probe`, `calendar_probe`, `contacts_probe`, `settings_probe` ok.
- [ ] **Step 5: Kaydet.** "postaci-app: kabukta bildirimler ve anımsatıcılar"

### Task 11: Tek örnek, rozet ve `--tray` bayrağı

**Files:**
- Create: `crates/postaci-app/src/desktop/{instance.rs,badge.rs}`
- Modify: `crates/postaci-app/src/{args.rs,main.rs,restart.rs,shell.rs}`
- Kaynak: C# `Program.cs`, `App.Restart`, `NotificationService.SetBadge`, `App.OnLaunched` (`StartedInTray`)

**Interfaces:**
- **Bayrak:** `Args.tray: bool` (`--tray`). `to_args()` onu yeniden başlatmaya taşımaz; yeniden başlatılan uygulama pencereli açılır.
- **Tek örnek:**
  - `instance::claim(name) -> Claim`: `Claim::First(Instance)` | `Claim::Running(Proxy)`.
  - `Instance` `Activate(token: String)` yöntemini sunar ve bir kanala yazar.
  - İkinci açılış `Activate`'i `XDG_ACTIVATION_TOKEN` ile çağırıp çıkar. `--tray` ile gelen ikinci açılış çağırmadan çıkar.
  - Ad: `io.github.ordaolmayanadam.Postaci` (geçici; Aşama 8'de kesinleşir). Demo hiç ad almaz.
- **Yeniden başlatma:** `restart` önce `Instance::release()`, sonra yeni süreç.
- **Rozet:** `badge::set(count: u32)`. `/io/github/ordaolmayanadam/Postaci/LauncherEntry` yolundan `com.canonical.Unity.LauncherEntry.Update` sinyali; `application://postaci.desktop`; `count` en çok 99; `count-visible`. Demo göndermez. Kabuk `inbox_unread_count` değiştikçe çağırır.
- **Saf işlevler (testlenir):**
  - `instance::name(demo) -> Option<&str>`
  - `instance::second_start(args) -> SecondStart::{Activate, Nothing}`
  - `badge::properties(count) -> (i64, bool)`

- [ ] **Step 1: Testleri yaz:**
  - `args.rs`: `tray_is_read_and_not_passed_on_to_a_restart`
  - `the_demo_takes_no_instance_name_and_sends_no_badge`
  - `a_second_start_brings_the_window_unless_it_is_for_the_tray`
  - `the_badge_caps_at_ninety_nine_and_hides_at_zero`
  - `a_restart_lets_go_of_the_name_first` (sıra, sahte `Instance` ile)
- [ ] **Step 2–4:** Kırmızı, uygula, yeşil.
- [ ] **Step 5: Kaydet.** "postaci-app: tek örnek, rozet ve --tray"

### Task 12: Oturum açılışında başlatma

**Files:**
- Create: `crates/postaci-core/src/startup.rs`, `crates/postaci-app/src/desktop/autostart.rs`
- Modify:
  - `crates/postaci-core/src/settings_view.rs` (başlatma durumu)
  - `crates/postaci-core/src/settings_page/layout.rs`
  - `crates/postaci-app/src/settings/{mod.rs,controls.rs,application.rs}`
- Kaynak: C# `StartupTaskService.cs`, `IStartupService`, `StartupState`, `SettingsViewModel.{StartWithWindows,LoadStartupAsync}`

**Interfaces:**
- **Çekirdek:**
  - `startup::desktop_file(exe: &Path) -> String`: `[Desktop Entry]`, `Type=Application`, `Name=Postacı`, `Exec=<exe> --tray`, `X-GNOME-Autostart-enabled=true`.
  - `startup::state(contents: Option<&str>) -> StartupState::{Enabled, Disabled}`: dosya yoksa, `Hidden=true` ise ya da `X-GNOME-Autostart-enabled=false` ise kapalı.
  - `trait StartupService { fn state(&self) -> StartupState; fn set(&self, on: bool) -> Result<StartupState, String>; }`
  - `SettingsViewModel::with_startup(service)`, `start_at_login() -> bool`, `set_start_at_login(on)`. Hata, mevcut hata şeridine `Settings_SaveFailed` biçiminde gider.
- **Uygulama:**
  - `autostart::Autostart { dir: PathBuf, exe: PathBuf }`; `dir` `$XDG_CONFIG_HOME/autostart`. `exe`, `~/.local/bin/postaci` varsa o, yoksa `/proc/self/exe`.
  - Demo'da servis yok; kart görünmez (`LinuxCards.start_at_login = !demo`).
- **Ayarlar:** "Oturum açılışında başlat" kartı (`CardId::StartAtLogin`), Uygulama bölümünde, Windows'taki yerinde.

- [ ] **Step 1: Testleri yaz:**
  - `core/startup.rs`: `the_file_starts_postaci_in_the_tray`, `a_file_turned_off_by_the_desktop_reads_as_off`
  - `core/settings_view_tests.rs`: `tray_and_startup_settings_are_applied_and_saved` (sahte servis)
  - `app/desktop/autostart.rs` (geçici klasör): `turning_on_writes_the_file_and_off_removes_it`
  - `app/lib.rs` `settings_page`: `start_at_login_shows_with_a_service_and_not_in_the_demo`. Var olan `start_at_login_is_not_shown_yet` bu adla değişir.
  - Eşleme: `Startup_turned_off_in_Windows_cannot_be_turned_on_here` → "değişti", `a_file_turned_off_by_the_desktop_reads_as_off`.
- [ ] **Step 2–4:** Kırmızı, uygula, yeşil.
- [ ] **Step 5: Kaydet.** "Oturum açılışında başlatma"

### Task 13: Tepsi

**Files:**
- Create:
  - `crates/postaci-app/src/tray.rs`
  - `crates/postaci-app/assets/tray/{tray.png,tray-unread.png}`
  - `tools/tray-icons.py`
- Modify:
  - `crates/postaci-app/src/{shell.rs,main.rs,window.rs,restart.rs}`
  - `crates/postaci-app/src/settings/controls.rs`
  - `crates/postaci-core/src/settings_view.rs`
- Kaynak: C# `TrayIcon.cs`, `MainWindow.xaml.cs` (`HideToTray`, `OnClosing`, `BuildTrayMenu`, `UpdateTray`, `RemoveTrayIcon`), `App.OnLaunched`, `AppStartupTests`

**Interfaces:**
- **Simgeler:**
  - `tools/tray-icons.py <C# deposu>`: `Tray-light.ico` ve `Tray-light-unread.ico`'nun 32 px katmanını PNG'ye çevirir. Renkli olan hangisiyse o; araç `.ico`'daki katmanları listeler ve seçer. Çıktı depoya girer.
  - Tek renkli modda tema adları: `mail-unread` ve `internet-mail`. Planlama notu: Breeze'de ikisinin de tek renkli (`-symbolic`) karşılığı var mı, uygulama sırasında `/usr/share/icons/breeze` altında bakılır; yoksa adlar orada bulunanlarla değişir ve `kararlar.md`'ye yazılır.
- **Model (saf, testlenir):** `TrayModel { signed_in, unread, monochrome, demo }`.
  - `menu() -> Vec<TrayEntry>`: Aç, Yeni posta (oturumla), Yeni postaları denetle (oturumla), ayraç, Çıkış.
  - `tooltip() -> String`
  - `icon() -> TrayIcon::{Pixmap(&'static [u8]), Name(&'static str)}`
- **`ksni`:** `PostaciTray` `ksni::Tray`'i uygular; `activate` → `TrayCommand::Show`. Menü öğeleri `TrayCommand::{Show, NewMail, CheckMail, Exit}`.
  - Komutlar bir kanaldan ana pencerenin görev döngüsüne gelir.
  - `Handle::update` ile okunmamış sayısı ve tek renk değişikliği yansıtılır.
- **Var mı:** `tray::available().await -> bool` (`org.kde.StatusNotifierWatcher` ve `IsStatusNotifierHostRegistered`).
  - `SettingsViewModel` `tray_available: bool` alır.
  - "Kapatınca tepsiye küçült" ve "Tek renkli tepsi simgesi" yoksa devre dışıdır; açıklama `Settings_LinuxTrayUnavailable`.
- **Kapatma:**
  - Ana pencerenin kapatma isteği: tepsi var ve `minimize_to_tray` açıksa `WindowCloseBehaviour::WindowHides`, ilk seferinde `content::info(Tray_StillRunning*)` ve `tray_hint_shown = true`. Değilse uygulama kapanır.
  - Çıkış: `compose::window::close_all(true)`, tepsi simgesi kaldırılır, süreç biter.
- **`--tray` açılışı:**
  - Tepsi var ve kayıtlı hesapla kendiliğinden bağlanılabiliyorsa ana pencere görünmez kurulur (`with_visible(false)`).
  - Bağlantı parola isterse pencere gösterilir.
  - Tepsi yoksa pencere küçültülmüş açılır.
- **Yeniden başlatma:** simge yeni süreçten önce kaldırılır.

- [ ] **Step 1: Testleri yaz:**
  - `tray.rs`:
    - `the_menu_offers_mail_only_when_signed_in`
    - `the_tooltip_counts_unread_mail`
    - `monochrome_uses_theme_icons`
    - `the_demo_says_so_in_the_tooltip`
  - `main.rs` ya da `window.rs` (saf karar işlevi `start_visibility(args, tray, can_auto_connect) -> Visibility::{Shown, Hidden, Minimized}`):
    - `a_start_for_the_tray_never_shows_the_window`
    - `a_start_for_the_tray_shows_the_window_when_signing_in_needs_the_user`
    - `without_a_tray_a_start_for_the_tray_is_minimized`
  - `close_action(prefs, tray) -> Close::{Hide { hint }, Quit}`: `closing_hides_to_the_tray_once_with_a_hint`.
  - `app/lib.rs` `settings_page`: `tray_settings_are_off_without_a_tray`.
- [ ] **Step 2–4:** Kırmızı, uygula, yeşil.
- [ ] **Step 5: Kaydet.** "postaci-app: sistem tepsisi"

### Task 14: Yazdırma

**Files:**
- Create: `crates/postaci-app/src/mail/print.rs`
- Modify: `crates/postaci-app/src/mail/{mod.rs,reading.rs}`, `crates/postaci-app/src/shortcuts.rs` (Ctrl+P zaten eşleniyorsa yalnız etkinleştirme)
- Kaynak: C# `MailPage.OnPrintClick`, `HtmlViewer.PrintAsync`, `MailFormat.PrintHeader`

**Interfaces:**
- `print::open(html: String, session)`: görünmez bir pencere (`with_visible(false)`) yalnız ileti gövdesini, yazdırma başlığıyla birlikte çizer. Gömülü resimler okuma bölmesiyle aynı protokolden; uzak resimler o iletiye verilen izne göre.
- Sayfa yüklenince (`onmounted` sonrası, belge `load` olayı) `window().print()` çağrılır; GTK yazdırma penceresi açılır. Dönünce pencere kapanır.
- `MailCommand::Print` açık ileti varken etkin; okuma bölmesinin "…" menüsündeki "Yazdır" etkin.

- [ ] **Step 1: Testleri yaz:**
  - `mail/mod.rs`: `print_is_offered_for_an_open_message`. Var olan `compose_for(MailCommand::Print)` beklentisi değişir: komut bir yazma penceresi değildir, yazdırma yoluna gider.
  - `print.rs` SSR: `the_printout_is_the_body_with_its_header_and_no_app_chrome`.
  - `lib.rs` `reading_pane`: `the_print_item_is_enabled_with_a_message`.
- [ ] **Step 2–4:** Kırmızı, uygula, yeşil. Yazdırma penceresinin açılması elle denenir (Task 16).
- [ ] **Step 5: Kaydet.** "postaci-app: iletiyi yazdırma"

### Task 15: Önizleme ve pencere sınaması

**Files:**
- Create: `crates/postaci-app/examples/desktop_probe.rs`
- Modify: `crates/postaci-app/examples/preview.rs` (Ayarlar Uygulama bölümü: tepsi yok ve oturumla başlatma kartı)

**Sınama düzeni:**
- `dbus-run-session -- cargo run -q -p postaci-app --example desktop_probe`, başsız KWin'de, `POSTACI_HOME` geçici klasörüyle.
- Sınama aynı süreçte özel veriyoluna sahte bir `org.freedesktop.Notifications` sunucusu kaydeder. Bu sunucu gelen `Notify`'ları sayar ve istenince `ActionInvoked` gönderir.
- Demo `--demo-incoming=5` ile açılır.

**Denetimler (en az):**
- `the_mail_page_opens`
- `new_mail_is_notified`: başlık gönderen, gövde konu, düğmeler `read`/`delete`.
- `read_on_the_notice_marks_the_row_read`
- `the_reminder_is_notified_with_its_buttons`: Katıl, Ertele, Kapat, Hazırlan.
- `dismiss_on_the_reminder_closes_it`
- `prepare_opens_the_meeting_in_the_calendar`
- `quiet_hours_hold_back_new_mail`: Ayarlar'da açılır, yeni ileti bildirilmez.
- `print_is_enabled_for_an_open_message`: menü öğesi etkin; diyalog açılmaz.

**Kararsızlık:** önceki sınamaların kuralı; bekleme ile tıklama ayrı. Değişiklikten sonra üç kez art arda yeşil.

- [ ] **Step 1: Sınamayı yaz, çalıştır, kırmızıyı gör.**
- [ ] **Step 2: Uygulamadaki eksikleri gider (testle). Üç kez yeşil.** Diğer dört sınama da ok.
- [ ] **Step 3: Önizlemeleri üret, bak.**
- [ ] **Step 4: Kaydet.** "postaci-app: masaüstü pencere sınaması"

### Task 16: Belgeler ve son denetim

**Files:**
- Modify:
  - `docs/core-eslesme.md`: bütün "Aşama 7" satırları Rust test adlarıyla. `NotificationService.cs`, `TrayIcon.cs`, `StartupTaskService.cs`, `ReminderWatcher.cs` için üye bölümleri.
  - `docs/gelistirme.md`: "## Aşama 7: Masaüstü uyumu". Pencere denetimi tablosu, görsel denetim, iki kontrol listesi ("bekliyor").
  - `README.md`: 7 satırı; sonraki "8".
  - `CLAUDE.md`: Durum ve Komutlar (`desktop_probe` ve `dbus-run-session`).
  - `docs/kararlar.md`

**Gerçek masaüstü kontrol listesi** (kullanıcının ekranında, demo ile):
- tepsi simgesi ve menüsü, renkli ve tek renkli, okunmamışla değişmesi;
- kapatınca tepsiye küçülme ve ilk seferki bilgi bildirimi;
- yeni posta bildirimi ve düğmeleri;
- anımsatıcı bildirimi ve düğmeleri;
- rozet;
- ikinci açılışta pencerenin öne gelmesi;
- oturum açılışında tepside başlama (çıkış yapıp girerek);
- yazdırma penceresi ve PDF'e kaydetme.

**Gerçek sunucu kontrol listesi:**
- kendine gönderilen postanın bildirimi ve "Okundu yap";
- deneme etkinliğinin anımsatıcısının gelmesi, ertelenip geri gelmesi ve kapatılınca Outlook'ta da kapanması;
- Outlook'ta kapatılan anımsatıcının bildiriminin kalkması.

- [ ] **Step 1: Belgeleri yaz.** Kontrol: `grep -c "Aşama 7 (" docs/core-eslesme.md` → 0.
- [ ] **Step 2: Bütün denetim.**
  - `cargo test --workspace --all-targets` ve `cargo clippy --workspace --all-targets -- -D warnings`.
  - Pencere sınamaları hepsi ok: `desktop_probe`, `settings_probe`, `contacts_probe`, `calendar_probe`, `compose_probe`, `editor_probe`.
- [ ] **Step 3: Kaydet.** "Belge: Aşama 7 eşleşme tablosu, pencere denetimi ve kontrol listeleri"
