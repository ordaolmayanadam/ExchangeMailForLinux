//! Aşama 0: Exchange'e NTLM (kanal bağlamayla) bağlanabildiğimizi gösteren deneme.
//! Yalnızca sayıları ve sunucu sürümünü yazar; ileti içeriği okunmaz, parola hiçbir yere yazılmaz.

mod auth;
mod cbt;
mod conn;
mod ntlm;
mod soap;
mod user;

use std::io::{self, BufRead, Write};
use std::time::Instant;

use base64::Engine;
use url::Url;

use auth::{Next, Phase, Scheme};
use conn::{Conn, ConnError, Response};
use ntlm::NtlmClient;
use user::Account;

enum Failure {
    PasswordRejected,
    ConnectionLost,
    Unexpected(String),
    Conn(ConnError),
    Ntlm(String),
}

impl From<ConnError> for Failure {
    fn from(e: ConnError) -> Self {
        Failure::Conn(e)
    }
}

struct Login<'a> {
    url: &'a Url,
    email: &'a str,
    account: &'a Account,
    password: &'a str,
}

struct Outcome {
    response: Response,
    scheme: Option<Scheme>,
    statuses: Vec<u16>,
    millis: Vec<u128>,
}

fn b64(bytes: &[u8]) -> String {
    base64::engine::general_purpose::STANDARD.encode(bytes)
}

/// Sends `body` on `conn`, authenticating it on the way. Stops at the first 401 after credentials.
async fn authenticate(conn: &mut Conn, login: &Login<'_>, channel_binding: bool, body: &str) -> Result<Outcome, Failure> {
    let path = match login.url.query() {
        Some(q) => format!("{}?{q}", login.url.path()),
        None => login.url.path().to_string(),
    };
    let mut headers = vec![("X-AnchorMailbox", login.email.to_string())];
    let mut phase = Phase::Probe;
    let mut scheme = None;
    let mut ntlm: Option<NtlmClient> = None;
    let mut statuses = Vec::new();
    let mut millis = Vec::new();

    let mut started = Instant::now();
    let mut result = conn.post(&path, &headers, body).await;
    loop {
        let ms = started.elapsed().as_millis();
        let response = match result {
            Ok(r) => r,
            Err(ConnError::Closed) => return Err(Failure::ConnectionLost),
            Err(e) => return Err(e.into()),
        };
        statuses.push(response.status);
        millis.push(ms);
        let www: Vec<&str> = response.www_authenticate.iter().map(String::as_str).collect();
        let auth_header = match auth::next(phase, Some(response.status), &www) {
            Next::Done => return Ok(Outcome { response, scheme, statuses, millis }),
            Next::PasswordRejected => return Err(Failure::PasswordRejected),
            Next::ConnectionLost => return Err(Failure::ConnectionLost),
            Next::Unexpected(m) => return Err(Failure::Unexpected(m)),
            Next::SendType1(s) => {
                let mut client = NtlmClient::new(login.account, login.password).map_err(|e| Failure::Ntlm(e.0))?;
                let token = client.type1().map_err(|e| Failure::Ntlm(e.0))?;
                ntlm = Some(client);
                scheme = Some(s);
                phase = Phase::SentType1;
                format!("{} {}", if s == Scheme::Ntlm { "NTLM" } else { "Negotiate" }, b64(&token))
            }
            Next::SendType3 { challenge } => {
                let client = ntlm.as_mut().ok_or_else(|| Failure::Unexpected("Type 1 gönderilmeden Type 2 geldi".into()))?;
                let cbt = channel_binding.then(|| cbt::tls_server_end_point(conn.peer_cert()));
                let token = client.type3(&challenge, cbt.as_deref()).map_err(|e| Failure::Ntlm(e.0))?;
                phase = Phase::SentType3;
                let name = if scheme == Some(Scheme::Ntlm) { "NTLM" } else { "Negotiate" };
                format!("{name} {}", b64(&token))
            }
            Next::SendBasic => {
                scheme = Some(Scheme::Basic);
                phase = Phase::SentBasic;
                let user = match &login.account.domain {
                    Some(d) => format!("{d}\\{}", login.account.user),
                    None => login.account.user.clone(),
                };
                format!("Basic {}", b64(format!("{user}:{}", login.password).as_bytes()))
            }
        };
        headers.retain(|(k, _)| *k != "Authorization");
        headers.push(("Authorization", auth_header));
        started = Instant::now();
        result = conn.post(&path, &headers, body).await;
    }
}

fn ask(prompt: &str) -> String {
    print!("{prompt}");
    io::stdout().flush().ok();
    let mut line = String::new();
    io::stdin().lock().read_line(&mut line).ok();
    line.trim().to_string()
}

fn explain(f: &Failure) -> (String, i32) {
    match f {
        Failure::PasswordRejected => ("Parola reddedildi; yeniden denenmedi.".into(), 2),
        Failure::ConnectionLost => ("Sunucu bağlantıyı el sıkışma ortasında kapattı.".into(), 3),
        Failure::Unexpected(m) => (format!("Beklenmeyen yanıt: {m}"), 1),
        Failure::Conn(e) => (conn::describe(e), 1),
        Failure::Ntlm(m) => (format!("NTLM iletisi hazırlanamadı: {m}"), 1),
    }
}

fn scheme_name(s: Option<Scheme>) -> &'static str {
    match s {
        Some(Scheme::Ntlm) => "NTLM",
        Some(Scheme::Negotiate) => "Negotiate (NTLM iletisiyle)",
        Some(Scheme::Basic) => "Basic",
        None => "yok (sunucu kimlik sormadı)",
    }
}

fn arrows(v: &[u16]) -> String {
    v.iter().map(u16::to_string).collect::<Vec<_>>().join(" → ")
}

async fn run() -> i32 {
    let check_epa = std::env::args().any(|a| a == "--check-epa");
    println!("Postacı · Exchange bağlantı denemesi (Aşama 0)");
    println!("Yalnızca Gelen Kutusu sayıları ve sunucu sürümü okunur. Parola hiçbir yere yazılmaz.\n");

    let url = match Url::parse(&ask("EWS adresi (https://…/EWS/Exchange.asmx): ")) {
        Ok(u) => u,
        Err(e) => {
            eprintln!("Adres okunamadı: {e}");
            return 1;
        }
    };
    let email = ask("E-posta adresi: ");
    let account = user::parse_username(&ask("Kullanıcı adı (ŞİRKET\\kullanıcı ya da kullanıcı@alan): "));
    let password = match rpassword::prompt_password("Parola: ") {
        Ok(p) => p,
        Err(e) => {
            eprintln!("Parola okunamadı: {e}");
            return 1;
        }
    };
    let login = Login { url: &url, email: &email, account: &account, password: &password };

    let mut conn = match Conn::open(&url).await {
        Ok(c) => c,
        Err(e) => {
            eprintln!("{}", conn::describe(&e));
            return 1;
        }
    };

    let outcome = match authenticate(&mut conn, &login, true, &soap::get_folder_inbox()).await {
        Ok(o) => o,
        Err(f) => {
            let (m, code) = explain(&f);
            eprintln!("{m}");
            return code;
        }
    };
    println!("\nŞema: {}", scheme_name(outcome.scheme));
    println!("Durum sırası: {}", arrows(&outcome.statuses));
    println!("Kanal bağlama: gönderildi ({} bayt sertifika)", conn.peer_cert().len());
    match soap::parse_server_version(&outcome.response.body) {
        Some(v) => println!("Sunucu: {}.{}.{}.{} ({})", v.major, v.minor, v.build, v.revision, v.version),
        None => println!("Sunucu: sürüm bilgisi yok"),
    }
    match soap::parse_get_folder(&outcome.response.body) {
        Ok(c) => println!("Gelen Kutusu: {} ileti, {} okunmamış", c.total, c.unread),
        Err(e) => println!("GetFolder: {e:?}"),
    }

    // The same connection is already authenticated: FindItem goes without a new handshake.
    let started = Instant::now();
    let headers = [("X-AnchorMailbox", email.clone())];
    let find_ms;
    match conn.post(url.path(), &headers, &soap::find_item_inbox_count()).await {
        Ok(r) => {
            find_ms = started.elapsed().as_millis();
            match (r.status, soap::parse_find_item_total(&r.body)) {
                (401, _) => println!("FindItem: 401 — bağlantı kimliğini korumadı (yeni el sıkışma gerekirdi)"),
                (_, Ok(n)) => println!("FindItem TotalItemsInView: {n} (aynı bağlantıda, kimlik yeniden sorulmadan)"),
                (s, Err(e)) => println!("FindItem: HTTP {s}, {e:?}"),
            }
        }
        Err(e) => {
            find_ms = started.elapsed().as_millis();
            println!("FindItem: {}", conn::describe(&e));
        }
    }
    let times: Vec<String> = outcome.millis.iter().map(|m| format!("{m}")).collect();
    println!("Süreler (ms): el sıkışma {} · FindItem {find_ms}", times.join(" / "));

    if check_epa {
        // Only after the password is known to be right: an Extended Protection refusal is not a bad password.
        let epa = match Conn::open(&url).await {
            Ok(mut c) => match authenticate(&mut c, &login, false, &soap::get_folder_inbox()).await {
                Ok(_) => "kapalı (kanal bağlamasız istek kabul edildi)".to_string(),
                Err(Failure::PasswordRejected) => "açık (kanal bağlamasız istek reddedildi)".to_string(),
                Err(f) => format!("bilinmiyor ({})", explain(&f).0),
            },
            Err(e) => format!("bilinmiyor ({})", conn::describe(&e)),
        };
        println!("Genişletilmiş Koruma: {epa}");
    } else {
        println!("Genişletilmiş Koruma: bilinmiyor (--check-epa ile denenir)");
    }
    0
}

#[tokio::main(flavor = "current_thread")]
async fn main() {
    std::process::exit(run().await);
}
