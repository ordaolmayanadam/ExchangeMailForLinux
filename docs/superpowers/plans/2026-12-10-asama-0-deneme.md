# Aşama 0: Geliştirme ortamı ve deneme — uygulama planı

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** WSL'de Rust + Dioxus geliştirme ortamını kurmak ve tasarımın en riskli dört varsayımını atılabilir kodla sınamak: kendi çizdiğimiz pencere ve buzlu cam, 10.000 satırlık sanal liste, betiksiz ileti gövdesi, ofis Exchange'ine NTLM (kanal bağlamayla) bağlantı. Sonuçlar bir rapora yazılır ve tasarımın 4.3 bölümündeki HTTP/NTLM seçimini kesinleştirir.

**Architecture:** Her şey `spike/` altında, sonraki aşamaların çalışma alanından ayrı bir Cargo çalışma alanında. İki crate: `ews-probe` (komut satırı; hyper + tokio-rustls ile tek bir TLS bağlantısı üstünde NTLM el sıkışması, `sspi` ile NTLM iletileri) ve `ui-spike` (Dioxus masaüstü; üç sekmeli tek pencere). Deneme kodu sonraki aşamalara taşınmaz; taşınacak olan rapordaki kararlardır.

**Tech Stack:** Rust (stable), Dioxus masaüstü (crates.io'daki en son kararlı sürüm), WebKitGTK 4.1, tokio, hyper 1.x + hyper-util, tokio-rustls + rustls-native-certs, sspi, sha2, quick-xml, rpassword.

**Spec:** [`docs/superpowers/specs/2026-12-10-postaci-linux-design.md`](../specs/2026-12-10-postaci-linux-design.md), özellikle bölüm 3, 4.3, 5.3, 5.4, 6.1, 8, 9 (Aşama 0) ve 10.

## Global Constraints

- Geliştirme ortamı: Windows 11 üstünde WSL 2, dağıtım **Ubuntu 24.04** (makinede kurulu, `rustup` var, WebKitGTK yok).
- Depo Windows diskinde: WSL'den `/mnt/d/dev/code/ExchangeMailForLinux`. Derleme çıktısı WSL'in kendi diskinde: `CARGO_TARGET_DIR=$HOME/.cache/postaci-target` (`/mnt/d` üstünde derleme çok yavaş).
- WebKitGTK en az **2.40**.
- EWS isteği Windows sürümüyle aynı zarf: `RequestServerVersion Version="Exchange2013_SP1"`, `Content-Type: text/xml; charset=utf-8`, `X-AnchorMailbox: <e-posta>`.
- TLS sertifika doğrulaması **kapatılmaz**; "doğrulamayı atla" seçeneği yazılmaz.
- Parolayı **yalnızca kullanıcı** girer (yankısız terminal girişi). Parola diske, günlüğe, ekrana yazılmaz.
- Gerçek posta kutusundan **ileti içeriği okunmaz**: yalnızca `GetFolder` sayıları ve `FindItem` ile `IdOnly` + `TotalItemsInView`.
- Parola reddedilince **yeniden deneme yok** (hesap kilitlenmesini önlemek için; Windows sürümünde de böyle).
- Telemetri yok; uygulama yalnızca kullanıcının verdiği EWS adresine bağlanır. Arayüz denemesi internetten hiçbir şey yüklemez (yazı tipi, simge dahil).
- Kayıt mesajları Türkçe, sonunda `Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>`.

## Review Focus

1. **Sunucu yalnızca `Negotiate` sunuyor** (`NTLM` başlığı yok): prob, NTLM iletisini `Negotiate` şemasıyla göndermeli; IIS bunu kabul eder. → Task 3, `picks_negotiate_when_ntlm_missing`.
2. **Parola yanlış**: üçüncü adımdan sonra 401 gelince prob hemen durmalı, ikinci bir deneme yapmamalı ve "parola reddedildi" demeli. → Task 3, `type3_rejected_stops_without_retry`.
3. **Kurum sertifikası WSL'de güvenilir değil**: prob anlaşılır bir Türkçe hata ve kök sertifikanın WSL'e nasıl ekleneceğini (`/usr/local/share/ca-certificates/` + `sudo update-ca-certificates`) yazmalı. → Task 4, `unknown_issuer_message_explains_ca_install`.
4. **Bağlantı Type2 ile Type3 arasında kapanıyor**: bu "parola yanlış" diye raporlanmamalı; "sunucu bağlantıyı el sıkışma ortasında kapattı" denmeli. → Task 3, `connection_closed_mid_handshake_is_not_auth_failure`.
5. **Kullanıcı adı biçimleri**: `ŞİRKET\ali`, `ali@sirket.example`, yalnızca `ali` doğru alan adı/kullanıcı ayrımına dönüşmeli (Windows'taki `AccountSettings` ile aynı: ters bölüden önce alan adı). → Task 3, `parses_username_forms`.

---

## Dosya yapısı

```
.gitattributes                         # metin dosyaları LF (WSL betikleri için)
tools/wsl-setup.sh                     # WSL'de paketler, Rust, Dioxus CLI; sürümleri yazdırır
docs/gelistirme.md                     # geliştirme ortamı: kurulum, derleme, çalıştırma
spike/Cargo.toml                       # deneme çalışma alanı (ews-probe, ui-spike)
spike/ews-probe/src/main.rs            # sorular, akış, çıktı
spike/ews-probe/src/user.rs            # kullanıcı adı ayrıştırma
spike/ews-probe/src/auth.rs            # el sıkışma durum makinesi (ağdan bağımsız)
spike/ews-probe/src/ntlm.rs            # sspi sarmalayıcı: Type1, Type3 (+ kanal bağlama)
spike/ews-probe/src/cbt.rs             # tls-server-end-point kanal bağlama değeri
spike/ews-probe/src/conn.rs            # tek TLS bağlantısı, sıralı HTTP/1.1 istekleri
spike/ews-probe/src/soap.rs            # GetFolder / FindItem zarfları, yanıt ayrıştırma
spike/ews-probe/tests/fixtures/*.xml   # örnek EWS yanıtları (uydurma, gerçek veri değil)
spike/ui-spike/src/main.rs             # pencere, sekmeler
spike/ui-spike/src/titlebar.rs         # kendi başlık çubuğu, kenar boyutlandırma
spike/ui-spike/src/vlist.rs            # sanal liste
spike/ui-spike/src/body.rs             # betiksiz iframe, postaci:// protokolü, bağlantılar
spike/ui-spike/src/metrics.rs          # açılış süresi, RSS, kare/sn
spike/ui-spike/assets/buzul.css        # mockup'tan alınan değişkenler ve panel stilleri
spike/ui-spike/assets/ornek-ileti.html # gövde denemesi için uydurma ileti
docs/superpowers/spikes/2026-12-asama-0-sonuclar.md   # rapor
```

---

### Task 1: WSL geliştirme ortamı

**Files:**
- Create: `.gitattributes`, `tools/wsl-setup.sh`, `docs/gelistirme.md`

**Interfaces:**
- Produces: WSL'de `cargo`, `dx` (Dioxus CLI) ve `pkg-config webkit2gtk-4.1` çalışır; `CARGO_TARGET_DIR` `~/.profile`'da tanımlı.

- [ ] **Step 1:** `.gitattributes` yaz: `* text=auto eol=lf`, `*.png binary`, `*.ico binary`. Sonra `git add --renormalize .` ile mevcut dosyaları LF'ye çevir ve kaydet.
- [ ] **Step 2:** `tools/wsl-setup.sh` yaz (`set -euo pipefail`, tekrar çalıştırılabilir). `sudo apt-get install -y` ile: `build-essential pkg-config curl libssl-dev libwebkit2gtk-4.1-dev libgtk-3-dev libxdo-dev libayatana-appindicator3-dev librsvg2-dev libsoup-3.0-dev dbus-x11 gnome-keyring dunst`. `rustup` yoksa kur, varsa `rustup update stable`. `cargo install dioxus-cli --locked` (zaten kuruluysa atla). `~/.profile`'a yoksa `export CARGO_TARGET_DIR="$HOME/.cache/postaci-target"` ekle. Sonunda `rustc --version`, `dx --version`, `pkg-config --modversion webkit2gtk-4.1` yazdır ve WebKitGTK 2.40'tan eskiyse hata koduyla çık.
- [ ] **Step 3:** Çalıştır (PowerShell'den): `wsl -d Ubuntu -- bash /mnt/d/dev/code/ExchangeMailForLinux/tools/wsl-setup.sh`. `sudo` parolasını kullanıcı girer.
  Beklenen: son üç satırda sürümler; WebKitGTK ≥ 2.40.
- [ ] **Step 4:** `docs/gelistirme.md` yaz: kurulum komutu, deponun WSL yolu, `CARGO_TARGET_DIR` neden var, denemelerin nasıl çalıştırılacağı (Task 4 ve 7'deki komutlar). WSLg'de pencere görünmezse `WEBKIT_DISABLE_DMABUF_RENDERER=1` notu.
- [ ] **Step 5:** Kaydet: `git add .gitattributes tools/wsl-setup.sh docs/gelistirme.md && git commit -m "WSL geliştirme ortamı kurulumu"`.

---

### Task 2: Deneme çalışma alanı ve SOAP parçaları

**Files:**
- Create: `spike/Cargo.toml`, `spike/ews-probe/Cargo.toml`, `spike/ews-probe/src/main.rs` (boş `fn main`), `spike/ews-probe/src/soap.rs`, `spike/ews-probe/tests/fixtures/getfolder-inbox.xml`, `spike/ews-probe/tests/fixtures/finditem.xml`, `spike/ews-probe/tests/fixtures/fault-serverbusy.xml`

**Interfaces:**
- Produces (`soap.rs`):
  - `pub fn get_folder_inbox() -> String`
  - `pub fn find_item_inbox_count() -> String`
  - `pub struct ServerVersion { pub major: u32, pub minor: u32, pub build: u32, pub revision: u32, pub version: String }`
  - `pub struct InboxCounts { pub total: u32, pub unread: u32 }`
  - `pub fn parse_server_version(xml: &str) -> Option<ServerVersion>`
  - `pub fn parse_get_folder(xml: &str) -> Result<InboxCounts, SoapError>`
  - `pub fn parse_find_item_total(xml: &str) -> Result<u32, SoapError>`
  - `pub enum SoapError { Fault { code: String, message: String }, ResponseError { code: String, message: String }, Malformed(String) }`

- [ ] **Step 1: Failing testler** (`soap.rs` içinde `#[cfg(test)]`):

```rust
#[test] fn get_folder_envelope_matches_windows() {
    let x = get_folder_inbox();
    assert!(x.contains(r#"<t:RequestServerVersion Version="Exchange2013_SP1"/>"#));
    assert!(x.contains(r#"<t:DistinguishedFolderId Id="inbox"/>"#));
    assert!(x.contains("<t:BaseShape>Default</t:BaseShape>"));
}
#[test] fn find_item_asks_ids_only_one_item() {
    let x = find_item_inbox_count();
    assert!(x.contains("<t:BaseShape>IdOnly</t:BaseShape>"));
    assert!(x.contains(r#"MaxEntriesReturned="1""#));
    assert!(x.contains(r#"Traversal="Shallow""#));
}
#[test] fn parses_server_version() {
    let v = parse_server_version(include_str!("../tests/fixtures/getfolder-inbox.xml")).unwrap();
    assert_eq!((v.major, v.minor, v.build), (15, 2, 1544));
    assert_eq!(v.version, "V2017_07_11");
}
#[test] fn parses_inbox_counts() {
    let c = parse_get_folder(include_str!("../tests/fixtures/getfolder-inbox.xml")).unwrap();
    assert_eq!((c.total, c.unread), (1234, 56));
}
#[test] fn parses_total_items_in_view() {
    assert_eq!(parse_find_item_total(include_str!("../tests/fixtures/finditem.xml")).unwrap(), 1234);
}
#[test] fn server_busy_is_fault() {
    let e = parse_get_folder(include_str!("../tests/fixtures/fault-serverbusy.xml")).unwrap_err();
    assert!(matches!(e, SoapError::Fault { ref code, .. } if code == "ErrorServerBusy"));
}
```

  Fikstürler uydurma: `ServerVersionInfo MajorVersion="15" MinorVersion="2" MajorBuildNumber="1544" MinorBuildNumber="4" Version="V2017_07_11"`, Gelen Kutusu `TotalCount` 1234, `UnreadCount` 56; `FindItem` için `RootFolder TotalItemsInView="1234"`; meşgul hatası için `soap:Fault` içinde `ResponseCode` `ErrorServerBusy` ve `BackOffMilliseconds` 5000. Biçim Windows deposundaki `tests/ExchangeMail.Core.Tests` fikstürlerine bakılarak yazılır.

- [ ] **Step 2:** `cd spike && cargo test -p ews-probe` → FAIL (fonksiyonlar yok).
- [ ] **Step 3:** `soap.rs`'i yaz. Zarflar sabit metin (`soap`, `t`, `m` önekleri Windows'takiyle aynı ad alanlarıyla); ayrıştırma `quick-xml` ile, öğeler yerel adla eşleşir.
- [ ] **Step 4:** `cargo test -p ews-probe` → PASS.
- [ ] **Step 5:** Kaydet: `git commit -m "Deneme: EWS zarfları ve yanıt ayrıştırma"`.

---

### Task 3: NTLM el sıkışması (ağdan bağımsız kısım)

**Files:**
- Create: `spike/ews-probe/src/user.rs`, `spike/ews-probe/src/auth.rs`, `spike/ews-probe/src/ntlm.rs`, `spike/ews-probe/src/cbt.rs`

**Interfaces:**
- Produces:
  - `user.rs`: `pub struct Account { pub domain: Option<String>, pub user: String }`, `pub fn parse_username(input: &str) -> Account`
  - `cbt.rs`: `pub fn tls_server_end_point(cert_der: &[u8]) -> Vec<u8>` → `b"tls-server-end-point:"` + sertifika özeti (RFC 5929: imza algoritması MD5/SHA-1 ise SHA-256, değilse imzadaki özet algoritması).
  - `ntlm.rs`: `pub struct NtlmClient`, `pub fn NtlmClient::new(account: &Account, password: &str) -> Result<Self, NtlmError>`, `pub fn type1(&mut self) -> Result<Vec<u8>, NtlmError>`, `pub fn type3(&mut self, challenge: &[u8], channel_binding: Option<&[u8]>) -> Result<Vec<u8>, NtlmError>`
  - `auth.rs`:
    - `pub enum Scheme { Ntlm, Negotiate, Basic }`
    - `pub fn pick_scheme(www_authenticate: &[&str]) -> Option<Scheme>` (öncelik: NTLM, Negotiate, Basic)
    - `pub enum Phase { Probe, SentType1, SentType3, SentBasic }`
    - `pub enum Next { SendType1(Scheme), SendType3 { challenge: Vec<u8> }, SendBasic, Done, PasswordRejected, ConnectionLost, Unexpected(String) }`
    - `pub fn next(phase: Phase, status: Option<u16>, www_authenticate: &[&str]) -> Next` (`status == None`: bağlantı kapandı)

- [ ] **Step 1: Failing testler:**

```rust
// user.rs
#[test] fn parses_username_forms() {
    assert_eq!(parse_username(r"ŞİRKET\ali"), Account { domain: Some("ŞİRKET".into()), user: "ali".into() });
    assert_eq!(parse_username("ali@sirket.example"), Account { domain: None, user: "ali@sirket.example".into() });
    assert_eq!(parse_username("ali"), Account { domain: None, user: "ali".into() });
}
// auth.rs
#[test] fn picks_ntlm_first() { assert!(matches!(pick_scheme(&["Negotiate", "NTLM"]), Some(Scheme::Ntlm))); }
#[test] fn picks_negotiate_when_ntlm_missing() { assert!(matches!(pick_scheme(&["Negotiate"]), Some(Scheme::Negotiate))); }
#[test] fn picks_basic_last() { assert!(matches!(pick_scheme(&[r#"Basic realm="x""#]), Some(Scheme::Basic))); }
#[test] fn probe_401_sends_type1() { assert!(matches!(next(Phase::Probe, Some(401), &["NTLM"]), Next::SendType1(Scheme::Ntlm))); }
#[test] fn type1_challenge_sends_type3() {
    // "TlRMTVNTUAACAAAA" = base64("NTLMSSP\0\x02\0\0\0")
    assert!(matches!(next(Phase::SentType1, Some(401), &["NTLM TlRMTVNTUAACAAAA"]), Next::SendType3 { .. }));
}
#[test] fn type3_rejected_stops_without_retry() { assert!(matches!(next(Phase::SentType3, Some(401), &["NTLM"]), Next::PasswordRejected)); }
#[test] fn type3_ok_is_done() { assert!(matches!(next(Phase::SentType3, Some(200), &[]), Next::Done)); }
#[test] fn connection_closed_mid_handshake_is_not_auth_failure() { assert!(matches!(next(Phase::SentType1, None, &[]), Next::ConnectionLost)); }
// cbt.rs — sertifika testte rcgen ile üretilir (ECDSA P-256 + SHA-256 imzalı)
#[test] fn cbt_is_prefix_plus_sha256_of_cert() {
    let der = test_cert_sha256();
    let mut want = b"tls-server-end-point:".to_vec();
    want.extend(sha2::Sha256::digest(&der));
    assert_eq!(tls_server_end_point(&der), want);
}
// ntlm.rs
#[test] fn type1_is_ntlmssp_negotiate() {
    let mut c = NtlmClient::new(&parse_username(r"D\u"), "p").unwrap();
    let t1 = c.type1().unwrap();
    assert_eq!(&t1[..12], b"NTLMSSP\0\x01\0\0\0");
}
```

- [ ] **Step 2:** `cargo test -p ews-probe` → FAIL.
- [ ] **Step 3:** Yaz. `ntlm.rs` `sspi` crate'inin NTLM paketini kullanır; kanal bağlama değeri `sspi`'nin `ChannelBindings` tampon türüyle (SEC_CHANNEL_BINDINGS yapısı, uygulama verisi `tls_server_end_point` çıktısı) verilir. `cbt.rs` sertifikanın imza algoritmasını `x509-parser` ile okur. `auth.rs` saf fonksiyon; ağ yok.
- [ ] **Step 4:** `cargo test -p ews-probe` → PASS.
- [ ] **Step 5:** Kaydet: `git commit -m "Deneme: NTLM el sıkışma durum makinesi ve kanal bağlama"`.

---

### Task 4: Tek bağlantılı HTTP ve `ews-probe` komutu

**Files:**
- Create: `spike/ews-probe/src/conn.rs`
- Modify: `spike/ews-probe/src/main.rs`

**Interfaces:**
- Consumes: Task 2 (`soap::*`), Task 3 (`auth::next`, `NtlmClient`, `tls_server_end_point`, `parse_username`)
- Produces:
  - `conn.rs`: `pub struct Conn`, `pub async fn Conn::open(url: &Url) -> Result<Conn, ConnError>` (TCP + rustls, `rustls-native-certs` kökleri, ALPN yalnızca `http/1.1`), `pub fn Conn::peer_cert(&self) -> &[u8]`, `pub async fn Conn::post(&mut self, path: &str, headers: &[(&str, String)], body: &str) -> Result<Response, ConnError>` (aynı bağlantıda sıralı; hyper `client::conn::http1`), `pub struct Response { pub status: u16, pub www_authenticate: Vec<String>, pub body: String }`, `pub enum ConnError { UnknownIssuer, Tls(String), Io(String), Closed }`
  - `pub fn describe(e: &ConnError) -> String` (Türkçe açıklama)

- [ ] **Step 1: Failing test:**

```rust
#[test] fn unknown_issuer_message_explains_ca_install() {
    let m = describe(&ConnError::UnknownIssuer);
    assert!(m.contains("/usr/local/share/ca-certificates/"));
    assert!(m.contains("update-ca-certificates"));
}
```

- [ ] **Step 2:** `cargo test -p ews-probe` → FAIL.
- [ ] **Step 3:** `conn.rs` ve `main.rs`'i yaz. `main` akışı:
  1. Sor: EWS adresi (`https://…/EWS/Exchange.asmx`), e-posta, kullanıcı adı, parola (`rpassword`, yankısız).
  2. `Conn::open`; ardından kimliksiz `GetFolder` → `auth::next` döngüsü. Type3 her zaman kanal bağlamayla gönderilir (Genişletilmiş Koruma kapalıysa da sorun çıkarmaz).
  3. `--check-epa` bayrağı verilmişse, ayrı bir bağlantıda bir kez kanal bağlamasız Type3 denenir; 401 gelirse "Genişletilmiş Koruma: açık", 200 gelirse "kapalı" yazılır. Bayrak yoksa "bilinmiyor".
  4. Başarılıysa aynı bağlantıda `FindItem`.
  5. Çıktı yalnızca şunlar: kullanılan şema, HTTP durum sırası (ör. `401 → 401 → 200`), sunucu sürümü, Gelen Kutusu toplam/okunmamış sayısı, `TotalItemsInView`, her isteğin süresi (ms), bağlantının el sıkışma boyunca aynı kaldığı.
  6. `PasswordRejected` → "Parola reddedildi; yeniden denenmedi." ve çıkış kodu 2. `ConnectionLost` → "Sunucu bağlantıyı el sıkışma ortasında kapattı." ve çıkış kodu 3.
  Hiçbir yanıt gövdesi ekrana ya da dosyaya yazılmaz.
- [ ] **Step 4:** `cargo test -p ews-probe` → PASS; `cargo build -p ews-probe --release` uyarısız.
- [ ] **Step 5:** Kaydet: `git commit -m "Deneme: ews-probe komutu"`.

---

### Task 5: Arayüz denemesi: pencere, başlık çubuğu, Buzul

**Files:**
- Create: `spike/ui-spike/Cargo.toml`, `spike/ui-spike/src/main.rs`, `spike/ui-spike/src/titlebar.rs`, `spike/ui-spike/src/metrics.rs`, `spike/ui-spike/assets/buzul.css`
- Modify: `spike/Cargo.toml` (üye ekle)

**Interfaces:**
- Produces:
  - `metrics.rs`: `pub fn rss_mb() -> f64` (`/proc/self/status` `VmRSS`), `pub fn since_start_ms() -> u128` (süreç başlangıcından, `main`'in ilk satırında yakalanan `Instant`'tan)
  - `titlebar.rs`: `#[component] pub fn TitleBar(title: String) -> Element`; `#[component] pub fn ResizeEdges() -> Element`
  - `main.rs`: sekmeler `Buzul`, `Liste`, `Gövde`; üstte "Saydam / Düz" ve "Açık / Koyu" düğmeleri; altta durum satırı: açılış süresi, RSS, kare/sn.

- [ ] **Step 1: Failing test** (`metrics.rs`):

```rust
#[test] fn rss_is_positive_and_sane() { let m = rss_mb(); assert!(m > 1.0 && m < 4096.0); }
```

- [ ] **Step 2:** `cd spike && cargo test -p ui-spike` → FAIL.
- [ ] **Step 3:** Yaz.
  - Pencere: 1440×880, dekorsuz (`with_decorations(false)`), saydam değil.
  - Başlık çubuğu 40 px: simge, "Postacı", küçült/büyüt/kapat. Boş alanda fareye basılınca pencere sürüklenir (Dioxus masaüstü pencere tutamacının `drag`'i), çift tıklayınca büyür/küçülür.
  - Kenarlarda 6 px görünmez tutamaçlar `drag_resize_window` ile sekiz yönde boyutlandırır.
  - `buzul.css`: mockup'tan (`mockups/posta-buzul.html`) `.win` değişkenleri, Buzul paletinin açık ve koyu değerleri, zemin geçişleri, `.panel` stili (`backdrop-filter: blur(22px) saturate(1.4)`, 16 px köşe). `.win.solid` → `--pbg: var(--panel-solid); --blur: none`.
  - "Buzul" sekmesi mockup'taki posta sayfasının boş iskeletini gösterir: üç sütun (klasör zemin üstünde; liste ve okuma bölmesi cam panel).
  - İlk çizimde (`onmounted`) açılış süresi bir kez stdout'a yazılır: `startup_ms=<n>`.
- [ ] **Step 4:** `cargo test -p ui-spike` → PASS. Elle: `cargo run -p ui-spike --release` WSLg'de açılır; sürükleme, sekiz yönde boyutlandırma, küçült/büyüt/kapat, çift tıklama çalışır; Saydam/Düz ve Açık/Koyu anında değişir. Ekran görüntüsü alınır (kişisel veri yok).
- [ ] **Step 5:** Kaydet: `git commit -m "Deneme: kendi başlık çubuğu ve Buzul panelleri"`.

---

### Task 6: Sanal liste ve betiksiz ileti gövdesi

**Files:**
- Create: `spike/ui-spike/src/vlist.rs`, `spike/ui-spike/src/body.rs`, `spike/ui-spike/assets/ornek-ileti.html`
- Modify: `spike/ui-spike/src/main.rs`

**Interfaces:**
- Produces:
  - `vlist.rs`: `pub fn visible_range(scroll_top: f64, viewport_h: f64, row_h: f64, len: usize, overscan: usize) -> std::ops::Range<usize>`; `#[component] pub fn VirtualList(len: usize) -> Element`
  - `body.rs`: `pub const BODY_CSP: &str`; `pub fn wrap_body(html: &str, allow_remote: bool) -> String`; `#[component] pub fn MessageBody(html: String) -> Element`; özel protokol işleyicisi `postaci://cid/<id>` (uygulamadaki gömülü test resmini döndürür)

- [ ] **Step 1: Failing testler:**

```rust
// vlist.rs
#[test] fn range_at_top() { assert_eq!(visible_range(0.0, 760.0, 76.0, 10_000, 5), 0..15); }
#[test] fn range_in_middle() { assert_eq!(visible_range(76.0 * 500.0, 760.0, 76.0, 10_000, 5), 495..515); }
#[test] fn range_clamped_at_end() { assert_eq!(visible_range(76.0 * 9_995.0, 760.0, 76.0, 10_000, 5), 9_990..10_000); }
// body.rs
#[test] fn csp_blocks_scripts_and_remote_by_default() {
    let h = wrap_body("<p>x</p>", false);
    assert!(h.contains("script-src 'none'"));
    assert!(h.contains("img-src postaci: data:"));
    assert!(!h.contains("img-src postaci: data: https:"));
}
#[test] fn csp_allows_remote_images_when_asked() {
    assert!(wrap_body("<p>x</p>", true).contains("img-src postaci: data: https:"));
}
#[test] fn cid_links_rewritten_to_protocol() {
    assert!(wrap_body(r#"<img src="cid:logo">"#, false).contains(r#"src="postaci://cid/logo""#));
}
```

- [ ] **Step 2:** `cargo test -p ui-spike` → FAIL.
- [ ] **Step 3:** Yaz.
  - "Liste" sekmesi: 10.000 uydurma satır, satır yüksekliği mockup'taki `.it` satırının çizilmiş yüksekliği (76 px olarak alın, mockup'ta ölçülüp farklıysa düzeltin), yalnızca görünen aralık ve 5 satır payı DOM'da.
  - Kare/sn ölçeri sayfanın içinde `requestAnimationFrame` sayacıdır, durum satırına yazar. Dioxus `eval` ile bağlanır; ileti gövdesi çerçevesinin içinde değil, uygulama sayfasındadır.
  - "Gövde" sekmesi: `ornek-ileti.html` `<iframe sandbox="allow-popups allow-popups-to-escape-sandbox" srcdoc=…>` içinde gösterilir. Gövdenin `<head>`'ine `BODY_CSP` meta etiketi ve `<base target="_blank">` eklenir.
  - Örnek ileti içeriği: `document.title` değiştiren bir `<script>`, bir `cid:logo` resmi, bir `https://` resmi, bir `https://` bağlantısı, koyu temada okunması zor renkli bir paragraf.
  - Bağlantı tıklaması: Dioxus masaüstünün yeni pencere / gezinme işleyicisiyle yakalanıp `xdg-open` ile açılır. Dioxus bu işleyiciyi açmıyorsa bu bir bulgudur: rapora yazılır, çözüm denenir (ör. wry işleyicisine doğrudan erişim).
- [ ] **Step 4:** `cargo test -p ui-spike` → PASS. Elle denetim:
  - Betik çalışmaz (başlık değişmez).
  - `cid:` resmi görünür; uzak resim görünmez.
  - Bağlantı Windows tarafında değil, WSL'deki `xdg-open` ile açılmaya çalışılır. WSL'de tarayıcı yoksa denemenin başarı ölçüsü işleyicinin çağrılmasıdır; çağrı stdout'a yazılır.
- [ ] **Step 5:** Kaydet: `git commit -m "Deneme: sanal liste ve betiksiz ileti gövdesi"`.

---

### Task 7: Ölçümler, gerçek sunucu denemesi, rapor

**Files:**
- Create: `docs/superpowers/spikes/2026-12-asama-0-sonuclar.md`
- Modify: `docs/superpowers/specs/2026-12-10-postaci-linux-design.md` (yalnızca 4.3 ve 11. bölümdeki karar, raporun sonucuna göre)

**Interfaces:**
- Consumes: Task 4 (`ews-probe`), Task 5–6 (`ui-spike`)

- [ ] **Step 1: Arayüz ölçümleri.** `cargo run -p ui-spike --release` üç kez soğuk açılış. Her biri için şunlar not edilir:
  - `startup_ms`.
  - Buzul sekmesinde boşta RSS.
  - Liste sekmesinde 10.000 satırı hızlı kaydırırken kare/sn, Saydam ve Düz kipte ayrı ayrı.
  - Gövde sekmesi açıkken RSS.
  Bölüm 8'deki hedeflerle bir tabloda karşılaştırılır. WSLg sayılarının yaklaşık olduğu rapora yazılır.
- [ ] **Step 2: Gerçek sunucu.** Kullanıcı kendi terminalinde çalıştırır: `cargo run -p ews-probe --release -- --check-epa`. EWS adresini, kullanıcı adını ve parolayı kendisi girer. Çıktıdaki sayıları ve satırları rapora kullanıcı aktarır, ya da kullanıcının onayıyla terminal çıktısı okunur. Başarısızlıkta sırayla şunlara bakılır:
  - Sertifika: kurum kök sertifikası WSL'e eklenir, yeniden denenir.
  - `ConnectionLost`: bağlantı yönetimi incelenir.
  - Kanal bağlamalı Type3 reddedildiyse `sspi` yerine yedek plan (`curl` crate, `CURLAUTH_NTLM`) aynı akışla denenir ve rapora o da yazılır. Parola yanlışsa yeniden deneme yok; kullanıcıya sorulur.
- [ ] **Step 3: Rapor.** `2026-12-asama-0-sonuclar.md`:
  - Ortam: WSL sürümü, WebKitGTK sürümü, Dioxus sürümü.
  - Ölçüm tablosu.
  - Başlık çubuğu ve boyutlandırma: ne çalıştı, ne çalışmadı.
  - Gövde güvenliği: betik, uzak resim, `cid:`, bağlantı.
  - Sunucu: sürüm, şema, Genişletilmiş Koruma, sertifika.
  - Karar: `postaci-ews` için HTTP yığını (hyper + rustls + sspi, ya da curl) ve gerekçesi.
  - Aşama 1 planına taşınacak notlar.
- [ ] **Step 4:** Tasarım belgesinin 4.3 tablosunda seçilen satırı ve 11. bölümün 2. maddesini rapordaki karara göre güncelle (ör. "reqwest" yerine "hyper", denemede doğrulandı).
- [ ] **Step 5:** Kaydet: `git add docs && git commit -m "Aşama 0 sonuçları ve HTTP/NTLM kararı"`.

---

## Sonraki planlar

Aşama 1–8 için ayrı planlar yazılır: her biri bir öncekinin bitişinden ve bu raporun kararlarından sonra. Böylece EWS katmanı, denemede doğrulanmış HTTP yığınının üstüne kurulur.
