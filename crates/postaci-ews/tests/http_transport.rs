//! The real HTTP transport against a small HTTPS server on 127.0.0.1 that speaks NTLM (with Extended Protection) or
//! Basic. The server is written by hand rather than with hyper so it can misbehave on purpose: close mid-handshake,
//! read a request and never answer, drop idle connections.

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use base64::Engine;
use md5::Md5;
use postaci_ews::http::{Credentials, HttpTransport, Roots};
use postaci_ews::{HttpRequest, Transport, TransportError};
use rustls::pki_types::{CertificateDer, PrivateKeyDer, PrivatePkcs8KeyDer};
use secrecy::SecretString;
use sha2::{Digest, Sha256};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio_rustls::server::TlsStream;

const USER: &str = r"SIRKET\ali";
const PASSWORD: &str = "parola-çok-gizli";

#[derive(Clone, Default)]
struct Behavior {
    /// Offer only Basic instead of NTLM and Negotiate.
    basic: bool,
    /// Answer every Type 3 with 401 (a wrong password).
    reject_type3: bool,
    /// Close the connection right after sending the Type 2 challenge.
    close_after_type2: bool,
    /// Close the connection after every successful answer (an idle connection the server dropped).
    close_after_response: bool,
    /// Forget the NTLM session after every answer, as a server does when its session cache drops it.
    forget_auth_after_response: bool,
    /// Answer Type 3 with 401 on connections numbered from this one on.
    reject_type3_from_conn: Option<usize>,
}

#[derive(Clone, Debug)]
struct Seen {
    conn: usize,
    auth: Option<String>,
    body: String,
    /// The request's Content-Length header, as sent.
    length: Option<String>,
    /// The server carried the request out (answered 200).
    executed: bool,
}

#[derive(Default)]
struct Stats {
    connections: AtomicUsize,
    seen: Mutex<Vec<Seen>>,
}

struct TestServer {
    url: String,
    root: CertificateDer<'static>,
    stats: Arc<Stats>,
}

impl TestServer {
    fn connections(&self) -> usize {
        self.stats.connections.load(Ordering::SeqCst)
    }
    fn seen(&self) -> Vec<Seen> {
        self.stats.seen.lock().unwrap().clone()
    }
    fn ntlm_messages(&self, kind: u8) -> Vec<Seen> {
        self.seen().into_iter().filter(|s| ntlm_token(s.auth.as_deref()).is_some_and(|t| t.get(8) == Some(&kind))).collect()
    }
}

fn utf16(s: &str) -> Vec<u8> {
    s.encode_utf16().flat_map(u16::to_le_bytes).collect()
}

/// A CHALLENGE message as an Exchange server sends it: NTLMv2 with target information.
fn type2() -> Vec<u8> {
    let target = utf16("SIRKET");
    let mut info = Vec::new();
    let mut av = |id: u16, value: &[u8]| {
        info.extend(id.to_le_bytes());
        info.extend((value.len() as u16).to_le_bytes());
        info.extend(value);
    };
    av(2, &utf16("SIRKET"));
    av(1, &utf16("EXCH01"));
    av(4, &utf16("sirket.local"));
    av(3, &utf16("exch01.sirket.local"));
    av(7, &0x01DC_6A00_0000_0000u64.to_le_bytes());
    av(0, &[]);
    let flags: u32 = 0x0000_0001 // UNICODE
        | 0x0000_0004 // REQUEST_TARGET
        | 0x0000_0200 // NTLM
        | 0x0000_8000 // ALWAYS_SIGN
        | 0x0001_0000 // TARGET_TYPE_DOMAIN
        | 0x0008_0000 // EXTENDED_SESSIONSECURITY
        | 0x0080_0000 // TARGET_INFO
        | 0x0200_0000 // VERSION
        | 0x2000_0000 // 128
        | 0x4000_0000 // KEY_EXCH
        | 0x8000_0000; // 56
    let header = 56u32;
    let mut m = b"NTLMSSP\0".to_vec();
    m.extend(2u32.to_le_bytes());
    m.extend((target.len() as u16).to_le_bytes());
    m.extend((target.len() as u16).to_le_bytes());
    m.extend(header.to_le_bytes());
    m.extend(flags.to_le_bytes());
    m.extend([1, 2, 3, 4, 5, 6, 7, 8]);
    m.extend([0; 8]);
    m.extend((info.len() as u16).to_le_bytes());
    m.extend((info.len() as u16).to_le_bytes());
    m.extend((header + target.len() as u32).to_le_bytes());
    m.extend([10, 0, 0x61, 0x4a, 0, 0, 0, 15]);
    m.extend(target);
    m.extend(info);
    m
}

fn ntlm_token(auth: Option<&str>) -> Option<Vec<u8>> {
    let (scheme, token) = auth?.split_once(' ')?;
    if !scheme.eq_ignore_ascii_case("NTLM") && !scheme.eq_ignore_ascii_case("Negotiate") {
        return None;
    }
    base64::engine::general_purpose::STANDARD.decode(token.trim()).ok()
}

/// The MsvAvChannelBindings value of an AUTHENTICATE message (inside its NTLMv2 response), if any.
fn channel_binding(type3: &[u8]) -> Option<Vec<u8>> {
    let len = u16::from_le_bytes([type3[20], type3[21]]) as usize;
    let offset = u32::from_le_bytes(type3[24..28].try_into().ok()?) as usize;
    let nt = type3.get(offset..offset + len)?;
    let mut pairs = nt.get(44..)?;
    while pairs.len() >= 4 {
        let id = u16::from_le_bytes([pairs[0], pairs[1]]);
        let n = u16::from_le_bytes([pairs[2], pairs[3]]) as usize;
        if id == 0 {
            break;
        }
        if id == 0x000A {
            return pairs.get(4..4 + n).map(<[u8]>::to_vec);
        }
        pairs = pairs.get(4 + n..)?;
    }
    None
}

/// What a client must send for this certificate (RFC 5929 tls-server-end-point in gss_channel_bindings_struct).
fn expected_binding(cert: &[u8]) -> Vec<u8> {
    let app: Vec<u8> = [b"tls-server-end-point:".as_slice(), &Sha256::digest(cert)].concat();
    let mut s = vec![0u8; 16];
    s.extend((app.len() as u32).to_le_bytes());
    s.extend(app);
    Md5::digest(&s).to_vec()
}

fn self_signed() -> (CertificateDer<'static>, PrivateKeyDer<'static>) {
    // P-256 signed with SHA-256, so the channel binding hashes with SHA-256 (RFC 5929 4.1).
    let key = rcgen::KeyPair::generate_for(&rcgen::PKCS_ECDSA_P256_SHA256).unwrap();
    let cert = rcgen::CertificateParams::new(vec!["127.0.0.1".to_string()]).unwrap().self_signed(&key).unwrap();
    (cert.der().clone(), PrivateKeyDer::Pkcs8(PrivatePkcs8KeyDer::from(key.serialize_der())))
}

async fn start(behavior: Behavior) -> TestServer {
    let (cert, key) = self_signed();
    #[allow(deprecated)]
    let provider = Arc::new(rustls::crypto::ring::default_provider());
    let config = rustls::ServerConfig::builder_with_provider(provider)
        .with_safe_default_protocol_versions()
        .unwrap()
        .with_no_client_auth()
        .with_single_cert(vec![cert.clone()], key)
        .unwrap();
    let acceptor = tokio_rustls::TlsAcceptor::from(Arc::new(config));
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("https://{}", listener.local_addr().unwrap());
    let stats = Arc::new(Stats::default());
    let (s, binding) = (stats.clone(), expected_binding(&cert));
    tokio::spawn(async move {
        while let Ok((tcp, _)) = listener.accept().await {
            let n = s.connections.fetch_add(1, Ordering::SeqCst) + 1;
            let (acceptor, s, b, binding) = (acceptor.clone(), s.clone(), behavior.clone(), binding.clone());
            tokio::spawn(async move {
                if let Ok(tls) = acceptor.accept(tcp).await {
                    serve(tls, n, b, s, binding).await;
                }
            });
        }
    });
    TestServer { url, root: cert, stats }
}

async fn read_request(s: &mut TlsStream<TcpStream>, buf: &mut Vec<u8>) -> Option<(String, String)> {
    let mut chunk = [0u8; 4096];
    let head_end = loop {
        if let Some(p) = buf.windows(4).position(|w| w == b"\r\n\r\n") {
            break p + 4;
        }
        let n = s.read(&mut chunk).await.ok()?;
        if n == 0 {
            return None;
        }
        buf.extend_from_slice(&chunk[..n]);
    };
    let head = String::from_utf8_lossy(&buf[..head_end]).into_owned();
    let length: usize = header(&head, "content-length").and_then(|v| v.parse().ok()).unwrap_or(0);
    while buf.len() < head_end + length {
        let n = s.read(&mut chunk).await.ok()?;
        if n == 0 {
            return None;
        }
        buf.extend_from_slice(&chunk[..n]);
    }
    let body = String::from_utf8_lossy(&buf[head_end..head_end + length]).into_owned();
    buf.drain(..head_end + length);
    Some((head, body))
}

fn header(head: &str, name: &str) -> Option<String> {
    head.lines().find_map(|l| {
        let (k, v) = l.split_once(':')?;
        k.trim().eq_ignore_ascii_case(name).then(|| v.trim().to_owned())
    })
}

async fn reply(s: &mut TlsStream<TcpStream>, status: &str, headers: &[String], body: &str) {
    let mut out = format!("HTTP/1.1 {status}\r\nContent-Length: {}\r\n", body.len());
    for h in headers {
        out.push_str(h);
        out.push_str("\r\n");
    }
    out.push_str("\r\n");
    out.push_str(body);
    let _ = s.write_all(out.as_bytes()).await;
    let _ = s.flush().await;
}

async fn serve(mut s: TlsStream<TcpStream>, conn: usize, b: Behavior, stats: Arc<Stats>, binding: Vec<u8>) {
    let mut buf = Vec::new();
    let mut authenticated = false;
    let basic_ok = format!("Basic {}", base64::engine::general_purpose::STANDARD.encode(format!("{USER}:{PASSWORD}")));
    let unauthorized: Vec<String> = if b.basic {
        vec![r#"WWW-Authenticate: Basic realm="mail""#.into()]
    } else {
        vec!["WWW-Authenticate: Negotiate".into(), "WWW-Authenticate: NTLM".into()]
    };
    while let Some((head, body)) = read_request(&mut s, &mut buf).await {
        let auth = header(&head, "authorization");
        let index = {
            let mut seen = stats.seen.lock().unwrap();
            let length = header(&head, "content-length");
            seen.push(Seen { conn, auth: auth.clone(), body: body.clone(), length, executed: false });
            seen.len() - 1
        };
        let token = ntlm_token(auth.as_deref());
        let ok = match (&auth, &token) {
            (_, Some(t)) if !b.basic && t.get(8) == Some(&1) => {
                let challenge = base64::engine::general_purpose::STANDARD.encode(type2());
                reply(&mut s, "401 Unauthorized", &[format!("WWW-Authenticate: NTLM {challenge}")], "").await;
                if b.close_after_type2 {
                    return;
                }
                false
            }
            (_, Some(t)) if !b.basic && t.get(8) == Some(&3) => {
                // Extended Protection: the Type 3 must be bound to this TLS channel.
                let reject = b.reject_type3 || b.reject_type3_from_conn.is_some_and(|n| conn >= n);
                authenticated = !reject && channel_binding(t).as_deref() == Some(binding.as_slice());
                authenticated
            }
            (Some(a), None) if b.basic => *a == basic_ok,
            (None, None) => authenticated,
            _ => false,
        };
        if !ok {
            if token.as_ref().is_none_or(|t| t.get(8) != Some(&1)) {
                reply(&mut s, "401 Unauthorized", &unauthorized, "").await;
            }
            continue;
        }
        stats.seen.lock().unwrap()[index].executed = true;
        if body.contains("DROP") {
            return; // read the request, then close without answering
        }
        if body.contains("SLOW") {
            tokio::time::sleep(Duration::from_millis(150)).await;
        }
        if body.contains("STREAM") {
            let _ = s.write_all(b"HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\n3\r\nbir\r\n").await;
            let _ = s.flush().await;
            tokio::time::sleep(Duration::from_millis(50)).await;
            let _ = s.write_all(b"3\r\niki\r\n0\r\n\r\n").await;
            let _ = s.flush().await;
        } else {
            reply(&mut s, "200 OK", &["Content-Type: text/xml; charset=utf-8".into()], &format!("yanit:{body}")).await;
        }
        if b.forget_auth_after_response {
            authenticated = false;
        }
        if b.close_after_response {
            let _ = s.shutdown().await;
            return;
        }
    }
}

fn credentials(password: &str) -> Credentials {
    Credentials { user: USER.into(), password: SecretString::from(password.to_owned()) }
}

fn transport(server: &TestServer) -> HttpTransport {
    HttpTransport::new(credentials(PASSWORD), Roots::Custom(vec![server.root.clone()])).unwrap()
}

fn request(server: &TestServer, body: &str) -> HttpRequest {
    HttpRequest {
        url: format!("{}/EWS/Exchange.asmx", server.url).parse().unwrap(),
        headers: vec![
            ("Content-Type".into(), "text/xml; charset=utf-8".into()),
            ("User-Agent".into(), "Postaci/1.0".into()),
        ],
        body: body.into(),
    }
}

async fn post(t: &HttpTransport, server: &TestServer, body: &str) -> Result<(u16, String), TransportError> {
    t.post(request(server, body)).await.map(|r| (r.status, String::from_utf8(r.body).unwrap()))
}

#[tokio::test]
async fn ntlm_handshake_happens_on_one_connection() {
    let server = start(Behavior::default()).await;
    let t = transport(&server);
    assert_eq!(post(&t, &server, "<a/>").await.unwrap(), (200, "yanit:<a/>".into()));
    assert_eq!(server.connections(), 1);
    let seen = server.seen();
    assert_eq!(seen.len(), 3); // probe, Type 1, Type 3
    assert!(seen.iter().all(|s| s.conn == 1));
    assert_eq!(seen[0].auth, None);
    assert!(seen[1].auth.as_deref().unwrap().starts_with("NTLM ")); // NTLM is preferred over Negotiate
    assert_eq!(server.ntlm_messages(3).len(), 1);
    assert!(seen[2].executed);
}

#[tokio::test]
async fn second_request_reuses_authenticated_connection() {
    let server = start(Behavior::default()).await;
    let t = transport(&server);
    post(&t, &server, "bir").await.unwrap();
    assert_eq!(post(&t, &server, "iki").await.unwrap(), (200, "yanit:iki".into()));
    assert_eq!(server.connections(), 1);
    assert_eq!(server.ntlm_messages(1).len(), 1);
    let last = server.seen().pop().unwrap();
    assert_eq!((last.auth, last.executed), (None, true));
}

#[tokio::test]
async fn parallel_requests_open_separate_connections() {
    let server = start(Behavior::default()).await;
    let t = transport(&server);
    let (a, b, c) = tokio::join!(post(&t, &server, "SLOW 1"), post(&t, &server, "SLOW 2"), post(&t, &server, "SLOW 3"));
    assert_eq!((a.unwrap().0, b.unwrap().0, c.unwrap().0), (200, 200, 200));
    assert_eq!(server.connections(), 3);
    let type3 = server.ntlm_messages(3);
    let mut conns: Vec<usize> = type3.iter().map(|s| s.conn).collect();
    conns.sort();
    assert_eq!(conns, [1, 2, 3]); // each connection authenticated itself
}

#[tokio::test]
async fn no_more_than_six_connections_per_host() {
    let server = start(Behavior::default()).await;
    let t = transport(&server);
    let posts: Vec<_> = (0..8).map(|_| post(&t, &server, "SLOW")).collect();
    let results = futures_util::future::join_all(posts).await;
    assert!(results.iter().all(|r| r.as_ref().unwrap().0 == 200));
    assert_eq!(server.connections(), 6);
    assert_eq!(server.seen().iter().filter(|s| s.executed).count(), 8);
}

#[tokio::test]
async fn type3_rejected_returns_401_without_retry() {
    let server = start(Behavior { reject_type3: true, ..Default::default() }).await;
    let t = transport(&server);
    assert_eq!(post(&t, &server, "x").await.unwrap().0, 401);
    assert_eq!(server.ntlm_messages(3).len(), 1);
    assert_eq!(server.connections(), 1);
    assert!(!server.seen().iter().any(|s| s.executed));
}

#[tokio::test]
async fn connection_closed_mid_handshake_is_lost() {
    let server = start(Behavior { close_after_type2: true, ..Default::default() }).await;
    let t = transport(&server);
    assert!(matches!(post(&t, &server, "x").await, Err(TransportError::Lost(_))));
}

#[tokio::test]
async fn untrusted_certificate_is_tls_error() {
    let server = start(Behavior::default()).await;
    let (other_root, _) = self_signed();
    let t = HttpTransport::new(credentials(PASSWORD), Roots::Custom(vec![other_root])).unwrap();
    assert!(matches!(post(&t, &server, "x").await, Err(TransportError::Tls(_))));
    assert!(server.seen().is_empty());
}

#[tokio::test]
async fn write_is_not_resent_when_server_drops_after_reading() {
    let server = start(Behavior::default()).await;
    let t = transport(&server);
    post(&t, &server, "ilk").await.unwrap();
    assert!(matches!(post(&t, &server, "DROP CreateItem").await, Err(TransportError::Lost(_))));
    assert_eq!(server.seen().iter().filter(|s| s.body.contains("DROP")).count(), 1);
}

#[tokio::test]
async fn stale_idle_connection_is_replaced_before_sending() {
    let server = start(Behavior { close_after_response: true, ..Default::default() }).await;
    let t = transport(&server);
    post(&t, &server, "bir").await.unwrap();
    tokio::time::sleep(Duration::from_millis(100)).await; // the server has closed the idle connection
    assert_eq!(post(&t, &server, "iki").await.unwrap(), (200, "yanit:iki".into()));
    assert_eq!(server.connections(), 2);
    let seen = server.seen();
    assert_eq!(seen.iter().filter(|s| s.body == "iki" && s.executed).count(), 1);
    // The second connection already knows the server wants NTLM: no unauthenticated probe.
    let second: Vec<_> = seen.iter().filter(|s| s.conn == 2).collect();
    assert_eq!(second.len(), 2);
    assert!(second.iter().all(|s| s.auth.is_some()));
}

#[tokio::test]
async fn basic_is_used_only_when_offered() {
    let server = start(Behavior { basic: true, ..Default::default() }).await;
    let t = transport(&server);
    assert_eq!(post(&t, &server, "x").await.unwrap().0, 200);
    let executed: Vec<_> = server.seen().into_iter().filter(|s| s.executed).collect();
    let expected = format!("Basic {}", base64::engine::general_purpose::STANDARD.encode(format!("{USER}:{PASSWORD}")));
    assert_eq!(executed[0].auth.as_deref(), Some(expected.as_str()));
    // Basic goes with every request on the connection.
    post(&t, &server, "y").await.unwrap();
    assert_eq!(server.seen().last().unwrap().auth.as_deref(), Some(expected.as_str()));
    assert_eq!(server.connections(), 1);

    let wrong = HttpTransport::new(credentials("yanlış"), Roots::Custom(vec![server.root.clone()])).unwrap();
    let before = server.seen().len();
    assert_eq!(post(&wrong, &server, "z").await.unwrap().0, 401);
    let attempts = server.seen()[before..].iter().filter(|s| s.auth.as_deref().is_some_and(|a| a.starts_with("Basic "))).count();
    assert_eq!(attempts, 1);
}

#[tokio::test]
async fn ntlm_server_never_gets_basic() {
    let server = start(Behavior::default()).await;
    let t = transport(&server);
    post(&t, &server, "x").await.unwrap();
    assert!(!server.seen().iter().any(|s| s.auth.as_deref().is_some_and(|a| a.starts_with("Basic"))));
}

#[tokio::test]
async fn streaming_delivers_chunks_as_they_arrive() {
    let server = start(Behavior::default()).await;
    let t = transport(&server);
    let mut response = t.post_streaming(request(&server, "STREAM")).await.unwrap();
    assert_eq!(response.status, 200);
    assert_eq!(&response.chunks.recv().await.unwrap().unwrap()[..], b"bir");
    assert_eq!(&response.chunks.recv().await.unwrap().unwrap()[..], b"iki");
    assert!(response.chunks.recv().await.is_none());
}

#[tokio::test]
async fn a_streaming_connection_is_its_own() {
    let server = start(Behavior::default()).await;
    let t = transport(&server);
    post(&t, &server, "bir").await.unwrap();
    let mut response = t.post_streaming(request(&server, "STREAM")).await.unwrap();
    while response.chunks.recv().await.is_some() {}
    assert_eq!(server.connections(), 2);
    // The pooled connection is still there for the next request.
    post(&t, &server, "iki").await.unwrap();
    assert_eq!(server.connections(), 2);
}

#[test]
fn password_is_not_in_debug_output() {
    let text = format!("{:?}", credentials(PASSWORD));
    assert!(!text.contains(PASSWORD), "{text}");
    assert!(text.contains(USER.split('\\').next_back().unwrap()));
}

#[test]
fn type3_carries_channel_binding() {
    use postaci_ews::http::{cbt, ntlm::NtlmClient, user::parse_username};
    let (cert, _) = self_signed();
    let mut client = NtlmClient::new(&parse_username(USER), PASSWORD).unwrap();
    assert_eq!(&client.type1().unwrap()[..12], b"NTLMSSP\0\x01\0\0\0");
    let type3 = client.type3(&type2(), Some(&cbt::tls_server_end_point(&cert))).unwrap();
    assert_eq!(channel_binding(&type3), Some(expected_binding(&cert)));
}


#[tokio::test]
async fn a_wrong_password_is_tried_once_even_when_requests_start_together() {
    let server = start(Behavior { reject_type3: true, ..Default::default() }).await;
    let t = transport(&server);
    let posts: Vec<_> = (0..4).map(|_| post(&t, &server, "x")).collect();
    let results = futures_util::future::join_all(posts).await;
    assert!(results.iter().all(|r| r.as_ref().unwrap().0 == 401), "{results:?}");
    assert_eq!(server.ntlm_messages(3).len(), 1); // one failed logon, not four
}

#[tokio::test]
async fn after_a_refused_password_nothing_more_is_sent() {
    let server = start(Behavior { reject_type3: true, ..Default::default() }).await;
    let t = transport(&server);
    assert_eq!(post(&t, &server, "x").await.unwrap().0, 401);
    let before = server.seen().len();
    assert_eq!(post(&t, &server, "y").await.unwrap().0, 401);
    assert_eq!(t.post_streaming(request(&server, "STREAM")).await.unwrap().status, 401);
    assert_eq!(server.seen().len(), before);
}

#[tokio::test]
async fn a_server_that_forgets_the_session_gets_one_new_handshake_and_the_write_runs_once() {
    let server = start(Behavior { forget_auth_after_response: true, ..Default::default() }).await;
    let t = transport(&server);
    post(&t, &server, "bir").await.unwrap();
    assert_eq!(post(&t, &server, "CreateItem iki").await.unwrap(), (200, "yanit:CreateItem iki".into()));
    assert_eq!(server.seen().iter().filter(|s| s.body == "CreateItem iki" && s.executed).count(), 1);
    assert_eq!(server.ntlm_messages(3).len(), 2); // one handshake per post
    assert_eq!(server.connections(), 2);
}

#[tokio::test]
async fn a_rejected_new_handshake_returns_401_without_looping() {
    let server =
        start(Behavior { forget_auth_after_response: true, reject_type3_from_conn: Some(2), ..Default::default() }).await;
    let t = transport(&server);
    post(&t, &server, "bir").await.unwrap();
    assert_eq!(post(&t, &server, "iki").await.unwrap().0, 401);
    assert_eq!(server.ntlm_messages(3).len(), 2);
    assert!(!server.seen().iter().any(|s| s.body == "iki" && s.executed));
}

/// IIS answers a POST without a length with 411 instead of the NTLM challenge, so every step of the handshake
/// must say its length, the ones without a body too.
#[tokio::test]
async fn every_handshake_step_says_its_length() {
    let server = start(Behavior::default()).await;
    let t = transport(&server);
    assert_eq!(post(&t, &server, "<FindFolder/>").await.unwrap().0, 200);
    let seen = server.seen();
    assert_eq!(seen.len(), 3, "{seen:?}");
    for s in &seen {
        assert!(s.length.is_some(), "a step went without Content-Length: {s:?}");
    }
}
