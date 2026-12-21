# Uygulama sırasında verilen kararlar

Planı uygularken plan ile tasarım belgesi arasında ya da plan ile kod arasında çıkan çelişkilerde verilen kararlar ve son incelemede ertelenen küçük bulgular. Her satır: karar, nedeni, yanlışsa bedeli. Aşama 1, 2, 3 ve 4a'nın defterleri aşama bitince silinmişti; onların kararları tasarım belgelerinde ve PR açıklamalarında.

## 2026-12-10-asama-0-deneme

Plan: docs/superpowers/plans/2026-12-10-asama-0-deneme.md

- Task 1: Ruling: added tools/wsl-run.sh (not in plan) — wsl.exe expands $VARS before bash -c, so a runner script sets PATH/CARGO_TARGET_DIR — none if wrong.
- Task 3: Ruling: auth::next treats 500 after credentials as Done (SOAP fault body), and 200 on Probe as Done — EWS returns faults with 500; anonymous access is impossible in practice — none.
- Task 4: Ruling: rustls ring provider with #[allow(deprecated)] — avoids aws-lc-rs C build in the spike; ring lacks post-quantum KEX only — production picks provider in Stage 1.
- Task 4: Ruling: --check-epa runs only after the main (CBT) handshake succeeded — an EPA refusal must not be mistaken for, or add to, bad-password attempts — one extra auth on the account.
- Task 5: Ruling: built and tested on Windows (MSVC, WebView2) while WSL WebKitGTK packages wait for sudo — user is away and asked to keep coding — WebKitGTK-specific issues (blur cost, DMABUF, drag/resize under WSLg) surface only at Task 7 WSLg run.
- Task 5: Ruling: rss_mb has a cfg(windows) K32GetProcessMemoryInfo branch beside the Linux VmRSS one — needed for the test to run on Windows — none.
- Task 5: Ruling: TitleBar takes children (Saydam/Düz, Açık/Koyu buttons live in the titlebar) and CSS is include_str'd into with_custom_head instead of asset!() — no dx bundler needed, nothing loaded from the internet — none.
- Task 5: Ruling: rss_mb measures only the host process; WebKit/WebView2 render in child processes, so Task 7 must sum the process tree — memory target judged on the tree.
- Task 6: Ruling: list row pitch 78 px (mockup .it offsetHeight 77 + 1 px margin, measured in mockup) instead of plan's 76 — plan said to measure — none; tests keep the plan's 76 values since row_h is a parameter.
- Task 6: Ruling: <base target="_self"> instead of "_blank" — Dioxus 0.7.10 never sets wry's new_window_req_handler, so on WebKitGTK target=_blank clicks do nothing; sub-frame navigations reach Dioxus's navigation handler, which hands http(s)/mailto to webbrowser::open (xdg-open on Linux) and cancels. Sample message keeps one explicit target=_blank link to show the gap — production must strip targets in the sanitizer or patch dioxus-desktop to expose new_window_req_handler.
- Task 6: Ruling: link-handler call is observed with BROWSER=echo (webbrowser crate honours $BROWSER) instead of our own println — Dioxus consumes http(s) URLs before the user navigation handler — none.
- Task 6: Ruling: added --liste/--govde/--koyu/--duz/--kaydir flags — screenshots and fps runs without input (computer-use not approvable remotely) — none.

## 2026-12-14-asama-4b-takvim-yazma

Plan: docs/superpowers/plans/2026-12-14-asama-4b-takvim-yazma.md

- Task 1: Ruling: form tests were written in the same step as the code, so no RED was seen; four deliberate breakages (half-hour rounding, all-day last day, off-step times, times_changed) each failed their tests (5 FAILED) — cost if wrong: a test that cannot fail would go unnoticed.
- Task 3: Ruling: snap_move holds the days to the columns shown, which C# `Snap` does not (it could move an event into a week not on screen) — the plan's Review Focus 3 asks for it — cost if wrong: a drag past the last column can no longer move an event into next week.
- Task 3: Ruling: a press counts as a drag from 4 px on (C# `Abs(d) < 4` is a click); the plan's test line `(-4, 4)` as a click was corrected to C# — cost if wrong: none.
- Task 4: Ruling: RED, testler uygulamadan sonra yazıldığı için transport.rs geçici olarak stash'e alınarak görüldü (6 FAILED, 52 geçti) — aynı kanıt, sıra farklı — bedel: yok. Uygunluk testindeki çift kilit (aynı ifadede iki mailbox() kilidi) testte düzeltildi.
- Task 5: Ruling: update ayrıntıyı yalnız load yeniden okumadıysa okur (C# her zaman okur) — load değişen seçili etkinliği zaten okuyor, ikinci GetItem gereksiz — bedel: yok denecek kadar az; listede görünmeyen değişiklik (gövde) yine okunur.
- Task 5: Ruling: taşıma/boyut değiştirme sayfanın tek işini (begin_action) soru sorulmadan önce alır — C#'ta kilit yok; çift sürükleme iki istek göndermesin — bedel: soru açıkken başka yazma bekler (yalnız redraws artar).
- Task 5: Ruling: "g" biçimi için mail_format::date_time eklendi (taşıma sorusundaki tarih-saat) — plan biçimin adını verip işlevi tanımlamıyordu — bedel: yok.
- Task 5: Ruling: availability boş kullanıcı adresini göndermez (C# gönderir) — boş adres sunucuda hata satırı olur — bedel: yok.
- Task 6: Ruling: RecipientBox'ın kaynağı Rc<dyn RecipientSource> değil Shared<dyn RecipientSource> (Arc, işaretçi eşitliği) — Dioxus prop'ları PartialEq ister, Rc<dyn> değildir; uygulamada zaten Shared var — bedel: yok.
- Task 6: Ruling: aynı commit'te Task 1'in form.rs'indeki `% != 0` WSL clippy'sinin istediği is_multiple_of'a çevrildi — clippy -D warnings Görev 12'nin koşulu — bedel: yok.
- Task 7: Ruling: parse_day kültürün kısa tarihini ve ay adlı tarihini okur (tr dışında en-GB/en-US da) — kutu kültürün biçimini gösteriyor, geri okuyabilmeli — bedel: yok.
- Task 7: Ruling: DateBox'ta "bugün" halkası sistem saatinden (Local::now), oturum saatinden değil — bileşen imzasında oturum yok — bedel: demo'nun sabit saatinde halka gerçek bugünde durur, yalnız görsel.
- Task 7: Ruling: uygulama CSS/step_month testleri bileşenle aynı adımda yazıldı, RED görülmedi (planın RED adımı yalnız parse_day için) — bedel: bu iki testin düşebildiği kanıtlanmadı.
- Task 8: Ruling: EditorRequest::Edit(Box<CalendarDetail>) (plan: Edit(CalendarDetail)) — clippy large_enum_variant -D warnings — bedel: yok.
- Task 8: Ruling: kaydetme başarısızsa sayfanın hata metni diyaloğun hata şeridine de yazılır (plan: yalnız sayfanın şeridi) — şerit diyaloğun arkasında perdede kalıyor — bedel: aynı hata iki yerde.
- Task 8: Ruling: "Durumum" seçeneklerindeki renkli kare açılır listenin yanında seçili durumu gösterir; listenin içindeki seçeneklerde kare yok — yerel select seçeneğe öğe koyamaz — bedel: açık listede renkler görünmez.
- Task 8: Ruling: Enter'ı tüketen alıcı kutusu (öneri seçimi, hap yapma) artık olayı yukarı geçirmez (stop_propagation) — diyalogda Enter birincil düğmedir; yazma penceresinde üstte Enter dinleyen yok — bedel: yok (compose_probe 14/14).
- Task 8: Ruling: perdeye tıklamak diyaloğu kapatmaz (yalnız İptal/Esc) — tasarım "Kapatma: İptal ya da Esc"; yazılanlar kaybolmasın — bedel: yok.
- Task 8: Ruling: Uygunluğu göster düğmesi bu görevde devre dışı yer tutucu — plan "yalnız yer tutar" — bedel: yok (Görev 9 doldurur).
- Task 9: Ruling: çizelge formu bir use_effect ile izler; karşılaştırma son okumanın istendiği gün/katılımcılarla (C#: son başarılı okumanınkiyle) — okuma sürerken yapılan her tuş vuruşu yeni okuma başlatmasın — bedel: yok.
- Task 10: Ruling: basışın bloktaki yüksekliği JS ile (clientY − blok üstü) ölçülür, sonra on_resize_edge — Dioxus element_coordinates alt öğeye (konu metni) göre — bedel: yok.
- Task 10: Ruling: gün sütununun genişliği basışta JS'ten eşzamansız gelir; gelmeden yapılan sürükleme 0 gün sayar — bedel: ilk milisaniyelerde gün aşırı hızlı sürükleme aynı günde kalır.
- Task 10: Ruling: alt şeritteki ns-resize imleci CSS ile (.blk-edge), C#'taki gibi pointermove'da hesaplanmaz — bedel: yok.
- Task 10: Ruling: bırakılan blok yazma bitene kadar bırakıldığı yerde tutulur (held); sürüklemeden sonra gelen tıklama seçmez (C# gibi) — bedel: yok.
- Task 10: Ruling: set_dragging mod.rs yerine grid.rs'teki Chip'ten çağrılır — bedel: yok.
- Task 11: Ruling: AppointmentDialog'a önizleme için iki seçmeli prop (show_availability, error) — SSR'de tıklanamıyor, uygunluk ve hata şeridi başka yoldan çizilemez — bedel: uygulamanın hiç vermediği iki prop.
- Task 11: Ruling: önizlemede "availability" görünümü Kampanya toplantısının düzenleyicisi (katılımcıları olsun diye), yeni etkinlik değil — bedel: yok.
- Task 11: Ruling: hata şeridi XAML'deki gibi formun dibinde, göründüğünde görünüme kaydırılır — dipte görünmüyordu — bedel: yok.
- Task 11: Ruling: tarih kutusu day_month_year yerine kısa tarihi gösterir (yeni short_day; plan day_month_year diyordu) — XAML'de CalendarDatePicker DateFormat vermiyor, yani kısa tarih; uzun biçim İngilizcede 150 px'e sığmıyordu. Test: the_date_box_shows_the_short_date RED→GREEN — bedel: Türkçede "14 Aralık 2026" yerine "14.12.2026".
- Task 11: Ruling: sınamanın temizliği yalnız ayrıntıda kendi etkinliği açıkken siler ve bir denetim olarak raporlanır (the_probe_event_is_deleted) — ilk koşuda yanlış seçimle seriyi silmeye kalkıyordu — bedel: yok.
- Final: Ruling: Cancel/Esc/Kaydet locked while the dialog's own save is in flight, without its own RED (same family as fix 2; the demo can't hold a request open long enough to press İptal) — cost if wrong: on a hung server the dialog stays until the request times out
- Final: Ruling: detail delete and meeting response run outside the pane's scope (spawn_forever) — the slow-server probe's cleanup failed because closing the detail cancelled the delete's reload — cost if wrong: a task finishes after its pane is gone (harmless writes to the view model)
- Final: Ruling: day width comes from the first day column's onresize, the resize edge from the edge strip's own pointerdown, instead of the async capture reply — under latency the reply raced the first move (1 of 3 runs flaky) — cost if wrong: before the first resize event, a cross-day drag counts 0 days (as the earlier ruling)
- Final: minor (deferred) — closed in passing by fix 2: resize vs move is now decided at the press
- Final: minor (deferred): Enter on a mistyped date saves with the old date
- Final: minor (deferred): no pointercancel/blur cancel of a drag
- Final: minor (deferred): an availability band outside 07–20 has 0 width (C# keeps 2 px)
- Final: minor (deferred): a save can copy a stale page error into the dialog
- Final: minor (deferred): demo series update copies only subject/location/times
- Final: minor (deferred): stale availability rows and band after a failed re-read
- Final: Ruling: 5-minute resize on events under 15 min kept — C# parity — cost: a sub-quarter event can't snap to quarters by resize
- Final: Ruling: a 0-minute reminder becomes 5 on edit kept — C# parity (ReminderOptions has no 0) — cost: an edited event reminds 5 min early when it didn't before
- Final: Ruling: all-day events in another time zone get their times rewritten on save kept — C# parity — cost: an all-day event made elsewhere may shift a day for others
- Final: Ruling: optional attendees not handled — out of 4b scope (C# dialog has one attendee box) — cost: optional attendees added in Outlook become required on save
- Final: Ruling: availability re-read on every attendee keystroke kept — C# FollowForm does the same; generation drops stale answers — cost: more GetUserAvailability calls while typing
- Final: Ruling: detail.rs component-scoped spawn predates 4a — its delete/respond now spawn_forever (see above); select stays scoped (a newer select supersedes it) — cost: none expected
- Final: Ruling: a drag before the width arrives counts 0 days — existing ruling, now narrower (width measured on resize) — cost: as above
- Final: Ruling: the "today" ring follows the system clock — existing ruling — cost: a wrong system clock marks the wrong day

## 2026-12-14-asama-5-kisiler

Plan: docs/superpowers/plans/2026-12-14-asama-5-kisiler.md

- Task 1: Ruling: compare_text is a method on Culture plus a free compare_text() for the culture in use (plan named only the free function) — the group sort and tests need a chosen culture — cost: none.
- Task 1: Ruling: ContactInfo derives Default (postaci-ews) so tests build contacts briefly — cost: none.
- Task 2: Ruling: the plan's directory_lookup_asks_for_all_properties_by_exact_address / external_addresses_have_no_directory_entry already exist as EWS tests in postaci-ews; the card's own is an_outside_address_says_it_is_not_in_the_directory (only ResolveNames goes) — no duplicate — cost: none.
- Task 2: Ruling: PersonCardState gains automatic_reply_until (local time on the session clock) and shown_members() (groups first, then name, at most 100 as PersonCard.cs) — the title needs the session's zone, and the member order is a rule, so core — cost: none.
- Task 3: Ruling: ContactsViewModel also has notices() with ContactsNotice::PasswordRefused (as the calendar) and shows Mail_PasswordRefused — the plan named no password handling; without it a refused password on this page would only show an error while mail and calendar ask again — cost: one extra shell subscription in Task 8.
- Task 3: Ruling: split_name is pub in view_model (add_to_contacts uses it; Task 4's form reuses it) — cost: none.
- Task 3: Ruling: the C# directory tests ran on the demo; core tests here use FakeEwsServer with the same expectations (demo ones come in Task 5) — cost: none.
- Task 4: Ruling: MainViewModel::show_error(String) already existed (mail/connection.rs); not added again, no test for it — cost: none.
- Task 4: Ruling: ContactForm::title() returns &'static str (plan said String) — the text is a fixed resx string — cost: none.
- Task 5: Ruling: the demo had no ExpandDL answer (the plan listed it as existing); added expand_list over mailbox.groups — the list card needs members — cost: none.
- Task 5: Ruling: the directory search (ResolveNames) finds the colleagues and the list as in C# DemoEwsHandler, not the two outside contacts (the plan said "ve kişileri"; the source wins: outsiders are not in the GAL) — cost: none.
- Task 5: Ruling: DemoContact also keeps given_name/surname (the plan's struct had id, person, company) — the editor writes them and the edit dialog reads them back — cost: none.
- Task 5: Ruling: the plan's "a colleague's chain is ≥3 levels" does not hold for the demo data (deepest chain is 1: Burak → Elif); the test asserts the real chain ["Elif Yıldız"] rather than changing the C#-matched people — cost: the probe's "manager in the card opens their card" uses that one level.
- Task 6: Ruling: the reading pane's recipient line is its own component, mail::header::RecipientLinks (people, id), so reading_pane::each_recipient_is_a_link_and_long_lists_end_in_more renders it without a whole MainViewModel/MessageDetailViewModel — cost: none.
- Task 6: Ruling: DirectoryPerson (postaci-ews) derives Default, for the card's tests — cost: none.
- Task 6: Ruling: the shell's CardLayer has actions: None until Task 7 wires mail/file/schedule — cost: none (same branch).
- Task 6: Ruling: the floating layer (placement under the name, flip above, Esc/outside click, focus back) is JS + DOM and SSR cannot run it; it is checked live in Task 10's contacts_probe — cost: a placement bug shows only there.
- Task 7: Ruling: the dialog's move is an EditorLayer { calendar } component (calendar/appointment.rs) that ShellView renders; the plan's shell::the_event_dialog_opens_on_the_mail_page tests it under a mail-page stand-in (module shell_editor, since lib.rs already had a mod editor) rather than the whole ShellView, which needs a live session, watcher and poll — cost: none (ShellView only places it).
- Task 7: Ruling: the preview example still draws AppointmentDialog itself and its CalendarPage has no Editor (New/Ctrl+N do nothing there) — it only takes pictures — cost: none.
- Task 8: Ruling: the page's SSR tests fill ContactsState directly instead of loading it through DemoTransport (postaci-demo is an optional feature of the app; the demo's contacts are tested in postaci-demo) — cost: none.
- Task 8: Ruling: shortcuts::contacts (ContactsCommand: Ctrl+N, Ctrl+Z outside text, ↑/↓ in the list) — a role=listbox needs arrow keys, C#'s ListView had them — cost: none.
- Task 8: Ruling: UndoBar is generic (offer, on_undo) for mail and contacts; the calendar keeps its own bar, which has a close button the others never had — cost: none.
- Task 8: Ruling: "Yeni kişi", Ctrl+N and Düzenle set the page's ContactDialogFor signal; the dialog itself is drawn in Task 9 — cost: none (same branch).
- Task 9: Ruling: a new contact saved while the directory is shown switches the page to Kişilerim first (C# OnNewContact sets SourceIndex = 0 before CreateAsync); the design's "Kişilerimdeysek liste yeniden yüklenir" reads as the reload, and the source wins — cost: none.
- Task 9: Ruling: a failed save shows the page's error text in the dialog's strip too (the view model's fail() sets the page error; the design asks for both) — cost: none.
- Task 9: Ruling: .dialog.ctd is 508 px wide: 460 px of fields plus the dialogs' 24 px sides — cost: none.
- Task 10: Ruling: the probe check is a_new_contact_is_saved_and_listed, not "…and_selected": the spec (and C# CreateAsync) only reloads the list after a new contact, it selects nothing — cost: a check renamed; if selection is wanted it is a core change.
- Task 10: Ruling: the card's three buttons did not fit on one line in 440 px (449 px); .pc-actions .btn padding 0 10px makes them fit, as the spec asks; the probe checks it (offsetTop equal) — cost: none.
- Task 10: Ruling: ContactDialog takes an optional `error` prop to open with, for the preview's error look (as AppointmentDialog does); SSR test a_save_error_shows_in_the_strip — cost: none.
- Task 10: Ruling: the search text stays when switching between Kişilerim and the directory (C# keeps SearchText too); the probe clears it itself — cost: none.
- Task 10: Ruling: floating card placement is checked live in contacts_probe (inside the window, above or below the name, buttons on one line) — closes the Task 6 note — cost: none.
- Task 11: Ruling: GetAccountPersonAsync has no member of its own: the account's name comes from load_account_name and its photo from the session's DirectoryPhotos (already in the folder pane); the mapping row names both tests — cost: none.
- Task 11: Ruling: added ContactsViewModel.cs and PersonCardViewModel.cs member sections to core-eslesme.md (as CalendarViewModel got in 4a), beyond the "Aşama 5" rows the brief names — cost: none.
- Task 11: Ruling: the real-server check list is written as "bekliyor"; it runs only with the user's own password, as in 4a/4b — cost: none.
- Final: Ruling: re-graded minor 5 (a stale "Daha fazla yükle" answer moving the paging offset) to Important — the user silently misses up to 100 contacts — cost: none.
- Final: Ruling: re-graded minor 6 (the contact dialog not giving the focus back) to Important — keyboard users lose Ctrl+Z and arrows after every save — cost: none.
- Final: minor (deferred): aria-activedescendant="" is emitted with nothing selected, and the "Daha fazla yükle" button sits inside role=listbox (list.rs).
- Final: minor (deferred): each card open adds a ResizeObserver that is never disconnected; after tabbing out and opening another name two observers can move the card.
- Final: Ruling: Ctrl+1/2/3 inside the open card switch the page under it while the card stays — C# Flyout behaviour unverified; the card closes on any click outside — cost: a card left over a new page until Esc/click.
- Final: Ruling: a refused password seen only by the card shows the card's error and does not ask for the password again — the pages ask on their own next load; matches the card's scope in the spec — cost: one extra failed lookup before the prompt.
- Final: Ruling: delete/add_to_contacts/show_person run in page-scoped spawns; a page switch mid-call can cut them off — narrow window, not reproduced; left — cost: an Undo offer or a selection lost on a page switch within ~a second.

## 2026-12-18-asama-6-ayarlar

Plan: docs/superpowers/plans/2026-12-18-asama-6-ayarlar.md

- Task 1: Ruling: tools/gen-strings.ps1 became tools/gen-strings.py (no PowerShell on the Fedora machine); it reproduces 96d1e71's generated.rs byte for byte except the generator's name in the header, and can read the resx straight from a commit (--source-git) — cost: none.
- Task 2: Ruling: the interface scale multiplies every px font-size in app.css (calc(…*var(--ui-scale,1))) except the title bar's; fixed heights (rows, bars) stay px — Windows scales text, not layout — cost: at 130 % long texts may be clipped in fixed-height rows; checked in Task 15's previews.
- Task 2: Ruling: Model<S> gets PartialEq by identity (Arc::ptr_eq), so a model can be a component property — cost: none.
- Task 3: Ruling: ReadableOnPage and TextOn are not ported (WinUI-only): Linux sets carry onAccent/accentText/warningText themselves and the CSS tints status colors with color-mix — cost: none.
- Task 3: Ruling: Buzul's light accent (#2F6BFF) under white text measures 4.498, just below 4.5, so the default set's accent shows "zor okunur"; the palette stays as approved, and the note shows the ratio rounded down to one decimal ("4,4") so it never reads "4,5; en az 4,5" — cost: the note's number can be 0.1 lower than C#'s rounding would show.
- Task 4: Ruling: an unset accent is a private flag on Palette (unset_accent) while the maps keep Buzul's accent to draw with, instead of leaving the key out (plan) — values()/css_variables stay infallible lookups and the existing tests are unchanged — cost: none.
- Task 4: Ruling: an accent left out of a set file is unset, as in C# (Windows' default accent is unset) — it draws the same (Buzul's), and the editor shows "Varsayılan vurgu" — cost: none.
- Task 4: Ruling: file names also replace the characters Windows refuses (\ : * ? " < > |), besides the design's / NUL and control characters — the design wants the file to open on Windows too — cost: none.
- Task 4: Ruling: a set file is read only when it is a regular file, through take(64 KiB + 1) — a link to a device or a growing file cannot hang startup (Review Focus 4) — cost: none.
- Task 4: Ruling: KEY_GROUPS puts messageText under "Yazı ve çizgi", so the groups are not contiguous in KEYS order (the shared nine stay first, in Windows' order) — cost: none.
- Task 5: Ruling: the editor writes the chosen set's name to the preferences after each of its own actions (select, change, import, delete), not on every change of the library's current set (C# OnCurrentChanged) — only the editor changes the set, and no task has to watch the library — cost: none.
- Task 5: Ruling: MailSession builds a folderless library of its own and with_color_sets shares the app's (Startup), as with_preferences does; LoginViewModel passes it on — the tests and the preview need no folder — cost: none.
- Task 5: Ruling: the window probes run on a headless KWin (kwin_wayland --virtual --no-lockscreen) so no window opens on the user's screen; without --no-lockscreen its lock screen stops drawing after about ten idle minutes and the probes hang — cost: none.
- Task 6: Ruling: icons are Lucide names already in icons.rs, chosen per Segoe glyph (e.g. E7ED quiet hours → moon, E765 shortcuts → keyboard); none added — adding one needs Lucide's paths, which would be a download — cost: a few icons are near matches.
- Task 6: Ruling: SearchResult also carries `shortcut: Option<usize>` (the row's place in the flattened list) and ShortcutEntry carries `separator` ("/" for → ←, as C#) — the page scrolls to the row and draws the separator — cost: none.
- Task 6: Ruling: the About card has no header key (its title is app_info::NAME, a literal in XAML); the index uses the name, so "postacı" finds it — cost: none.
- Task 7: Ruling: the tests live in settings_view_tests.rs (#[path]) — the module is long and the tests are a third of it — cost: none.
- Task 7: Ruling: SettingsState also carries has_saved_password; dismiss_info() and saver_error() are added for the page's bars — the page needs to close the success bar and watch the saver's error — cost: none.
- Task 7: Ruling: no "PropertyChanged" list as in C#: the page redraws on any change of the preferences model, so summaries and restart bars follow by themselves — cost: none.
- Task 8: Ruling: status_text() is on the view model and a free status(settings, now) does the work (plan put status_text() on the state) — the status depends on the clock's now — cost: none.
- Task 8: Ruling: a save before any load loads first, as C#, but stops when that load fails (C# went on and sent the form) — sending an unloaded form would overwrite the server's settings unseen — cost: the user sees the load error and presses Save again.
- Task 8: Ruling: the demo keeps the sent UserOofSettings element as it came and answers Get with its children — the demo has no OOF model, and the request already has the response's shape — cost: none.
- Task 9: Ruling: close_all(true) (restart) keeps a window whose draft could not be saved open and cancels the restart with the new Linux text Settings_LinuxRestartDraftFailed; close_all(false) (sign-out) saves when it can and closes regardless — the plan named both cases but no text for the failure — cost: one new string pair.
- Task 9: Ruling: the restart exits with std::process::exit(0) once the new process has started, after the preferences are flushed and the drafts saved — Dioxus has no app-wide quit from a spawned task — cost: no Drop handlers run (nothing left unsaved by then).
- Task 9: Ruling: the sign-out test drives SettingsViewModel::sign_out and renders the sign-in page that follows; the shell's screen switch itself is wired here and checked in Task 15's settings_probe (SSR cannot run the spawned close_all) — cost: the switch is only checked in a window.
- Task 10: Ruling: the rail is its own `shell::Rail` component, so `the_rail_button_opens_settings` draws it in SSR — ShellView starts the mailbox and the streaming connection and cannot be drawn there — cost: none.
- Task 10: Ruling: the font lists start with only "Varsayılan" and fill when `fc-list` answers on a blocking thread (`SettingsViewModel::set_fonts`, new) — fontconfig's first run can take seconds and the shell builds the view model at sign-in — cost: one more core method.
- Task 10: Ruling: `SettingsState.error_message` (new, with `show_error`/`dismiss_error`) carries a failed restart into the page's error bar; the save error stays the saver's own model — cost: none.
- Task 10: Ruling: the page's password store comes from `session::credentials(args)` (memory for the demo, the keyring otherwise), the same choice the sign-in page makes — cost: none.
- Task 10: Ruling: an expander's inner card with a title is a row (title, description, control); one without a title is its control across the row (`srow1`); richer cards (`extra.rs`) are filled in Tasks 11–14 — cost: none.
- Task 11: Ruling: `EditorHost` is a struct holding the message (`Option<Shared<ComposeViewModel>>`) rather than an `on_picture` event handler — what to do with a picture is decided by whose text it is, and a struct can be tested without a Dioxus runtime (`a_signature_picture_stays_in_the_text`) — cost: none.
- Task 11: Ruling: the signature saves on every change the frame reports (its text is asked, compared with the last saved, then `save_signature`), not on C#'s 1.5 s timer and focus loss — leaving the page removes the frame, so a last save on the way out could not read it; the preference saver already batches the disk writes — cost: one frame round trip per change.
- Task 11: Ruling: `editor_probe` changed by one argument (`document()` takes the placeholder, shown with `body:empty::before`); its five checks pass — the plan said "unchanged" — cost: none.
- Task 11: Ruling: the About card shows the "mail" icon where C# shows the app's 64 px picture; the app has no picture of its own until packaging (Aşama 8) — cost: a plainer card until then.
- Task 12: Ruling: "Yalnızca bu zaman aralığında" and "Kuruluş dışındaki kişilere" are open while their switch is on, and a click also opens them to look first (WinUI's one-way `IsExpanded` binding gives way to a click the same way) — cost: a click on an open card whose switch is on does nothing.
- Task 12: Ruling: the texts are written to the form on every key (`edit`), as C#'s `UpdateSourceTrigger=PropertyChanged`; the "Açık" status line under the switch is left out while the server's state is unknown (empty description) — cost: none.
- Task 13: Ruling: no `settings/appearance.rs` — every Appearance card is a switch or a list the shared controls draw, and the color set's panel is Task 14's `color_set.rs` — cost: none.
- Task 13: Ruling: the samples' sizes follow C#'s `Ui.UiPreviewSize`/`ReadingPreviewSize`/`ComposePreviewSize` in CSS pixels (14 px × scale, 10.5 pt × zoom, the size in points), not multiplied by `--ui-scale`; the reading sample's default font is the messages' fallback stack — cost: none.
- Task 13: Ruling: of `FontSettingsTests`, two had no Rust counterpart and were added (`reading_override_forces_font_on_all_elements_and_defaults_change_nothing`, `new_messages_are_wrapped_in_the_compose_font`); both passed at once, the behaviour being there since Aşama 2–3 — cost: none.
- Task 14: Ruling: the picker's prop is `color_key` (Dioxus reserves `key`); its pending color lives in `PickerState`, whose applied color moves on with each commit, so going back to the opening color after a change is a change — C# compares with the opening color only before the first change, the same — cost: none.
- Task 14: Ruling: a hex with a fully opaque alpha (`#RRGGBBFF`) is stored as `#RRGGBB`; the opacity slider writes `#RRGGBB` at 100 % — the shared nine keys never get an alpha, and a set file stays the same when nothing transparent was chosen — cost: none.
- Task 14: Ruling: a control in an expander's header (the set list, the auto replies' switches) is wrapped so its clicks and keys do not open or close the card; before, Space on such a switch also toggled its card — cost: none.
- Task 14: Ruling: no high-contrast note above the colors (C# `Settings_ColorSetHighContrast`): the Linux desktop's high contrast is not read; "Yüksek karşıtlık" is a set of its own — cost: none.
- Task 15: Ruling: `settings_probe` runs with `POSTACI_HOME` set to a folder of its own under the temporary directory (removed at the end), so the demo's settings and color sets of the user stay untouched — cost: none.
- Task 15: Ruling: the probe waits for an element and clicks it in a separate step, so a lost answer from the page never clicks twice (a second click closed the expander the first opened); `contacts_probe`'s "Toplantı ayarla" check counts an open event dialog as the click done, for the same reason (it failed once with "asked false, invited true") — cost: none.
- Task 15: Ruling: the previews were looked at as PNGs made by headless Chrome with a throwaway profile and its background networking off — the headless KWin has no screen capture protocol, and capturing through the session's KWin could take the user's real screen — cost: Blink draws the previews, not WebKitGTK; the window probes cover WebKitGTK.
- Task 15: Ruling: the shortcut list says "veya" between alternatives (`Common_Or`, as C#); the Linux string `Settings_LinuxShortcutOr` ("ya da") the plan added was never needed and is removed — cost: none.
- Task 15: Ruling: the preview takes `POSTACI_SET` (a built-in set's name) to draw a page in that set; used for the "Yüksek karşıtlık" look — cost: none.
- Review fix: Ruling: the signature editor opens `SettingsViewModel::signature_html()` (the HTML signature, else the old plain one as HTML), as C# `SignatureHtml`; before, an old plain signature showed an empty editor and went with the first edit — cost: none.
- Review fix: Ruling: a compose window answers close_all only after its automatic draft is removed (`close_for_all`); a restart left a stray draft when it exited first — cost: a restart waits for the delete.
- Review fix: Ruling: signing out opens the sign-in page with `LoginViewModel::after_sign_out` (C# `ShowLogin(autoConnect: false)`); a keyring that would not let go of the password signed straight back in — cost: none.
- Review fix: Ruling (deviates from C#): auto replies typed while the first load runs, or after it failed and before Kaydet loads again, are kept and sent as typed; C# replaced them with the server's — cost: an untouched form still takes the server's settings, so "Kaydet" on it sends what the server has.
- Review fix: Ruling: the restart bars compare with the preferences the app started with (`started_with(Startup.preferences)`), so a pending change survives signing out and in — cost: none.
- Review fix: Ruling, deferred: "Parola silindi" shows even if the keyring refuses the delete (`CredentialStore::remove_password` returns nothing, as C#); signing out while a compose window is sending closes it with its send unfinished; meeting hosts save on blur only (C# LostFocus), so a change left by a page shortcut without blur may be lost on WebKitGTK — all to look at in Aşama 7 with the real desktop.
- Aşama 7 Task 3–4: Ruling: Task 4 (reminder timing) came before Task 3, since the reminder's text says how long until the start — cost: none.
- Aşama 7 Task 3: Ruling: `text::shorten` counts characters (Rust `char`), not C#'s UTF-16 units, and keeps grapheme clusters whole; the C# emoji test is the same case with 👋🏽 (hand and skin tone); the "half of an emoji" line has no Rust form (a `String` is always valid UTF-8) — cost: none.
- Aşama 7 Task 3: Ruling: a reminder's notice is "critical" (stays on screen) and not `resident`; the app closes it itself after a button — cost: none; the plan's `resident` field was dropped.
- Aşama 7 Task 9: Ruling: the demo's reminder is the existing "Hızlı görüşme" (it starts 10–25 minutes after the demo opens, on Jitsi), as in C#; no "Haftalık durum" meeting was added. Reminders come from every timed event with a reminder (C# gives all timed events 15 minutes) — cost: none.
- Aşama 7 Task 10: Ruling: `window::bring_to_front` shows, unminimizes and focuses the window, but does not hand the activation token to GTK yet: `gtk_window_set_startup_id` needs the `gtk` crate as a direct dependency (it is in Cargo.lock through tao; adding it is the user's call). Until then a Wayland desktop may only mark the window as wanting attention — cost: a click on a notification may not raise the window on Wayland.
- Aşama 7 Task 10: Ruling: the window probes run under `dbus-run-session` (a private session bus), so the demo's notifications never reach the user's desktop; their output goes to a file, not a pipe (services the private bus starts keep a pipe open) — cost: none.
- Aşama 7 Task 12: Ruling: a failure to turn starting at login on or off shows as `Settings_StartupChangeFailed` (C#'s own text) in the page's bar, not `Settings_SaveFailed` as the plan said; the state is read again on failure and each time the settings page opens — cost: none.
- Aşama 7 Task 13: Ruling: the colored tray icon is the app icon (C# `Postaci.ico`, `Postaci-unread.ico`), as C#'s colored mode; `Tray-*.ico` are C#'s monochrome icons, which Linux replaces by the theme's `mail-unread` / `mail-unread-new` (Breeze's status icons; the panel colors them). `tools/tray-icons.py` stores the sizes as raw ARGB32, so no image decoder is needed — cost: none; the plan named `Tray-light.ico` and PNG files.
- Aşama 7 Task 13: Ruling: signed out, the tray menu's "Yeni posta" and "Yeni postaları denetle" are shown greyed out, not left out (C# `Enabled: shell is not null`); "Yeni posta" brings the window to the front first, as in C# — cost: none.
- Aşama 7 Task 13: Ruling: a start for the tray opens the window hidden and shows it when signing in fails, when the tray refuses the icon or when there is no tray (then minimized, 300 ms after it shows: a Wayland window cannot be minimized before it is mapped) — cost: none.
- Aşama 7 Task 13: Ruling: the "still running" notice is shown whatever the notification preferences and opens the window when clicked, as C# `ShowInfo` ("open-app"); closing the window when it quits takes the tray icon away, also while compose windows keep the program running — cost: none.
- Aşama 7 Task 14: Ruling: the printout's frame prints itself (`contentWindow.print()`, the frame's sandbox `allow-same-origin allow-modals`, still no script), not wry's `print()` as the plan said: wry prints the page, where the frame would be cut to its box; WebKitGTK prints a frame that asks alone. The printout is always light, as C# turns "Açık arka plan" on to print, and keeps the reading font and zoom — cost: none.
- Aşama 7 Task 15: Ruling: the main window is always made hidden (`window::main_window`) and the app shows it once its page is drawn. Dioxus applies a visible window's changes on the next animation frame, which WebKit never gives a hidden window, so a window closed to the tray held up every task of the app (the tray's click among them); a window made hidden gets its changes at once — cost: the window appears when its first page is drawn, not blank before it.
- Aşama 7 Task 15: Ruling: the demo's quick sync reminds 30 minutes before its start (10–25 minutes away), so its reminder is due at the first check whenever the demo opens, as the design says; `--demo-incoming` no longer turns the notifications off (the design gives it for trying them); the demo's reminder actions name the items they updated, as Exchange — cost: none.
- Aşama 7 Task 15: Ruling: `desktop_probe` checks "Kapat" and a click on the reminder (it opens the calendar) but not "Hazırlan": the demo has one meeting reminder ahead and a button closes its notice for good; "Hazırlan" goes the way "Takvimde göster" does, which `calendar_probe` checks — cost: "Hazırlan" is tried by hand.
- Aşama 7 Task 16: Ruling: a reminder's "Ertele" snoozes by the default choice (until 5 minutes before the start, or for 5 minutes once it has started); notification servers show buttons, not C#'s list — cost: another snooze time takes opening the calendar.
- Aşama 7 Task 16: Ruling: a reminder's buttons go Katıl, Ertele, Kapat, Hazırlan: GNOME shows three buttons at most, and Hazırlan is the one the window also offers — cost: on GNOME a meeting with an address has no Hazırlan button.
- Aşama 7 Task 16: Ruling: `NotificationService.TryTakeLaunch*` are not carried over: a notification on Linux dies with the process that sent it, so no click starts a closed app; `The_demo_shows_no_Windows_notifications` and `Startup_turned_off_in_Windows_cannot_be_turned_on_here` are "değişti" in `core-eslesme.md`, for the same kind of reason — cost: none.
- Aşama 7 Task 16: Ruling: the colored tray icon's pixels come from the Windows app icon, not from a palette key: the tray draws them, outside the page and its color sets; the monochrome mode follows the panel's colors — cost: none.
- Aşama 7 review fix: Ruling: closing the main window for good (not to the tray) lets go of the app's bus name and the tray icon, so with compose windows still open a later start opens a window of its own instead of waking the closed one — cost: for that while two processes can run.
- Aşama 7 review fix: Ruling, deferred: the notification signals are taken from any sender on the session bus, not only from the owner of `org.freedesktop.Notifications`; a forged "Sil" needs a hostile process of the same user, which could reach the mailbox anyway — cost: none now; filtering on the owner's unique name goes with Aşama 8's D-Bus work.
- Aşama 7 review fix: Ruling, deferred: when a restart cannot start the new process, the app goes on without its bus name (released first), so a later start runs a second Postacı; taking the name back needs the instance thread restarted — cost: only after a failed restart, which the settings page already reports.
- Aşama 7 after review: Ruling: the user approved `gtk = "0.18"` (tao's own, already in Cargo.lock), and `window::bring_to_front` now hands the activation token to GTK (`set_startup_id`, xdg-activation on Wayland); this replaces the Task 10 ruling above — cost: none.
