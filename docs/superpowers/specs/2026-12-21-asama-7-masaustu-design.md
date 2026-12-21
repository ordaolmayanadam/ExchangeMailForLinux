# Aşama 7: Masaüstü uyumu — tasarım

Tarih: 2026-12-21. Doğruluk kaynağı: C# deposu `ExchangeMail`, commit `96d1e71`. Ana tasarımın 5.2 (Linux karşılıkları), 7.5 (anımsatıcılar) ve 7.9 (arka plan) bölümlerinin ayrıntısıdır.

## Amaç

Postacı'nın masaüstüyle konuşan parçaları:
- yeni posta bildirimleri ve sessiz saatler,
- anımsatıcılar,
- sistem tepsisi,
- görev çubuğu rozeti,
- oturum açılışında başlatma,
- tek örnek,
- yazdırma.

Windows'taki davranış aynen taşınır. Değiştiği yerlerde nedeni bu belgede ve `docs/kararlar.md`'de yazar. Aşama tek parça yapılır (kullanıcının kararı, 2026-12-21).

Bütün parçalar freedesktop standartlarıyla yazılır; KDE'ye özgü değildir. Masaüstüne göre farklar:

| Özellik | Standart | KDE | GNOME | XFCE, Cinnamon, MATE, LXQt |
|---|---|---|---|---|
| Bildirim | `org.freedesktop.Notifications` | düğmelerle | düğmelerle (en çok 3) | sunucuya bağlı |
| Tepsi | StatusNotifierItem | var | AppIndicator eklentisiyle | var |
| Rozet | `com.canonical.Unity.LauncherEntry` | var | Ubuntu Dock, Dash to Dock | çoğunda yok |
| Oturumla başlatma | XDG autostart | var | var | var |
| Tek örnek | D-Bus oturum veriyolu | var | var | var |
| Yazdırma | WebKitGTK / GTK yazdırma penceresi | var | var | var |

## Kapsam

### Yeni posta bildirimi (`NotificationService.ShowNewMail`, `ShellPage.OnNewMail`)

Tetikleyici zaten var: `MailEvent::NewMailArrived(Vec<MailSummary>)`. Yalnız gelen kutusuna yeni düşen okunmamış iletiler gelir.

- **Ne zaman:** "Yeni posta bildirimleri" açıksa (`show_notifications`) ve sessiz saat değilse. Sessizken yalnız yüksek önemli iletiler bildirilir, "Yüksek önemliler yine bildirilsin" açıksa. Bu, `QuietHours.ToNotify`'ın aynısı.
- **Tek ileti:**
  - Başlık gönderenin adıdır; ad yoksa `Notification_NewMessage`.
  - Gövde konu (`Common_NoSubject`), alt satırında 140 karakterlik önizleme.
  - Düğmeler: `Mail_MarkRead`, `Common_Delete`.
  - Tıklamak pencereyi öne getirir ve iletiyi açar (`OpenInboxMessageAsync`).
- **Tek ileti, toplantı daveti:**
  - Başlık "Gönderen · `Mail_MeetingInvitation`", gövde konu ile "zaman · yer".
  - Düğmeler: Kabul, Belki, Reddet (`Meeting_Accept`, `Response_Tentative`, `Meeting_Decline`). Yanıt okuma bölmesindeki düğmeler gibi gider (`RespondFromNotificationAsync`).
  - Davet okunamazsa sıradan tek ileti bildirimi gösterilir (`InvitationForNotificationAsync`).
- **Birden çok ileti:**
  - Başlık `Notification_NewMessages` (tekil/çoğul).
  - Gövdede en çok üç farklı gönderen.
  - Tıklamak gelen kutusunu açar.
- **Okunan iletinin bildirimi kalkar:** `MailEvent::MessagesRead` gelince, iletilerinin hepsi okunmuş bildirimler kapatılır (`CloseNotification`). Uygulama yeniden başlamadan önce gösterilenler bilinmez, kalır (C# ile aynı).
- **Düğmeler pencere açmadan iş görür:**
  - Okundu yap: `MarkReadFromNotificationAsync`; liste satırı güncellenir.
  - Sil: `DeleteFromNotificationAsync`; liste seçimi bozulmaz.
  - Bildirim düğmeye basılınca kalkar.
- **Rozet:** okunmamış sayısı her değiştiğinde güncellenir. Bkz. "Görev çubuğu rozeti".

### Sessiz saatler (`QuietHours.cs`)

`postaci-core`'a aynen taşınır:
- `is_quiet`, `needs_calendar`, `to_notify`, `is_busy`.
- Gece yarısını aşan aralık; başı ve sonu aynı olan aralık "yok" sayılır; bozuk saat "yok" sayılır.
- Hafta sonu Cumartesi ve Pazar.
- "Toplantıdayken": takvime yalnız saat karar vermiyorsa sorulur. Meşgul ya da dışarıda olan, iptal edilmemiş bir etkinlik şu anı kapsıyorsa sessizdir.
- Takvim okunamazsa sessiz sayılmaz; tanılama günlüğüne yalnız hata türü yazılır.

Anımsatıcılar sessiz saatlerden etkilenmez (C# ile aynı).

### Anımsatıcılar (`ReminderWatcher.cs`, `ReminderTiming.cs`, `NotificationService.ShowReminder`)

- **İzleyici:** `postaci-core`'a taşınır (`reminders.rs`).
  - Dakikada bir `get_reminders` çağrılır (EWS tarafı hazır: `ops/reminders.rs`).
  - Her anımsatıcı bir kez bildirilir. Anahtarı öğe ile etkinliğin başlangıcıdır; Exchange anımsatıcı zamanını oynatsa bile aynı anımsatıcı sayılır.
  - Ertelenen, süresi bitince yeniden gelir. Kapatılan bir daha gelmez.
  - Başka yerde (Outlook, telefon) kapatılan ya da ertelenen için "gitti" bildirilir ve bildirimi kalkar.
  - Bitmiş etkinliklerin anımsatıcıları Outlook'a bırakılır.
  - Parola reddedilince denetim durur (`Reminders_stop_checking_once_the_password_is_refused`).
  - Saat ve aralık testlerde değiştirilir.
- **Toplantı bağlantısı:** etkinliğin ayrıntısından, mevcut `calendar::link` ile (Teams, Zoom, Meet, Webex, Jitsi ve Ayarlar'daki kurum sunucuları).
- **Katılım satırı:** "5 kabul, 1 reddetti". Exchange iki saniyede yanıt vermezse satır gösterilmez (`AttendanceOfAsync`).
- **Bildirim:**
  - Başlık konu.
  - Gövde "10 dk sonra · 14:00 – 14:30 · Yer"; etkinlik bugün değilse tarih de yazılır (`ReminderTiming.StartsIn`, `WhenText`).
  - Ekranda kalır: aciliyet "kritik". Uygulama metni sonradan güncellemez (C# ile aynı).
- **Düğmeler, bu sırayla:** `Reminder_Join` (bağlantı varsa), `Reminder_Snooze`, `Reminder_Dismiss`, `Reminder_Prepare` (toplantıysa).
  - C#'ta sıra Katıl, Hazırlan, Ertele, Kapat'tı. GNOME en çok üç düğme gösterdiği için Hazırlan sona alınır; Kapat kaybolmasın.
  - Katıl bağlantıyı varsayılan tarayıcıda açar; Hazırlan takvimi o toplantıda açar.
  - Bildirime tıklamak takvimi açar.
- **Ertele:**
  - freedesktop bildirimlerinde seçim listesi yok. Ertele düğmesi `ReminderTiming.SnoozeChoices`'ın varsayılanını kullanır: önündeki toplantıda başlamadan 5 dk öncesine kadar (yoksa ilk seçenek), görev ya da başlamış toplantıda 5 dk.
  - Süre düğmeye basıldığı an hesaplanır (`SnoozeDelay`).
  - Başka bir süre için kullanıcı bildirimi kapatıp uygulamada etkinliği açar. Bu bir Linux kararıdır.
- **Tercih:** "Anımsatıcıları göster" (`show_reminders`) kapalıysa izleyici çalışır ama bildirim gösterilmez (C# ile aynı).

### Bildirim katmanı (Linux)

- **Arayüz:** `org.freedesktop.Notifications`'a projede zaten bulunan `zbus` ile doğrudan konuşulur; yeni crate yok. Açılışta `GetCapabilities` sorulur:
  - `actions` yoksa düğme gönderilmez. Bildirim yalnız metindir, tıklamak (`default` eylemi) yine çalışır.
  - `body-markup` varsa gövde HTML'e karşı kaçışlanır (`&`, `<`, `>`). Yoksa düz gönderilir.
  - `persistence` ve diğerlerine bakılmaz.
- **Metin temizliği (`NotificationText`):** Windows'taki "XML'in izin vermediği karakter" kuralının Linux karşılığı:
  - Denetim karakterleri (satır sonu dışında) çıkarılır.
  - Kısaltma bir emojiyi (birleşik olanlar dahil) bölmez.
  - Grafem kümeleri için `unicode-segmentation` kullanılır. Bu crate `Cargo.lock`'ta zaten var, indirilmez; doğrudan bağımlılık olarak eklenmesi için onay istenir.
- **İpuçları:**
  - `desktop-entry` = `postaci` (kurulumdaki `postaci.desktop`; paketlemede kesinleşir).
  - Kategori `email.arrived` / `x-postaci.reminder`.
  - Simge kurulumdaki simge adıyla gönderilir.
- **Kimlikler:** her bildirimin sunucudaki kimliği saklanır. `CloseNotification` ile kaldırma (okunan posta, başka yerde kapatılan anımsatıcı) buna dayanır. `NotificationClosed` gelince kayıt silinir.
- **Eylemler:** `ActionInvoked` (ve öncesinde gelirse `ActivationToken`) kabuğa bir komut olarak iletilir.
  - Komutlar: `OpenMessage(id)`, `OpenInbox`, `MarkRead(id)`, `Delete(id)`, `Respond(id, yanıt)`, `OpenCalendar`, `Prepare(id, başlangıç)`, `Snooze(id, başlangıç)`, `Dismiss(id)`, `Join(url)`.
  - Eylem anahtarları kimlik taşımaz; uygulama hangi bildirimin hangi öğeye ait olduğunu kendi tablosundan bilir.
- **Uygulama kapalıyken:** Windows kapalı uygulamayı bildirim düğmesinden başlatabiliyordu. Linux'ta bildirim, onu gönderen bağlantıya bağlıdır; uygulama kapanınca düğmeleri işlemez. "Kapatınca tepsiye küçült" açıkken uygulama zaten çalışır.
- **Kaynak:** bildirim gönderen kod bir arayüzün (`Notifier`) arkasındadır. Testler sahte bir `Notifier`'la gönderilenleri, kapatılanları ve eylemleri denetler; D-Bus'a çıkmaz. Gerçek D-Bus uygulaması ayrı küçük bir modüldür.

### Tepsi (`TrayIcon.cs`, `MainWindow.HideToTray`, `BuildTrayMenu`)

- **Kütüphane:** `ksni` (StatusNotifierItem ve dbusmenu, saf D-Bus). Kullanıcı indirmeye izin verdi (2026-12-21).
- **Var mı:** açılışta `org.kde.StatusNotifierWatcher` ve onun `IsStatusNotifierHostRegistered` değeri sorulur. Tepsi yoksa (eklentisiz GNOME):
  - simge yaratılmaz;
  - Ayarlar'da "Kapatınca tepsiye küçült" kapalı ve devre dışı görünür, açıklamasında nedeni yazar (yeni Linux metni);
  - pencereyi kapatmak uygulamayı kapatır.
- **Simge:**
  - Renkli: Windows'un `Tray-*.ico` dosyalarından PNG'ye çevrilen renkli simge ve "okunmamış" çeşidi. Uygulamaya gömülür, pixmap olarak gönderilir.
  - Tek renkli: simge temasındaki posta simgeleri ad olarak gönderilir (okunmamış posta yokken ve varken iki ad). Panel onları kendi rengine boyar. Windows bunun için açık ve koyu taskbar'a göre iki dosya seçiyordu; Linux'ta buna gerek yok.
  - "Tek renkli tepsi simgesi" değişince simge hemen değişir.
- **İpucu metni:** `Tray_UnreadTooltip` / `_One` (okunmamış varken), yoksa "Postacı".
- **Sol tıklama:** pencereyi gösterip öne getirir (tepsideyse de, küçültülmüşse de).
- **Menü:**
  - `Tray_Open` (varsayılan)
  - `Mail_New` (oturum açıkken)
  - `Tray_CheckMail` (oturum açıkken)
  - ayraç
  - `Tray_Exit`
- **Kapatma:**
  - "Kapatınca tepsiye küçült" açık ve tepsi varsa ana pencerenin kapatma düğmesi pencereyi gizler. Uygulama postayı denetlemeyi sürdürür.
  - İlk seferinde bir bilgi bildirimi gösterilir (`Tray_StillRunningTitle`, `Tray_StillRunningText`; `tray_hint_shown`).
  - Çıkış (menüden) yazma pencerelerini, yeniden başlatmadaki gibi değişikliklerini taslak olarak kaydederek kapatır; sonra uygulama kapanır.
- **Yeniden başlatma:** simge, yeni süreç başlamadan kaldırılır (`RemoveTrayIcon`).

### Görev çubuğu rozeti (`NotificationService.SetBadge`)

- `com.canonical.Unity.LauncherEntry` arayüzünün `Update` sinyali, `zbus` ile gönderilir: `application://postaci.desktop`, `count`, `count-visible`.
- Sayı gelen kutusunun okunmamış sayısıdır, en çok 99 (C# ile aynı). 0 olunca gizlenir; oturum kapatılınca sıfırlanır.
- Desteklemeyen masaüstünde sinyal kimseye ulaşmaz; sayı tepsinin ipucu metninde kalır.

### Oturum açılışında başlatma (`StartupTaskService.cs`, `IStartupService`, `StartupState`)

- **Dosya:** `$XDG_CONFIG_HOME/autostart/postaci.desktop` (`~/.config/autostart/`).
  - `Exec` çalışan programın yolu ve `--tray` argümanıdır; bayrak `args.rs`'e eklenir.
  - Kart açılınca dosya yazılır, kapanınca silinir.
- **Durum:** dosyanın varlığından okunur (`StartupState`). Masaüstünün başlangıç ayarlarında devre dışı bırakılmışsa (`Hidden=true` ya da `X-GNOME-Autostart-enabled=false`) kart kapalı görünür. Açmak dosyayı yeniden yazar.
  - Windows'ta "Windows'ta kapatılan burada açılamaz" kuralı vardı (`Startup_turned_off_in_Windows_cannot_be_turned_on_here`). Linux'ta bir yönetici kilidi yok; dosya kullanıcınındır. Bu satır "değişti" diye eşlenir.
- **Kart:** Ayarlar > Uygulama'da "Oturum açılışında başlat" kartı görünür olur (`LinuxCards.start_at_login = true`).
- **`--tray` ile açılış:**
  - Pencere hiç gösterilmez, yalnız tepsi simgesi görünür. C#'taki kural: gösterilip gizlenen pencere bir an yanıp sönüyordu (`A_start_for_the_tray_never_shows_the_window`).
  - Oturum açmak kullanıcıyı gerektiriyorsa (kayıtlı parola yok ya da reddedildi) pencere gösterilir.
  - Tepsi yoksa pencere küçültülmüş açılır. Görünmez bir uygulamaya ulaşmanın yolu olmazdı.
- **Flatpak:** Background portalı Aşama 8'de, paketlemeyle birlikte.

### Tek örnek (`Program.cs`)

- **İlk açılış:** oturum veriyolunda bir D-Bus adı alınır. Ad, ana tasarımdaki gibi geçicidir; kesin kimlik paketlemede belirlenir.
- **İkinci açılış:** ad alınmışsa çalışan örneğe `Activate` çağrısı gönderilir ve hemen çıkılır. Çalışan örnek penceresini gösterip öne getirir; tepsideyse de.
  - `--tray` ile gelen ikinci açılış hiçbir şey yapmaz (C#: `StartupTask` yönlendirmesi yok sayılır).
- **Wayland:** başka süreçten gelen öne getirme isteğini masaüstü kısıtlayabilir. İkinci açılış `XDG_ACTIVATION_TOKEN`'ını iletir; kullanılamazsa KDE ve GNOME pencereyi öne getirmek yerine "dikkat istiyor" diye işaretleyebilir. Bildirime tıklamada da aynı kural geçerlidir (`ActivationToken`).
- **Yeniden başlatma:** ad, yeni süreç başlamadan bırakılır (C# `ReleaseInstanceKey`). Yoksa yeni süreç kendini kapanan sürece teslim ederdi.
- **Demo:** tek örnek kuralına girmez. Gerçek uygulamayla ve pencere sınamalarıyla yan yana açılabilir.

### Yazdırma (`MailPage.OnPrintClick`, `HtmlViewer.PrintAsync`)

- **Komut:** Ctrl+P ve okuma bölmesindeki "…" menüsünün "Yazdır"ı, açık bir ileti varken. Şimdi ikisi de kapalı duruyor (`mail/reading.rs`, `compose_for(MailCommand::Print)`).
- **Sayfa:**
  - İleti, yalnız yazdırmada görünen başlığıyla (`a_printout_starts_with_the_header`, zaten var) gizli ayrı bir pencerede açılır.
  - Gömülü resimler okuma bölmesindeki gibi `postaci://` ile gelir. Uzak resimler yalnız o ileti için izin verilmişse yüklenir.
  - Sayfa yüklenince wry'nin `print()` işlevi (WebKitGTK `PrintOperation.run_dialog`) çağrılır. Bu, masaüstünün yazdırma penceresidir; PDF'e kaydetme de oradan yapılır.
  - Pencere iletişim kutusu kapanınca kapanır.
- **Kapsam:** yalnız posta (C# ile aynı); takvim ve kişiler yazdırılmaz.

### Ayarlar'daki değişiklikler

- Uygulama bölümüne "Oturum açılışında başlat" kartı eklenir.
- Tepsi yoksa "Kapatınca tepsiye küçült" devre dışı, nedeni yazılı. "Tek renkli tepsi simgesi" de devre dışı.
- "Yeni posta bildirimleri" açıklaması (`Settings_NotificationsHint`) Linux'ta zaten var; dokunulmaz.

### Metinler

Windows'tan hazır gelenler:
- `Notification_*`
- `Reminder_*`
- `Tray_*`
- `Settings_StartWithWindows` (Linux'ta "Oturum açılışında başlat")

Yeni Linux metinleri (`Linux.resx` ve `Linux.en.resx`):
- `Settings_LinuxTrayUnavailable`: tepsi yokken küçültme kartının açıklaması.
- `Notification_LinuxDemo`: demo bildirimlerinin başlığına eklenen "(demo)".

Planlayan, uygulamada başka metin gerekirse listeye ekler.

### Demo

- Bildirimleri gösterir; başlıklarında "(demo)" yazar. Windows demo'da bildirim göstermiyordu (`The_demo_shows_no_Windows_notifications`), çünkü orada bildirim demo kapandıktan sonra gerçek uygulamayı demo kimlikleriyle başlatabiliyordu. Linux'ta bildirim gönderen süreçle birlikte ölür; bu tehlike yok. Görsel denetim de demo ile yapıldığı için gerekli.
- Tepsi simgesi gösterir; ipucunda "(demo)" yazar.
- Oturumla başlatma kartı demo'da görünmez. Demo gerçek `~/.config/autostart`'a yazmamalı.
- Rozet göndermez; gerçek uygulamanın rozetini bozmamalı.
- Tek örnek kuralına girmez (yukarıda).
- **Demo posta kutusu anımsatıcıları:**
  - `GetReminders`, `DismissReminder` ve `SnoozeReminder`'a yanıt verir.
  - Açılıştan kısa süre sonra başlayan, anımsatıcılı bir toplantı içerir; Jitsi bağlantılı olabilir. Anımsatıcı ilk denetimde gelir.
  - `--demo-incoming` (var) yeni posta bildirimini denemek için kullanılır.

## Kapsam dışı

- Flatpak'ın Background portalı ve kesin D-Bus kimliği: Aşama 8.
- Takvim ve kişilerin yazdırılması (Windows'ta da yok).
- Bildirimde ertele süresi seçimi (freedesktop'ta seçim listesi yok; yukarıda).
- Bildirimin metnini sonradan güncellemek (Windows'ta da yok).
- GNOME ve KDE X11 üzerinde baştan sona deneme: Aşama 8'in "sürüm öncesi gerçek masaüstü denetimi".

## Yaklaşımlar

Bildirim ve tepsi için ana tasarımda üç yol konuşuldu; kullanıcı 2026-12-21'de seçti.

| | Bildirim | Tepsi | Sonuç |
|---|---|---|---|
| A | `notify-rust` | `ksni` | iki yeni crate |
| **B** | **`zbus` ile doğrudan** | **`ksni`** | **seçilen.** Bildirimde kimlik, kapatma ve sinyaller tam denetimde; yeni crate yalnız `ksni` |
| C | `zbus` ile doğrudan | Dioxus'un yerleşik tepsisi | yeni crate yok, ama eskimiş `libappindicator`'a ve GTK menüsüne dayanır; paketlemede ek sistem bağımlılığı |

## Kısıtlar

- Testler ağa ve gerçek D-Bus'a çıkmaz. Bildirim, tepsi, rozet, autostart ve tek örnek arayüzlerin arkasındadır, sahteleriyle sınanır.
- Autostart dosyası testlerde geçici bir klasöre yazılır.
- Pencere sınaması (`desktop_probe`, yeni) ekransız KWin'de demo ile çalışır. Bildirimler bu ortamda bir sunucuya ulaşmayabilir. Sınama bildirimleri sahte bir sunucuyla değil, uygulamanın gönderdiği komut kaydıyla denetler. Tepsi ve gerçek bildirim görünümü kullanıcının ekranında elle denenir; `gelistirme.md`'de kontrol listesi olur.
- Günlüğe bildirim metni, gönderen ya da konu yazılmaz; yalnız işlem adı ve hata türü.
- Gerçek hesapla denemede anımsatıcı yalnız deneme için açılan bir etkinlikte ertelenir ve kapatılır.
- Renkler: tepsi simgesi dışında yeni renk yok. Renkli simge Windows'un dosyasıdır; palete bağlanmaz. Bu, `TEXT_COLORS` gibi bir istisnadır ve `kararlar.md`'ye yazılır.

## Planlayana kalanlar

- **Kabuk bağlantısı:** `ksni`'nin sürümü ve tokio ile kullanımı. Tepsi olayları ana pencerenin Dioxus görev döngüsüne nasıl ulaşır?
- **Pencereyi gizleme ve gösterme:** `--tray` açılışında pencerenin hiç görünmemesi Dioxus'ta nasıl sağlanır (başlangıç ayarında görünmez pencere)? Kapatma düğmesinin gizlemeye çevrilmesi (`WindowCloseBehaviour`). Yazma pencereleri açıkken ana pencere gizlenince ne olur?
- **Öne getirme:** `XDG_ACTIVATION_TOKEN`'ın tao/GTK ile kullanımı. Kullanılamıyorsa `present()` ile yetinilir.
- **Simgeler:** `.ico` dosyalarının PNG'ye çevrilme yolu (depoya PNG olarak girer; çevirme aracı `tools/` altında). Tek renkli modda kullanılacak tema simge adları.
- **Komut yönlendirme:** `MainViewModel`'e eklenecek bildirim yöntemlerinin (`mark_read_from_notification`, `delete_from_notification`, `respond_from_notification`, `invitation_for_notification`, `open_when_loaded`) imzaları ve C# testlerinin karşılıkları.
- **Yazdırma:** gizli pencerenin `print()` çağrısını ne zaman yapacağı (sayfa yüklendi sinyali) ve iletişim kutusu kapanınca pencerenin kapanması.
- **Demo:** anımsatıcı yanıtlarının fikstürleri.
- **Taşınacak testler:** `docs/core-eslesme.md`'de "Aşama 7" yazan bütün satırlar:
  - `QuietHoursTests`
  - `NotificationTextTests` (Linux kurallarıyla değişir)
  - `ReminderTimingTests`
  - `RemindersTests`
  - `AppStartupTests`
  - `MainViewModel`'in bildirim yöntemleri
  - `Tray_and_startup_settings_are_applied_and_saved`
