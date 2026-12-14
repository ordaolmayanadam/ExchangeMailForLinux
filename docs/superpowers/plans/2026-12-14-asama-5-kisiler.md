# Aşama 5: Kişiler — uygulama planı

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Kişiler sayfası, kişi diyaloğu ve kişi kartı Windows'taki gibi çalışsın: kendi kişilerini görmek, aramak, eklemek, düzenlemek, silip geri almak; rehberde aramak ve rehberden eklemek; bir adın arkasındaki kişiyi kartta görmek ve oradan e-posta, dosya ya da toplantı göndermek.

**Architecture:** Önceki aşamaların üç katmanı aynen. EWS işlemleri hazır (`find_contacts`, `search_directory`, `create_contact`, `update_contact`, `get_directory_person`, `get_automatic_reply`, `expand_distribution_list`, `get_availability`, `move_items_to`); yeni EWS kodu yazılmaz. Kurallar yeni `postaci-core::contacts` modülünde: saf metin ve liste kuralları (`text`, `item`, `form`), kişi kartı (`card::PersonCardViewModel`) ve sayfa (`view_model::ContactsViewModel`). Demo sunucusu kişileri ve kişi yazmalarını yanıtlar. `postaci-app` kartı kabuk düzeyinde (ve yazma penceresinde kendi düzeyinde) tek bir süzülen katman olarak, sayfayı ve diyaloğu HTML öğeleriyle çizer.

**Tech Stack:** Rust stable, edition 2024, Dioxus 0.7.10 desktop (WebKitGTK), tokio, chrono, rfd (var). Yeni crate yok.

**Spec:** [`docs/superpowers/specs/2026-12-14-asama-5-kisiler-design.md`](../specs/2026-12-14-asama-5-kisiler-design.md) (onaylı tasarım) ve üst belge [`2026-12-10-postaci-linux-design.md`](../specs/2026-12-10-postaci-linux-design.md) 7.3, 7.6. Önceki plan: [`2026-12-14-asama-4b-takvim-yazma.md`](2026-12-14-asama-4b-takvim-yazma.md).

## Kapsam

**Bu aşamada:** tasarımın "Kapsam" bölümünün tamamı. Tasarımdaki "karar: tasarımcının" satırları (Toplantı ayarla başarısızsa diyaloğun açık kalması) ve demoda kişi yazmalarının çalışması (C# demosunda yoktu) bağlayıcıdır.

**Sonraki aşamalara kalanlar:** bildirimler ve anımsatıcılar (Aşama 7). Tasarımın "Kapsam dışı" maddeleri yazılmaz.

## Global Constraints

- **Kaynak:** davranışın doğruluk kaynağı `D:\dev\code\ExchangeMail`, `deneme/duzen`, `96d1e71` (`git -C D:/dev/code/ExchangeMail show 96d1e71:<yol>`): `src/ExchangeMail.ViewModels/{ContactsViewModel.cs,PersonCardViewModel.cs}` (`ContactText` aynı dosyada), `src/ExchangeMail.App/Controls/PersonCard.cs`, `src/ExchangeMail.App/Views/{ContactsPage.xaml,ContactsPage.xaml.cs,ContactDialog.xaml,ContactDialog.xaml.cs,MailPage.xaml.cs (ShowPersonCard, FillAddresses),ShellPage.xaml.cs (SendFileToAsync, ScheduleWithAsync)}`, `src/ExchangeMail.Demo/{DemoMailbox.cs,DemoEwsHandler.cs}` (kişiler), `tests/ExchangeMail.Core.Tests/{ContactsListTests,ContactsPersonTests,ContactActionsTests,PersonCardTests,PersonAndForwardTests,DeleteUndoTests,CalendarContactsTests}.cs`. Tasarımla çelişirse kaynak kazanır, tasarımdaki "karar: tasarımcının" satırları hariç.
- **Dal:** `asama-5`, `asama-4b`'nin (PR #9) üstünde, tasarım işlemesinden açıldı. PR #9 birleşince `git rebase --onto main asama-4b asama-5`.
- **Katman kuralı:** `postaci-core`'da `dioxus`, `rfd`, `keyring`, `ashpd` olmaz. Arayüzde kural olmaz: harf, ikinci satır, gruplama, bugünkü durum metni ve rengi, denetim, ad bölme çekirdekte.
- **Metinler:** bütün arayüz metinleri resx anahtarlarından (`Contacts_*`, `Person_*`, `Common_*`, `Mail_UndoDeleted`, `Mail_Undo`, `Mail_MoreRecipients`, `Compose_AttachFailed`, `Nav_Contacts`; hepsi `strings/generated.rs`'te). Eksik anahtar çıkarsa C# resx'ten `generated.rs`'e eklenir. Testler Türkçe metinle doğrular.
- **Ölçüler:** kart 440 px, kart fotoğrafı 56 px, karttaki ad avatarı 20 px; liste 400 px (320–900); liste avatarı 32 px; ayrıntı fotoğrafı 72 px; ayrıntı kartı en çok 640 px içerik (688 px sütun); gömülü kart parçaları arası 16 px; kişi diyaloğu 460 px, önizleme 48 px. Rehber araması: 400 ms bekleme, en az 3 harf, 100'de `Contacts_First100`. Kişilerim sayfa boyutu 100. Yönetici zinciri en çok 10 basamak. Kopyala onayı 2 s.
- **Palet:** her renk `var(--anahtar)`; durum hapı 4a'nın `att-pill`/`attendance_class` sınıflarını, avatar renkleri mevcut avatar renklerini kullanır. `lib.rs`'teki renk testi `app.css`'i tarar.
- **Saat:** bugünkü durum oturum saatiyle (`session.clock.now()`); testler sabit +03:00 saatle.
- **Ağ ve günlük:** Exchange dışında istek yok; fotoğraflar yalnız `DirectoryPhotos`. Günlüğe yalnız işlem adı, HTTP durumu, süre ve hata türü (`diagnostics::log`, `error_text::kind`); ad, adres, telefon, yanıt metni yazılmaz.
- **Gerçek hesap:** yalnız Task 11'de, kullanıcının kendi girdiği parolayla. Yazma yalnız denetim için oluşturulan kişilerle; her deneme kişisi sonunda silinir.
- **Testler:** ağa çıkmaz (`FakeEwsServer` ya da `DemoTransport`). Demo posta kutusunu kullanan testler `postaci-demo`'dadır.
- **Derleme:** WSL'de ve CI'da `cargo test --workspace --all-targets` ve `cargo clippy --workspace --all-targets -- -D warnings` geçer. Çekirdek ve demo testleri Windows'ta da geçer.
- **Kayıt mesajları:** Türkçe, sonunda `Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>`.
- **C# → Rust kuralları:** Aşama 2 planındakiler aynen. Ek: C#'taki `ComposeRequested`, `SendFileRequested`, `ScheduleRequested`, `EditRequested` olayları çağıranın yaptığı işlere döner (çekirdek `Option<MailboxAddress>`/`ComposeViewModel` verir); `ObservableCollection` + `Groups` yerine durumda `Vec<ContactItem>` ve hesaplanan `groups()`.

## Review Focus

1. **Rehberde hızlı yazıp silmek:** "Emm" yazıp 400 ms dolmadan silmek, eski aramanın sonucunu boş listenin üstüne yazmamalı; boş kutuda liste ve sayı satırı boş kalmalı. → Task 3, `a_search_typed_away_leaves_the_list_empty`.
2. **Kişi silinip geri alındıktan sonra rehbere geçilmiş olması:** geri al kişiyi Kişiler klasörüne taşımalı, rehber listesini değiştirmemeli. → Task 3, `undo_in_the_directory_brings_the_contact_back_without_touching_the_list`.
3. **Yalnız görünen adı olan kişiyi düzenlemek:** ad ve soyad boş, görünen ad "Ayşe Nur Kaya" → diyalog Ad "Ayşe", Soyad "Nur Kaya" ile açılmalı; kaydetmek adı kaybetmemeli. → Task 4, `a_contact_with_only_a_display_name_is_split_at_the_first_space`.
4. **Gece yarısına uzanan ya da başka günden gelen meşguliyet:** dünden süren ve bugün 10:00'da biten blok "Şu an meşgul · 10:00 sonrası müsait" demeli; yarın başlayan blok bugünü etkilememeli. → Task 2, `today_ignores_what_is_not_today`.
5. **Kartın açıkken başka bir ada tıklanması (zincirdeki yönetici):** önceki kişinin geç gelen zinciri ya da durumu yeni kişinin kartına yazılmamalı. → Task 2, `a_newer_card_is_not_overwritten_by_an_older_one`.

---

### Task 1: Kişi metinleri, satırlar ve harf grupları

**Files:**
- Create: `crates/postaci-core/src/contacts/{mod.rs,text.rs,item.rs}`
- Modify: `crates/postaci-core/src/lib.rs` (`pub mod contacts;`), `crates/postaci-core/src/format/culture.rs`
- Kaynak: `ContactText`, `ContactItemViewModel`, `ContactsViewModel.Place`/`GroupKey`, `ContactsListTests.Your_contacts_go_under_their_first_letters`

**Interfaces:**
- Consumes: `postaci_ews::model::{ContactInfo, MailboxAddress}`, `format::recipients::parse`, `format::culture::culture`.
- Produces:
  - `format::culture::compare_text(a: &str, b: &str) -> std::cmp::Ordering` — kültürün sırası, büyük/küçük harf ayırmadan; Türkçede A B C Ç D E F G Ğ H I İ J K L M N O Ö P R S Ş T U Ü V Y Z; harf olmayan karakter harflerden önce.
  - `contacts::text::organization(first: Option<&str>, second: Option<&str>) -> String` ("a · b", boşlar atlanır, kırpılır).
  - `contacts::text::preview(given: &str, surname: &str, email: &str) -> (String, String)` (ad, renk anahtarı: tek geçerli adres ya da ad).
  - `contacts::text::phone_uri(number: &str) -> Option<String>` ("tel:" + rakamlar, baştaki "+" korunur; rakam yoksa None).
  - `contacts::item::ContactItem { pub contact: ContactInfo }` ve yöntemleri: `display_name() -> String` (ad, yoksa adres, yoksa `Contacts_Unnamed`), `letter() -> String` (ilk harf kültürün büyük harfiyle, harf değilse "#"), `second_line() -> String` (dağıtım listesinde `Contacts_DistributionList`; rehber kaydında unvan + departman (yoksa şirket), kişide unvan + şirket; ikisi de yoksa adres), `organization() -> String` (departman · şirket), `email() -> Option<&str>`, `has_email()`, `is_group()`, `is_directory_entry()`, `avatar_key() -> String` (adres, yoksa ad), `photo_address() -> Option<String>` (adresli ve grup değilse), `mailbox() -> Option<MailboxAddress>`, `accessible_name() -> String` (ad ve ikinci satır, `AccessibleText.Join` karşılığı), `business_phone_uri()`, `mobile_phone_uri()`.
  - `contacts::item::ContactGroup { pub key: String, pub items: Vec<usize> }` (`items`: listedeki sıra numaraları) ve `has_key()`.
  - `contacts::item::groups(items: &[ContactItem], by_letter: bool) -> Vec<ContactGroup>` — harfli: gruplar `compare_text` sırasıyla, grup içi listenin sırasıyla; harfsiz: anahtarı "" olan tek grup (liste boşsa grup yok).

- [ ] **Step 1: Testleri yaz** (`item.rs`, `text.rs`, `culture.rs`):
  - `your_contacts_go_under_their_first_letters`: ["Ayşe Kaya", "Can Demir", "cem Ak", "Elif Şahin", "3M Destek"] harfli → anahtarlar `["#", "A", "C", "E"]`; "C" grubu `["Can Demir", "cem Ak"]`; hepsi `has_key()`. "Ayşe Kaya" çıkarılınca "A" yok; liste boşalınca grup yok.
  - `search_results_have_one_group_without_a_letter`: harfsiz → tek grup, `key == ""`.
  - `turkish_letters_sort_in_alphabet_order`: Türkçede "Çağrı" "Can" ile "Deniz" arasında, "İlker" "Irmak" ile "Jale" arasında, "Şule" "Selin" ile "Tuna" arasında; "ilker"in harfi "İ".
  - `the_second_line_says_who_the_person_is`: kişi (unvan "Muhasebe Uzmanı", şirket "Kuzey") → "Muhasebe Uzmanı · Kuzey"; rehber (unvan, departman "Finans", şirket) → "… · Finans"; hiçbiri yok → adres; dağıtım listesi → "Dağıtım listesi" (`Contacts_DistributionList`'in Türkçesi).
  - `a_contact_without_a_name_shows_its_address_or_unnamed`.
  - `the_preview_takes_initials_from_the_name_and_color_from_the_address`: ("Ayşe", " Kaya ", "ayse@x.com") → ("Ayşe Kaya", "ayse@x.com"); geçersiz adres → anahtar ad.
  - `a_phone_link_keeps_the_digits_and_a_leading_plus`: "+90 (212) 555 01 02" → "tel:+902125550102"; "dahili" → None.
- [ ] **Step 2: Çalıştır, düştüğünü gör.** `cargo test -q -p postaci-core contacts` → derleme hatası (modül yok).
- [ ] **Step 3: Uygula** (yukarıdaki imzalar).
- [ ] **Step 4: Çalıştır.** `cargo test -q -p postaci-core` → hepsi geçer.
- [ ] **Step 5: Kaydet.** "postaci-core: kişi satırları ve harf grupları"

### Task 2: Kişi kartı görünüm modeli

**Files:**
- Create: `crates/postaci-core/src/contacts/card.rs`
- Kaynak: `PersonCardViewModel.cs`, `PersonCardTests.cs`, `PersonAndForwardTests.cs` (kart satırları)

**Interfaces:**
- Consumes: `MailSession` (`client`, `clock`, `account.email`), `calendar::format::AttendanceKind`, `message_html::html_to_plain_text`, `format::mail_format::{date_time, time_of_day}`, `contacts::text::organization`, `postaci_ews::model::{DirectoryPerson, AutomaticReply, DistributionListMembers, BusyInterval, FreeBusyStatus}`.
- Produces:
  - `pub const MAX_MANAGER_LEVELS: usize = 10`.
  - `pub fn today_status_text(busy: &[BusyInterval], now: DateTime<FixedOffset>, day_end: DateTime<FixedOffset>) -> String` ve `pub fn today_status_kind(busy: &[BusyInterval], now: DateTime<FixedOffset>) -> AttendanceKind` (C#'taki kurallar aynen; Belirsiz meşgul, `WorkingElsewhere` müsait).
  - `pub struct PersonCardState { pub address: Option<MailboxAddress>, pub person: Option<DirectoryPerson>, pub managers: Vec<DirectoryPerson>, pub today: Option<(AttendanceKind, String)>, pub automatic_reply: Option<AutomaticReply>, pub members: Option<DistributionListMembers>, pub is_loading: bool, pub is_loading_managers: bool, pub is_loading_today: bool, pub is_loading_members: bool, pub error_message: Option<String> }` ve yöntemleri `is_in_directory()`, `title()`, `organization()`, `automatic_reply_title()` (`Person_AutomaticReplyUntil` "{g}" ya da `Person_AutomaticReply`), `automatic_reply_text()`, `shows_not_in_directory()` (yüklendi, hata yok, kayıt yok), `more_members() -> Option<String>` (`Person_MoreMembers`, `total_count` > gösterilen).
  - `pub struct PersonCardViewModel` (`Clone`, `Arc` içli): `new(session: Arc<MailSession>) -> Self`, `state() -> &Model<PersonCardState>`, `async load(&self, address: MailboxAddress)` — en yeni yükleme kazanır (nesil sayacı); kayıt adresle (adres boşsa adla) okunur; dağıtım listesinde yalnız üyeler; kişide zincir, bugün ve otomatik yanıt aynı anda (`tokio::join!`); zincir bütün olarak yazılır; bugün/yanıt/üye hataları kartı bozmaz (günlüğe tür), kayıt okuma hatası `Person_LoadFailed`.

- [ ] **Step 1: Testleri yaz** (`card.rs`, `FakeEwsServer` ile; C# testlerinin XML'leri `PersonCardTests.cs`/`PersonAndForwardTests.cs`'ten):
  - `directory_lookup_asks_for_all_properties_by_exact_address`, `external_addresses_have_no_directory_entry` (`shows_not_in_directory()`, yalnız `ResolveNames` gider), `card_walks_the_manager_chain_to_the_top` (en üst önce), `card_stops_when_the_directory_loops`.
  - `a_group_card_shows_its_members_instead_of_a_day_or_an_organization`: işlemler `["ResolveNames", "ExpandDL"]`, 3 üye.
  - `a_person_card_shows_the_automatic_reply`: metin "5 Aralık'a kadar izindeyim.", üyeler yok.
  - `today_reads_as_busy_away_or_free_with_the_time_that_matters`, `today_is_colored_by_what_the_person_is_doing_now`: C# beklentileri aynen ("Şu an meşgul · 15:30 sonrası müsait", "Bugün ofis dışında", "Şu an müsait · sıradaki toplantı 16:00", "Gün sonuna kadar müsait", "Gün sonuna kadar meşgul"; renkler Accepted/Declined/Tentative/NoResponse/Accepted).
  - `today_ignores_what_is_not_today` (Review Focus 4): dün 22:00 – bugün 10:00 bloğu, şimdi 09:00 → "Şu an meşgul · 10:00 sonrası müsait"; yarın 09:00 bloğu, şimdi bugün 11:00 → "Gün sonuna kadar müsait".
  - `a_newer_card_is_not_overwritten_by_an_older_one` (Review Focus 5): ilk kişinin zinciri geç yanıtlanırken ikinci `load` → durumda ikinci kişi ve onun zinciri.
- [ ] **Step 2: Çalıştır, düştüğünü gör.** `cargo test -q -p postaci-core contacts::card` → derleme hatası.
- [ ] **Step 3: Uygula.**
- [ ] **Step 4: Çalıştır.** `cargo test -q -p postaci-core` → geçer.
- [ ] **Step 5: Kaydet.** "postaci-core: kişi kartı"

### Task 3: Kişiler sayfası görünüm modeli

**Files:**
- Create: `crates/postaci-core/src/contacts/view_model.rs`
- Kaynak: `ContactsViewModel.cs`, `ContactsListTests.cs`, `ContactsPersonTests.cs`, `ContactActionsTests.cs`, `CalendarContactsTests.The_directory_tab_does_not_keep_the_contact_count`, `DeleteUndoTests.Deleting_a_contact_asks_nothing_and_undo_brings_it_back_selected`

**Interfaces:**
- Consumes: Task 1 (`ContactItem`, `groups`), `mail::undo::{UndoOffer, UNDO_LASTS}`, `MailSession`, `postaci_ews::model::{NewContact, MailboxAddress}`.
- Produces:
  - `pub const PAGE_SIZE: i32 = 100`, `pub const TYPING_PAUSE: Duration = 400 ms`, `pub const MIN_TYPED_LETTERS: usize = 3`.
  - `pub enum ContactSource { Mine, Directory }`.
  - `pub struct ContactsState { pub source: ContactSource, pub search_text: String, pub contacts: Vec<ContactItem>, pub by_letter: bool, pub selected: Option<usize>, pub has_more: bool, pub is_loading: bool, pub error_message: Option<String>, pub status_text: String, pub undo: Option<UndoOffer> }` ve yöntemleri `groups()`, `selected_item()`, `is_directory()`, `is_empty()` (boş ve yüklenmiyor), `empty_text()`, `search_placeholder()`, `can_send_mail()` (seçili ve adresli), `can_delete()`/`can_edit()` (seçili ve rehber kaydı değil), `can_add_to_contacts()` (rehber kaydı ve adresli).
  - `pub struct ContactsViewModel` (`Clone`, `Arc` içli): `new(session: Arc<MailSession>)`, `state()`, `session()`, `async initialize()` (bir kez), `async set_source(ContactSource)` (seçimi kaldırır, yükler), `set_search_text(&self, text: &str)` (rehberde 400 ms sonra, ≥3 harfle ya da boşsa listeyi boşaltarak; Kişilerimde yalnız yazar), `async search()` (Enter: bekleyeni iptal edip hemen), `async load_more()`, `select(Option<usize>)`, `async show_person(&self, person: &MailboxAddress)`, `selected_mailbox() -> Option<MailboxAddress>` (E-posta, Dosya gönder, Toplantı için), `async delete()`, `async undo()`, `dismiss_undo()`, `async add_to_contacts()`, `async create(&self, contact: NewContact) -> bool`, `async update(&self, index: usize, changes: NewContact) -> bool`, `dismiss_error()`. Yüklemeler ve aramalar nesil sayacıyla: eski yanıt yenisinin üstüne yazmaz.

- [ ] **Step 1: Testleri yaz** (`FakeEwsServer`; zaman beklemeli olanlar `#[tokio::test(start_paused = true)]`):
  - `the_directory_is_searched_as_you_type_from_three_letters`, `your_own_contacts_are_not_searched_as_you_type` (C# beklentileri aynen: "Em" aramaz, "Emma" arar, tek başlıksız grup; boşaltınca `status_text == ""`).
  - `a_search_typed_away_leaves_the_list_empty` (Review Focus 1).
  - `someone_in_the_list_is_selected_there` (sunucuya istek yok), `someone_else_is_looked_up_in_the_directory` (`is_directory()`, arama kutusu adres, seçili adres, tek `ResolveNames`).
  - `the_actions_ask_for_the_selected_person`, `a_contact_without_an_address_has_no_actions`.
  - `the_directory_tab_does_not_keep_the_contact_count`.
  - `more_contacts_load_under_the_first_page` (ilk sayfa `is_last_page=false` → `has_more`; `load_more` ikinci sayfayı ekler, seçim korunur).
  - `deleting_a_contact_asks_nothing_and_undo_brings_it_back_selected` (C# beklentisi: `MoveItem` deleteditems, geri al `MoveItem` contacts, yeniden yükleme, seçili).
  - `undo_in_the_directory_brings_the_contact_back_without_touching_the_list` (Review Focus 2).
  - `adding_a_directory_entry_copies_it_into_your_contacts` (`CreateItem` gövdesinde ad/soyad ilk boşluktan bölünmüş, `status_text` "{ad} kişilerinize eklendi." türü `Contacts_AddedFormat`; liste yeniden yüklenmez).
  - `an_update_keeps_the_contact_selected` (`Contacts_Updated`), `a_failed_save_says_why` (`Contacts_SaveFailed` "{hata}").
- [ ] **Step 2: Çalıştır, düştüğünü gör.** `cargo test -q -p postaci-core contacts::view_model` → derleme hatası.
- [ ] **Step 3: Uygula.**
- [ ] **Step 4: Çalıştır.** `cargo test -q -p postaci-core` → geçer.
- [ ] **Step 5: Kaydet.** "postaci-core: kişiler sayfası"

### Task 4: Kişi formu ve kişiye yeni ileti

**Files:**
- Create: `crates/postaci-core/src/contacts/form.rs`
- Modify: `crates/postaci-core/src/mail/main.rs`
- Kaynak: `ContactDialog.xaml.cs`, `ShellPage.SendFileToAsync`, `MainViewModel.NewMailTo`, `ContactActionsTests.A_new_message_to_a_person_with_files`

**Interfaces:**
- Consumes: Task 1 (`preview`), `format::recipients::parse`, `compose::recipients::format_recipient`, `ComposeViewModel::{set_to, add_attachment}`.
- Produces:
  - `pub struct ContactForm { pub editing: bool, pub given_name, surname, email, company, job_title, department, business_phone, mobile_phone: String, pub error: Option<String> }`; `ContactForm::new() -> Self`; `ContactForm::edit(existing: &ContactInfo) -> Self` (ad ve soyad boşsa görünen ad ilk boşluktan bölünür); `title() -> String` (`Contacts_New` / `Contacts_Edit`); `preview() -> (String, String)`; `can_save() -> bool` (ad ya da soyad dolu); `name_typed(&mut self)` (ad girilince `Contacts_NameRequired` uyarısını kaldırır); `build(&mut self) -> Option<NewContact>` (denetim: `Contacts_NameRequired`, `Common_InvalidEmail`; hata `error`'a).
  - `MainViewModel::new_mail_to(&self, person: &MailboxAddress, files: Vec<(String, Vec<u8>)>) -> ComposeViewModel` (Kime `format_recipient(person) + "; "`, dosyalar ek, `request_compose`'tan geçer).
  - `MainViewModel::show_error(&self, text: String)` (posta sayfasının hata şeridi; yoksa eklenir).

- [ ] **Step 1: Testleri yaz:** `a_contact_with_only_a_display_name_is_split_at_the_first_space` (Review Focus 3), `save_waits_for_a_first_or_last_name`, `a_mistyped_address_is_refused` (`Common_InvalidEmail`), `an_empty_address_is_allowed`, `the_title_says_new_or_edit`; `mail/main.rs`: `a_new_message_to_a_person_with_files` (Kime "elif@sirket.com" içerir, tek ek "teklif.pdf").
- [ ] **Step 2: Çalıştır, düştüğünü gör.**
- [ ] **Step 3: Uygula.**
- [ ] **Step 4: Çalıştır.** `cargo test -q -p postaci-core` → geçer.
- [ ] **Step 5: Kaydet.** "postaci-core: kişi formu ve kişiye ileti"

### Task 5: Demoda kişiler

**Files:**
- Modify: `crates/postaci-demo/src/{mailbox.rs,transport.rs}`
- Create: `crates/postaci-demo/src/contacts_tests.rs` (`lib.rs`'e `#[cfg(test)] mod contacts_tests;`)
- Kaynak: `DemoMailbox.cs` (`Contacts`), `DemoEwsHandler.cs` (`FindItem` contacts, `GetItem`, `MoveItem` contacts/deleteditems, `ContactElement`)

**Interfaces:**
- Consumes: `DemoPerson`, mevcut `ResolveNames`, `ExpandDL`, `GetMailTips`, `GetUserAvailabilityRequest`, fotoğraf yanıtları.
- Produces: `DemoContact { id: String, person: DemoPerson, company: String }`; `DemoMailbox::contacts: Vec<DemoContact>` (kullanıcı dışındaki `people` + "Kemal Aksoy"/"Ethan Reed" ve "Nazlı Erdem"/"Grace Collins", C#'taki unvan, telefon, şirketlerle; ada göre dilin sırasıyla); `deleted_contacts`. Taşıyıcı: `FindItem` (`contacts` klasörü; sorgu ad, adres, şirkette; sayfalı), `GetItem` kişi, `CreateItem` `Contact` (yeni kimlik, ada göre yerine; C# demosunda yok — tasarımın kararı), `UpdateItem` kişi alanları, `MoveItem` kişi → `deleteditems` ve geri `contacts`. Rehber araması (`ResolveNames` tam kayıt) demo çalışanlarını ve kişileri bulur.

- [ ] **Step 1: Testleri yaz** (`contacts_tests.rs`, `ContactsViewModel`/`PersonCardViewModel` demo taşıyıcıyla): `the_contact_list_and_directory_are_filled` (C# `Calendar_week_contact_list_and_directory_are_filled`'ın kişiler yarısı: Kişilerim 10 kişi, harf başlıkları var; rehberde "Emre" sonuç döner), `a_new_contact_is_listed_and_can_be_edited`, `deleting_and_undoing_a_contact_in_the_demo`, `the_demo_card_has_a_chain_a_reply_and_members` (bir çalışanın zinciri ≥3 basamak, izindeki kişinin yanıtı, dağıtım listesinin üyeleri).
- [ ] **Step 2: Çalıştır, düştüğünü gör.** `cargo test -q -p postaci-demo contacts` → kişi listesi boş.
- [ ] **Step 3: Uygula.** `transport.rs`'teki "contacts come with their stage" boş yanıtı ve testteki `find_contacts(...).is_empty()` iddiası kaldırılır.
- [ ] **Step 4: Çalıştır.** `cargo test -q -p postaci-demo` → geçer.
- [ ] **Step 5: Kaydet.** "postaci-demo: kişiler, rehber ve kişi yazmaları"

### Task 6: Kişi kartı bileşeni ve açıldığı yerler

**Files:**
- Create: `crates/postaci-app/src/contacts/{mod.rs,card.rs}`
- Modify: `crates/postaci-app/src/{lib.rs,shell.rs,mail/header.rs,compose/recipient_box.rs,compose/window.rs,calendar/appointment.rs}`, `crates/postaci-app/assets/app.css`
- Kaynak: `PersonCard.cs`, `MailPage.xaml.cs` (`ShowPersonCard`, `FillAddresses`, `OnSenderPictureTapped`), `ComposeView.xaml.cs:275`, `AppointmentDialog.xaml.cs:197`

**Interfaces:**
- Consumes: Task 2 (`PersonCardViewModel`, `PersonCardState`), Task 1 (`phone_uri`, `organization`), `mail::row::Avatar`, `calendar::list::attendance_class`, `mail_format::shown_recipients`.
- Produces:
  - `contacts::card::CardActions { pub mail: EventHandler<MailboxAddress>, pub send_file: EventHandler<MailboxAddress>, pub schedule: EventHandler<MailboxAddress> }` (`Clone`, `PartialEq`).
  - `#[component] PersonCard(card: Shared<PersonCardViewModel>, photos: Option<Shared<DirectoryPhotos>>, actions: Option<CardActions>, #[props(default)] embedded: bool, on_open: EventHandler<MailboxAddress>) -> Element` — gömülüde fotoğraf, ad, iletişim, düğmeler yok ve rehberde olmayan adreste hiçbir şey çizilmez (C#: kuruluş dışında eklenecek bir şey yok); `on_open` zincirdeki, bağlı çalışanlardaki ve üyelerdeki adlar için. Kopyala düğmesi 2 s onay işaretine döner (`Person_AddressCopied`), panoya `document::eval` ile `navigator.clipboard.writeText` (WebKitGTK'de reddedilirse gizli bir metin alanıyla `document.execCommand("copy")`; uygulamada daha önce pano kullanan kod yok, yeni crate eklenmez).
  - `contacts::card::CardRequest { pub address: MailboxAddress, pub anchor_id: String, pub actions: bool }` ve bağlam `CardHost(pub Signal<Option<CardRequest>>)`; `use_card_host() -> Option<CardHost>`; `CardHost::open(&self, address, anchor_id, actions)`.
  - `#[component] CardLayer(session: Shared<MailSession>, photos: Option<Shared<DirectoryPhotos>>, actions: Option<CardActions>) -> Element` — istek varken kartı çapanın altına, sola hizalı, pencereye sığdırarak yerleştirir (JS `getBoundingClientRect`; altta yer yoksa üstte); dışına tıklama ve Esc kapatır, odak çapaya döner; kartta bir ada tıklamak `load` ile yerinde yeni kişi.
- Açıldığı yerler: okuma bölmesinde gönderen adı ve fotoğrafı, Kime/Bilgi'de her ad ayrı düğme-bağlantı ("; " ile; `shown_recipients` kadarı ve "ve {n} kişi daha" açar) — eylemli; yazma penceresinin alıcı etiketleri — `ComposeApp` kendi `CardHost` + `CardLayer`'ını kurar, eylemsiz; etkinlik diyaloğunun katılımcı etiketleri — kabuğun katmanı, eylemsiz. `RecipientBox`'a `on_pill_open: Option<EventHandler<(MailboxAddress, String)>>` (adres, çapa kimliği) eklenir.

- [ ] **Step 1: Testleri yaz** (`lib.rs`, SSR): `person_card::a_loaded_card_shows_its_parts_in_order` (ad, unvan, "departman · şirket", `att-pill`, adres + kopyala, `tel:` bağlantısı, üç düğme, yanıt şeridi, zincir girintili, bağlı çalışanlar — sıra metindeki konumlarla), `person_card::embedded_leaves_out_what_the_page_shows`, `person_card::a_card_without_actions_has_no_buttons`, `person_card::outside_the_directory_says_so`, `person_card::a_list_shows_members_not_a_day`, `reading_pane::each_recipient_is_a_link_and_long_lists_end_in_more` (5'ten fazla alıcıda "ve {n} kişi daha"), `recipient_box::a_pill_opens_the_card_when_asked`.
- [ ] **Step 2: Çalıştır, düştüğünü gör.** `cargo test -q -p postaci-app` (WSL) → derleme hatası.
- [ ] **Step 3: Uygula.** CSS: `.person-card` (440 px), `.pc-*` parçaları, soluk çubuklar mevcut iskelet dolgusuyla, renk yok.
- [ ] **Step 4: Çalıştır.** `cargo test -q -p postaci-app` ve clippy → geçer.
- [ ] **Step 5: Kaydet.** "postaci-app: kişi kartı"

### Task 7: Kartın düğmeleri ve kabuktaki etkinlik diyaloğu

**Files:**
- Modify: `crates/postaci-app/src/{shell.rs,calendar/appointment.rs,calendar/mod.rs,calendar/grid.rs,mail/mod.rs}`
- Kaynak: `ShellPage.SendFileToAsync`, `ShellPage.ScheduleWithAsync`

**Interfaces:**
- Consumes: Task 4 (`new_mail_to`, `show_error`), Task 6 (`CardActions`, `CardLayer`), `compose::window::open`, `AppointmentForm::new(start, attendees)`, `calendar::form::round_up_to_half_hour`.
- Produces:
  - `EditorRequest::New { start: NaiveDateTime, attendees: Option<String> }` (anahtar `new-{start}-{attendees}`); `Editor` bağlamı ve `AppointmentDialog`'un çizimi `CalendarPage`'ten `ShellView`'a taşınır (her sayfada açılır).
  - `ShellView`'da `card_actions(mail, calendar, editor) -> CardActions`: E-posta → `compose::window::open(mail.new_mail_to(p, vec![]))`; Dosya gönder → `rfd` çoklu seçici, okunamayan dosya `mail.show_error(fmt(S::Compose_AttachFailed, …))`, okunan varsa `new_mail_to`; Toplantı → `editor.open(New { start: yarım saate yuvarlanmış şimdi, attendees: Some(format_recipient(p) + "; ") })`. Kart her düğmede kapanır. Kayıt hatası diyaloğun kendi şeridinde (4b'deki gibi, tasarımın kararı).

- [ ] **Step 1: Testleri yaz** (`lib.rs`): `editor::a_meeting_request_opens_with_the_person_invited` (`New { attendees: Some("Elif Kaya <elif@…>; ") }` → katılımcı kutusunda etiket, başlık "Yeni etkinlik"), `shell::the_event_dialog_opens_on_the_mail_page` (posta sayfasındayken `editor.open` → `role="dialog"`).
- [ ] **Step 2: Çalıştır, düştüğünü gör.**
- [ ] **Step 3: Uygula.**
- [ ] **Step 4: Çalıştır.** `cargo test -q -p postaci-app`, clippy; `calendar_probe` 21/21 (taşıma bozmadı).
- [ ] **Step 5: Kaydet.** "postaci-app: karttan e-posta, dosya ve toplantı"

### Task 8: Kişiler sayfası

**Files:**
- Create: `crates/postaci-app/src/contacts/{page.rs,list.rs,detail.rs}`
- Modify: `crates/postaci-app/src/{shell.rs,shortcuts.rs,lib.rs}`, `assets/app.css`
- Kaynak: `ContactsPage.xaml`, `ContactsPage.xaml.cs`

**Interfaces:**
- Consumes: Task 3 (`ContactsViewModel`, `ContactsState`), Task 6 (`PersonCard` gömülü), Task 7 (`CardActions`), `mail::Splitter`, `mail::row::Avatar`, `preferences.contacts_list_pane_width`.
- Produces: `#[component] ContactsPage(contacts: Shared<ContactsViewModel>, photos: Option<Shared<DirectoryPhotos>>, actions: CardActions) -> Element`; `ShellView`'da `ContactsViewModel` `use_hook` ile (sayfa değişince durum kalır), raydaki Kişiler düğmesi etkin, `Command::GoTo(Page::Contacts)` sayfayı açar. Bölmeler `data-pane="list"` ve `"detail"` (F6 sırası). Sayfa kısayolları: Ctrl+N yeni kişi, Ctrl+Z geri al (teklif varken). Liste satırları `role="listbox"`/`option`, harf başlıkları ayrı başlık öğesi (ekran okuyucu satır adını okur). Ayrıntı, seçim değişince gömülü kartın `PersonCardViewModel::load`'unu seçilenin adresiyle çağırır (adressizde kart yok). `mail::undo_bar::UndoBar` bir `Option<UndoOffer>` ve `on_undo: EventHandler<()>` alan genel bileşene dönüşür; posta ve kişiler aynı bileşeni kullanır.

- [ ] **Step 1: Testleri yaz** (`lib.rs`, demo taşıyıcıyla yüklenmiş durumdan SSR): `contacts_page::letters_head_your_contacts` (`cl-letter` başlıkları, 10 satır), `contacts_page::the_directory_has_its_hint_and_no_letters`, `contacts_page::the_toolbar_follows_the_selection` (kişide Düzenle/Sil var, Kişilerime ekle yok; rehberde tersi; adressiz kişide E-posta/Dosya/Toplantı devre dışı), `contacts_page::no_selection_says_select_a_contact`, `contacts_page::the_count_strip_shows_only_with_text`.
- [ ] **Step 2: Çalıştır, düştüğünü gör.**
- [ ] **Step 3: Uygula.**
- [ ] **Step 4: Çalıştır.** `cargo test -q -p postaci-app`, clippy.
- [ ] **Step 5: Kaydet.** "postaci-app: kişiler sayfası"

### Task 9: Kişi diyaloğu

**Files:**
- Create: `crates/postaci-app/src/contacts/dialog.rs`
- Modify: `crates/postaci-app/src/contacts/page.rs`, `assets/app.css`
- Kaynak: `ContactDialog.xaml`, `ContactDialog.xaml.cs`

**Interfaces:**
- Consumes: Task 4 (`ContactForm`), Task 3 (`create`, `update`).
- Produces: `#[component] ContactDialog(contacts: Shared<ContactsViewModel>, editing: Option<usize>, on_close: EventHandler<()>) -> Element` — `role="dialog"`, `aria-modal`, 460 px, üç grup, açılınca odak Ad'da, Kaydet `can_save()` ve kayıt sürerken kapalı, kayıt sürerken İptal ve Esc kilitli, hata şeridi; Enter Kaydet, Esc İptal, perdeye tıklamak kapatmaz.

- [ ] **Step 1: Testleri yaz** (`lib.rs`): `contact_dialog::fields_come_in_three_groups` (sıra: önizleme, Ad, Soyad | E-posta, İş telefonu, Cep telefonu | Şirket, Unvan, Departman), `contact_dialog::save_is_off_until_a_name`, `contact_dialog::editing_fills_the_fields`.
- [ ] **Step 2: Çalıştır, düştüğünü gör.**
- [ ] **Step 3: Uygula.**
- [ ] **Step 4: Çalıştır.** `cargo test -q -p postaci-app`, clippy.
- [ ] **Step 5: Kaydet.** "postaci-app: kişi diyaloğu"

### Task 10: Önizleme ve pencere sınaması

**Files:**
- Modify: `crates/postaci-app/examples/preview.rs`
- Create: `crates/postaci-app/examples/contacts_probe.rs`

**Interfaces:**
- Consumes: bütün önceki görevler; `calendar_probe.rs`'in yardımcıları (aynı kalıpla kopyalanır ya da ortak modüle alınır), `Args { demo_latency: 120 ms }`.
- Produces: önizleme sayfaları `contacts light|dark`, `contacts-directory`, `contact-dialog [new|edit|error]`, `person-card [person|group|outside]`; `contacts_probe` denetimleri (her biri `name: ok|FAIL`): `ctrl_3_opens_contacts`, `letters_head_the_list`, `the_directory_is_searched_as_you_type`, `a_new_contact_is_saved_and_selected`, `edit_changes_the_contact`, `delete_and_undo_bring_it_back`, `a_name_in_the_reading_pane_opens_its_card`, `a_manager_in_the_card_opens_their_card`, `esc_closes_the_card_and_focus_returns`, `schedule_meeting_opens_the_event_dialog_with_the_person`, `the_probe_contact_is_deleted` (yalnız sınamanın kendi kişisi).

- [ ] **Step 1: Sınamayı yaz** ve çalıştır; uygulama tamamsa denetimler geçer, değilse eksik olan düzeltilir (her düzeltme önce bir SSR ya da çekirdek testiyle).
- [ ] **Step 2: Üç kez çalıştır.** `cargo run -q -p postaci-app --example contacts_probe` → 3 koşuda hepsi ok, çıkış 0; `calendar_probe` 21/21, `compose_probe` 14/14.
- [ ] **Step 3: Önizlemeleri üret ve bak** (açık/koyu; 800×600): kart, sayfa ve diyalog XAML düzeniyle karşılaştırılır.
- [ ] **Step 4: Kaydet.** "postaci-app: kişiler önizlemesi ve pencere sınaması"

### Task 11: Belgeler ve son denetim

**Files:**
- Modify: `docs/core-eslesme.md` (bütün "Aşama 5" satırları Rust test adlarıyla), `docs/gelistirme.md` ("## Aşama 5: Kişiler" — pencere denetimi tablosu, görsel denetim, gerçek sunucu kontrol listesi "bekliyor"), `README.md` (5 satırı; sonraki "6–8")

- [ ] **Step 1: Belgeleri yaz.** Eşleşme tablosunda "Aşama 5" yazan satır kalmaz (`grep -c "Aşama 5 (kişi" docs/core-eslesme.md` → 0).
- [ ] **Step 2: Bütün denetim.** WSL: `cargo test --workspace --all-targets` ve `cargo clippy --workspace --all-targets -- -D warnings`; Windows: `cargo test -q -p postaci-core -p postaci-demo`; `contacts_probe`, `calendar_probe`, `compose_probe` hepsi ok.
- [ ] **Step 3: Kaydet.** "Belge: Aşama 5 eşleşme tablosu, pencere denetimi ve sunucu kontrol listesi"
