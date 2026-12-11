//! Checks the EWS client against a real Exchange server.
//!
//!     cargo run -p postaci-ews --example ews-check --release
//!     cargo run -p postaci-ews --example ews-check --release -- --yaz
//!
//! Only counts, times and error kinds reach the screen: no address, name, subject or server text (a lost connection
//! and a TLS failure show the transport's own text). The password is read without echo, kept in memory only, and
//! tried once; if the server refuses it the program stops. Writing
//! (`--yaz`) asks before every step and touches only what it creates: a message to yourself, a draft, an
//! appointment without attendees and a contact. The automatic reply is only read, never written.

use std::io::{self, BufRead, Write};
use std::process::ExitCode;
use std::sync::Arc;
use std::time::Instant;

use chrono::{Duration, Local, NaiveTime, TimeZone};
use postaci_ews::autodiscover::discover_ews_url;
use postaci_ews::http::{Credentials, HttpTransport, Roots};
use postaci_ews::model::{DeleteMode, NewAppointment, NewContact, OutgoingMessage, Time};
use postaci_ews::{ClientOptions, EwsClient, EwsError, Transport};
use secrecy::SecretString;

/// The error's kind, without the server's text (which may quote names or subjects). A lost connection and a TLS
/// failure keep their text: it comes from this program, the network stack or rustls, never from the server.
fn kind(e: &EwsError) -> String {
    match e {
        EwsError::Server { code, .. } => format!("Server({})", code.as_deref().unwrap_or("-")),
        EwsError::PasswordRefused => "PasswordRefused".into(),
        EwsError::Unreachable(postaci_ews::Unreachable::Lost(m)) => format!("Unreachable(Lost: {m})"),
        EwsError::Unreachable(u) => format!("Unreachable({u:?})"),
        EwsError::Tls(m) => format!("Tls({m})"),
        EwsError::UnexpectedResponse { status } => format!("UnexpectedResponse({status})"),
        EwsError::EmptyResponse => "EmptyResponse".into(),
        EwsError::Malformed(_) => "Malformed".into(),
        EwsError::AutodiscoverNotFound(lines) => format!("AutodiscoverNotFound({} addresses tried)", lines.len()),
        EwsError::InvalidInput(p) => format!("InvalidInput({p:?})"),
    }
}

fn ask(prompt: &str) -> String {
    print!("{prompt}");
    let _ = io::stdout().flush();
    let mut line = String::new();
    let _ = io::stdin().lock().read_line(&mut line);
    line.trim().to_owned()
}

fn confirm(step: &str) -> bool {
    ask(&format!("  {step}? (e/h) ")).eq_ignore_ascii_case("e")
}

/// The answer, or the saved value when the answer is empty.
fn pick(answer: &str, saved: &str) -> String {
    let answer = answer.trim();
    if answer.is_empty() { saved.to_owned() } else { answer.to_owned() }
}

/// Asks, offering the saved value; Enter keeps it.
fn ask_saved(prompt: &str, saved: &str) -> String {
    if saved.is_empty() { ask(&format!("{prompt}: ")) } else { pick(&ask(&format!("{prompt} [{saved}]: ")), saved) }
}

/// What the last working run used, so the next one does not ask again. Never the password.
#[derive(Debug, Default, PartialEq)]
struct Saved {
    email: String,
    user: String,
    ews_url: Option<String>,
}

impl Saved {
    /// `key=value` lines; unknown keys and other lines are ignored.
    fn parse(text: &str) -> Saved {
        let mut saved = Saved::default();
        for (key, value) in text.lines().filter_map(|l| l.split_once('=')) {
            let value = value.trim().to_owned();
            match key.trim() {
                "email" => saved.email = value,
                "user" => saved.user = value,
                "ews_url" if !value.is_empty() => saved.ews_url = Some(value),
                _ => {}
            }
        }
        saved
    }

    fn render(&self) -> String {
        let mut text = format!("email={}\nuser={}\n", self.email, self.user);
        if let Some(url) = &self.ews_url {
            text.push_str(&format!("ews_url={url}\n"));
        }
        text
    }

    /// `$XDG_CONFIG_HOME` or `~/.config` (on Windows `%APPDATA%`), then `postaci/ews-check.conf`.
    fn path() -> Option<std::path::PathBuf> {
        let base = std::env::var_os("XDG_CONFIG_HOME")
            .map(std::path::PathBuf::from)
            .or_else(|| std::env::var_os("HOME").map(|h| std::path::PathBuf::from(h).join(".config")))
            .or_else(|| std::env::var_os("APPDATA").map(std::path::PathBuf::from))?;
        Some(base.join("postaci").join("ews-check.conf"))
    }

    fn load() -> Saved {
        Saved::path().and_then(|p| std::fs::read_to_string(p).ok()).map(|t| Saved::parse(&t)).unwrap_or_default()
    }

    /// Readable only by the user on Unix: the file names the account.
    fn store(&self) -> io::Result<std::path::PathBuf> {
        let path = Saved::path().ok_or_else(|| io::Error::other("no configuration folder"))?;
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        let mut options = std::fs::OpenOptions::new();
        options.write(true).create(true).truncate(true);
        #[cfg(unix)]
        std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
        options.open(&path)?.write_all(self.render().as_bytes())?;
        Ok(path)
    }
}

struct Run {
    failures: usize,
}

impl Run {
    /// Runs one step and prints its time and outcome; `show` turns the result into counts. A refused password
    /// ends the program: nothing more may be sent.
    async fn step<T>(
        &mut self,
        name: &str,
        work: impl Future<Output = Result<T, EwsError>>,
        show: impl FnOnce(&T) -> String,
    ) -> Option<T> {
        let started = Instant::now();
        let result = work.await;
        let ms = started.elapsed().as_millis();
        match result {
            Ok(value) => {
                let detail = show(&value);
                let detail = if detail.is_empty() { String::new() } else { format!(" ({detail})") };
                println!("  {name:<34} {ms:>6} ms  tamam{detail}");
                Some(value)
            }
            Err(e) => {
                println!("  {name:<34} {ms:>6} ms  {}", kind(&e));
                if e == EwsError::PasswordRefused {
                    println!("\nParola reddedildi. Hesabın kilitlenmemesi için yeniden denenmiyor.");
                    std::process::exit(2);
                }
                self.failures += 1;
                None
            }
        }
    }
}

fn tomorrow_at(hour: u32) -> Time {
    let day = Local::now().date_naive() + Duration::days(1);
    let naive = day.and_time(NaiveTime::from_hms_opt(hour, 0, 0).unwrap());
    Local.from_local_datetime(&naive).earliest().unwrap_or_else(Local::now).fixed_offset()
}

#[tokio::main]
async fn main() -> ExitCode {
    let write = std::env::args().any(|a| a == "--yaz");
    println!("Postacı EWS denetimi{}", if write { " (yazma adımlarıyla)" } else { " (yalnız okuma)" });
    let saved = Saved::load();
    let email = ask_saved("E-posta adresi", &saved.email);
    let user = ask_saved("Kullanıcı adı (ŞİRKET\\ad ya da ad@şirket; boş bırakılırsa e-posta)", &saved.user);
    let user = if user.is_empty() { email.clone() } else { user };
    let saved_user = user.clone();
    let password = match rpassword::prompt_password("Parola: ") {
        Ok(p) => SecretString::from(p),
        Err(_) => return ExitCode::FAILURE,
    };
    let transport: Arc<dyn Transport> = match HttpTransport::new(Credentials { user, password }, Roots::Native) {
        Ok(t) => Arc::new(t),
        Err(e) => {
            println!("Taşıyıcı kurulamadı: {e:?}");
            return ExitCode::FAILURE;
        }
    };

    let mut run = Run { failures: 0 };
    println!("\nBağlantı");
    let found = run.step("Autodiscover", discover_ews_url(&email, transport.clone()), |_| String::new()).await;
    let url = match found {
        Some(url) => url,
        None => match ask_saved("EWS adresi (https://…/EWS/Exchange.asmx)", saved.ews_url.as_deref().unwrap_or(""))
            .parse::<url::Url>()
        {
            Ok(url) => url,
            Err(_) => {
                println!("Adres okunamadı.");
                return ExitCode::FAILURE;
            }
        },
    };
    let ews_url = url.to_string();
    let client = EwsClient::new(url, transport, ClientOptions::default());
    client.set_anchor_mailbox(Some(email.clone()));
    let tree = run.step("get_folder_tree", client.get_folder_tree(), |t| format!("{} kök klasör", t.len())).await;
    if tree.is_none() && run.failures > 0 {
        println!("\nKlasör ağacı alınamadı; sonraki adımlar atlanıyor.");
        return ExitCode::FAILURE;
    }
    // The server answered: these values work, so the next run offers them. The password is not among them.
    let working = Saved { email: email.clone(), user: saved_user, ews_url: Some(ews_url) };
    if working != saved {
        match working.store() {
            Ok(path) => println!("  (e-posta, kullanıcı adı ve EWS adresi kaydedildi: {})", path.display()),
            Err(e) => println!("  (ayarlar kaydedilemedi: {e})"),
        }
    }

    println!("\nOkuma");
    let now = Local::now().fixed_offset();
    // Real folder ids, as the app passes them: GetFolder by FolderId does not know the well-known names.
    let ids: Vec<String> = tree.iter().flatten().map(|f| f.id.clone()).collect();
    run.step("get_folder_counts", client.get_folder_counts(&ids), |c| {
        let total: i32 = c.values().map(|f| f.total).sum();
        let unread: i32 = c.values().map(|f| f.unread).sum();
        format!("{} klasör, {total} öğe, {unread} okunmamış", c.len())
    })
    .await;
    run.step("find_items(inbox, 0, 50)", client.find_items("inbox", 0, 50, None), |p| {
        format!("{} öğe, toplam {}", p.items.len(), p.total_count)
    })
    .await;
    run.step("find_items(inbox, \"test\")", client.find_items("inbox", 0, 50, Some("test")), |p| {
        format!("{} öğe", p.items.len())
    })
    .await;
    run.step("find_conversations(inbox)", client.find_conversations("inbox", 0, 50), |p| {
        format!("{} konuşma, toplam {}", p.items.len(), p.total_count)
    })
    .await;
    let week_end = now + Duration::days(7);
    run.step("find_appointments(7 gün)", client.find_appointments(now, week_end), |a| format!("{} randevu", a.len()))
        .await;
    run.step("find_contacts(0, 50)", client.find_contacts(0, 50, None), |p| {
        format!("{} kişi, toplam {}", p.items.len(), p.total_count)
    })
    .await;
    run.step("search_directory(\"a\")", client.search_directory("a"), |r| format!("{} sonuç", r.len())).await;
    run.step("get_reminders", client.get_reminders(now - Duration::days(1), week_end), |r| {
        format!("{} anımsatıcı", r.len())
    })
    .await;
    run.step("get_auto_reply", client.get_auto_reply(&email), |s| format!("{:?}", s.state)).await;
    if let Some(id) = run.step("subscribe_to_streaming", client.subscribe_to_streaming(), |_| String::new()).await {
        println!("  (akış bir dakika dinleniyor…)");
        let mut events = 0usize;
        run.step("receive_streaming_events(1 dk)", client.receive_streaming_events(&id, 1, |e| events += e.len()), |_| {
            String::new()
        })
        .await;
        println!("  {events} olay geldi");
    }

    if write {
        println!("\nYazma (her adım onay ister; yalnız bu denemenin öğeleri)");
        if confirm("Kendinize \"Postacı deneme\" konulu bir ileti gönderilsin mi") {
            let message = OutgoingMessage {
                to: vec![email.clone()],
                subject: "Postacı deneme".into(),
                html_body: "<p>Postacı EWS denetimi.</p>".into(),
                ..Default::default()
            };
            run.step("send", client.send(&message), |_| String::new()).await;
        }
        if confirm("Taslak kaydedilip kalıcı silinsin mi") {
            let draft = OutgoingMessage { subject: "Postacı deneme taslağı".into(), ..Default::default() };
            if let Some(id) = run.step("save_draft", client.save_draft(&draft), |_| String::new()).await {
                run.step("delete_items(HardDelete)", client.delete_items(&[id], DeleteMode::HardDelete), |_| String::new())
                    .await;
            }
        }
        if confirm("Yarın için katılımcısız randevu oluşturulup taşınıp silinsin mi") {
            let (start, end) = (tomorrow_at(10), tomorrow_at(11));
            let appointment =
                NewAppointment { subject: "Postacı deneme".into(), start, end, ..Default::default() };
            if let Some(id) = run.step("create_appointment", client.create_appointment(&appointment), |_| String::new()).await
            {
                let hour = Duration::hours(1);
                run.step("move_appointment(+1 sa)", client.move_appointment(&id, start + hour, end + hour, false), |_| {
                    String::new()
                })
                .await;
                run.step("delete_appointment", client.delete_appointment(&id, false), |_| String::new()).await;
            }
        }
        if confirm("Kişi oluşturulup değiştirilip silinsin mi") {
            let contact = NewContact { given_name: "Postacı".into(), surname: "Deneme".into(), ..Default::default() };
            if let Some(id) = run.step("create_contact", client.create_contact(&contact), |_| String::new()).await {
                let changed = NewContact { job_title: "Deneme".into(), ..contact.clone() };
                run.step("update_contact", client.update_contact(&id, &changed), |_| String::new()).await;
                // The update gave the contact a new change key; deleting goes by id alone.
                let id = postaci_ews::model::ItemId { change_key: None, ..id };
                run.step("delete_items(HardDelete)", client.delete_items(&[id], DeleteMode::HardDelete), |_| String::new())
                    .await;
            }
        }
    }

    println!("\n{} adım başarısız.", run.failures);
    if run.failures == 0 { ExitCode::SUCCESS } else { ExitCode::FAILURE }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn saved_settings_read_back_as_written() {
        let saved = Saved {
            email: "ali@sirket.com.tr".into(),
            user: r"SIRKET\ali".into(),
            ews_url: Some("https://posta.sirket.com.tr/EWS/Exchange.asmx".into()),
        };
        assert_eq!(Saved::parse(&saved.render()), saved);
    }

    #[test]
    fn the_saved_file_holds_only_these_three_keys() {
        let saved = Saved { email: "a@b.c".into(), user: "a".into(), ews_url: None };
        let text = saved.render();
        let keys: Vec<&str> = text.lines().filter_map(|l| l.split_once('=').map(|(k, _)| k)).collect();
        assert!(keys.iter().all(|k| ["email", "user", "ews_url"].contains(k)), "{keys:?}");
    }

    #[test]
    fn a_missing_or_strange_file_gives_empty_settings() {
        assert_eq!(Saved::parse(""), Saved::default());
        assert_eq!(Saved::parse("parola=gizli\nbozuk satır\nemail=a@b.c"), Saved { email: "a@b.c".into(), ..Default::default() });
    }

    #[test]
    fn an_empty_answer_takes_the_saved_value() {
        assert_eq!(pick("", "kayitli"), "kayitli");
        assert_eq!(pick("  yeni ", "kayitli"), "yeni");
        assert_eq!(pick("", ""), "");
    }
}
