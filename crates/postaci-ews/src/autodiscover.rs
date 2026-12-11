//! POX Autodiscover for on-premises Exchange: finds the EWS URL from an e-mail address. The Windows version's
//! `Autodiscover.cs`. The transport carries the credentials and never follows HTTP redirects; this does, to https only.

use std::collections::VecDeque;
use std::sync::Arc;
use std::time::Duration;

use url::Url;

use crate::error::{EwsError, InputProblem};
use crate::transport::{HttpRequest, Transport, TransportError};
use crate::xml::{self, ns, El};

const MAX_REDIRECTS: usize = 5;
const TIMEOUT: Duration = Duration::from_secs(20);

/// What one Autodiscover answer says.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum AutodiscoverResult {
    EwsUrl(Url),
    RedirectAddress(String),
    RedirectUrl(Url),
    /// No address: the server's message, if it gave one.
    Error(Option<String>),
}

fn candidate_urls(email: &str) -> Result<VecDeque<Url>, EwsError> {
    let invalid = || EwsError::InvalidInput(InputProblem::InvalidEmail);
    let at = email.rfind('@').ok_or_else(invalid)?;
    let domain = &email[at + 1..];
    if domain.is_empty() {
        return Err(invalid());
    }
    [format!("https://autodiscover.{domain}/autodiscover/autodiscover.xml"), format!("https://{domain}/autodiscover/autodiscover.xml")]
        .into_iter()
        .map(|u| u.parse::<Url>().map_err(|_| invalid()))
        .collect()
}

/// The host is the address's domain or one of its subdomains: the only places the credentials may go after a redirect
/// (an HTTP 3xx or a redirectUrl can name any host, and the second candidate is often a web site run by someone else).
fn within_domain(url: &Url, email: &str) -> bool {
    let domain = email.rsplit_once('@').map(|(_, d)| d.trim().to_ascii_lowercase()).unwrap_or_default();
    let host = url.host_str().unwrap_or_default().to_ascii_lowercase();
    !domain.is_empty() && (host == domain || host.strip_suffix(&domain).is_some_and(|rest| rest.ends_with('.')))
}

fn https_only(url: Url) -> Option<Url> {
    (url.scheme() == "https").then_some(url)
}

pub(crate) fn parse_autodiscover(bytes: &[u8]) -> AutodiscoverResult {
    let Ok(doc) = xml::parse(bytes) else { return AutodiscoverResult::Error(Some("the response is not XML".into())) };
    let descendants = doc.descendants();
    let Some(account) = descendants.iter().find(|e| e.is(ns::AUTOD_RESP, "Account")) else {
        return AutodiscoverResult::Error(descendants.iter().find(|e| e.local() == "Message").map(|e| e.value()));
    };
    let value = |el: &El, name: &str| el.child_value(ns::AUTOD_RESP, name);
    match value(account, "Action").as_deref() {
        Some("redirectAddr") => {
            if let Some(address) = value(account, "RedirectAddr").filter(|a| !a.trim().is_empty()) {
                return AutodiscoverResult::RedirectAddress(address.trim().to_owned());
            }
        }
        Some("redirectUrl") => {
            if let Some(url) = value(account, "RedirectUrl").and_then(|u| u.trim().parse::<Url>().ok()).and_then(https_only) {
                return AutodiscoverResult::RedirectUrl(url);
            }
        }
        _ => {}
    }
    // Prefer the internal endpoint (EXCH), then the external one (EXPR).
    let protocols: Vec<&El> = account.all(ns::AUTOD_RESP, "Protocol").collect();
    for kind in ["EXCH", "EXPR", "WEB"] {
        let ews = protocols
            .iter()
            .filter(|p| value(p, "Type").as_deref() == Some(kind))
            .filter_map(|p| value(p, "EwsUrl"))
            .find(|u| !u.trim().is_empty());
        if let Some(url) = ews.and_then(|u| u.trim().parse::<Url>().ok()) {
            return AutodiscoverResult::EwsUrl(url);
        }
    }
    AutodiscoverResult::Error(Some("the response has no EWS address".into()))
}

/// What one request to a candidate gave.
enum Answer {
    Result(AutodiscoverResult),
    /// An HTTP redirect to this address.
    Moved(Url),
}

enum Failure {
    PasswordRefused,
    /// What went wrong, for the error list.
    Other(String),
}

async fn query(transport: &dyn Transport, url: &Url, email: &str) -> Result<Answer, Failure> {
    let request = El::new(ns::AUTOD_REQ, "Autodiscover").child(
        El::new(ns::AUTOD_REQ, "Request")
            .child(El::new(ns::AUTOD_REQ, "EMailAddress").text(email))
            .child(El::new(ns::AUTOD_REQ, "AcceptableResponseSchema").text(ns::AUTOD_RESP)),
    );
    let req = HttpRequest {
        url: url.clone(),
        headers: vec![
            ("Content-Type".to_owned(), "text/xml; charset=utf-8".to_owned()),
            ("User-Agent".to_owned(), "Postaci/1.0".to_owned()),
        ],
        body: xml::to_xml(&request),
    };
    let response = match tokio::time::timeout(TIMEOUT, transport.post(req)).await {
        Err(_) => return Err(Failure::Other("no answer in time".into())),
        Ok(Err(TransportError::Lost(m) | TransportError::Tls(m))) => return Err(Failure::Other(m)),
        Ok(Ok(r)) => r,
    };
    if response.status == 401 {
        return Err(Failure::PasswordRefused);
    }
    if matches!(response.status, 301 | 302 | 303 | 307 | 308) {
        let location = response.headers.iter().find(|(k, _)| k.eq_ignore_ascii_case("Location")).map(|(_, v)| v.as_str());
        return match location.and_then(|l| url.join(l).ok()).and_then(https_only) {
            Some(target) => Ok(Answer::Moved(target)),
            None => Err(Failure::Other(format!("HTTP {}: redirect to an address that is not https", response.status))),
        };
    }
    if !(200..300).contains(&response.status) {
        return Err(Failure::Other(format!("HTTP {}", response.status)));
    }
    Ok(Answer::Result(parse_autodiscover(&response.body)))
}

/// Finds the EWS URL for `email`, asking through `transport` (which carries the credentials). Tries
/// autodiscover.<domain> and then <domain>, follows address redirects, and https redirects within the address's domain (at most five), and stops at the first
/// refused password. When nothing is found, the error lists what each host said, one line each.
pub async fn discover_ews_url(email: &str, transport: Arc<dyn Transport>) -> Result<Url, EwsError> {
    let mut current_email = email.trim().to_owned();
    let mut queue = candidate_urls(&current_email)?;
    let mut errors: Vec<String> = Vec::new();
    let mut redirects = 0;
    while redirects <= MAX_REDIRECTS {
        let Some(url) = queue.pop_front() else { break };
        let host = url.host_str().unwrap_or_default().to_owned();
        let answer = match query(transport.as_ref(), &url, &current_email).await {
            Ok(a) => a,
            // A refused password: asking elsewhere would only risk locking the account.
            Err(Failure::PasswordRefused) => return Err(EwsError::PasswordRefused),
            Err(Failure::Other(e)) => {
                errors.push(format!("{host}: {e}"));
                continue;
            }
        };
        match answer {
            Answer::Result(AutodiscoverResult::EwsUrl(ews)) => return Ok(ews),
            Answer::Result(AutodiscoverResult::RedirectAddress(address)) => {
                redirects += 1;
                queue = candidate_urls(&address)?;
                current_email = address;
            }
            Answer::Result(AutodiscoverResult::RedirectUrl(target)) | Answer::Moved(target) if !within_domain(&target, &current_email) => {
                errors.push(format!("{host}: redirect to another domain is not followed"));
            }
            Answer::Result(AutodiscoverResult::RedirectUrl(target)) | Answer::Moved(target) => {
                redirects += 1;
                queue = VecDeque::from([target]);
            }
            Answer::Result(AutodiscoverResult::Error(message)) => {
                errors.push(format!("{host}: {}", message.unwrap_or_else(|| "the response has no EWS address".into())));
            }
        }
    }
    Err(EwsError::AutodiscoverNotFound(errors))
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use super::*;
    use crate::fake::{FakeEwsServer, FakeReply};
    use crate::transport::TransportError;
    use crate::{EwsError, InputProblem};

    const AD1: &str = "https://autodiscover.sirket.com/autodiscover/autodiscover.xml";
    const AD2: &str = "https://sirket.com/autodiscover/autodiscover.xml";

    fn settings(ews: &str) -> String {
        format!(
            r#"<Autodiscover xmlns="http://schemas.microsoft.com/exchange/autodiscover/responseschema/2006">
              <Response xmlns="http://schemas.microsoft.com/exchange/autodiscover/outlook/responseschema/2006a">
                <Account><AccountType>email</AccountType><Action>settings</Action>
                  <Protocol><Type>EXPR</Type><EwsUrl>{ews}</EwsUrl></Protocol>
                </Account>
              </Response>
            </Autodiscover>"#
        )
    }

    fn account(inner: &str) -> String {
        format!(
            r#"<Autodiscover xmlns="http://schemas.microsoft.com/exchange/autodiscover/responseschema/2006">
              <Response xmlns="http://schemas.microsoft.com/exchange/autodiscover/outlook/responseschema/2006a"><Account>{inner}</Account></Response>
            </Autodiscover>"#
        )
    }

    async fn discover(server: &FakeEwsServer, email: &str) -> Result<url::Url, EwsError> {
        discover_ews_url(email, Arc::new(server.clone())).await
    }

    #[test]
    fn autodiscover_prefers_internal_ews_url() {
        let result = parse_autodiscover(
            br#"<Autodiscover xmlns="http://schemas.microsoft.com/exchange/autodiscover/responseschema/2006">
              <Response xmlns="http://schemas.microsoft.com/exchange/autodiscover/outlook/responseschema/2006a">
                <Account><AccountType>email</AccountType><Action>settings</Action>
                  <Protocol><Type>EXPR</Type><EwsUrl>https://mail.sirket.com/EWS/Exchange.asmx</EwsUrl></Protocol>
                  <Protocol><Type>EXCH</Type><EwsUrl>https://exch01.sirket.local/EWS/Exchange.asmx</EwsUrl></Protocol>
                </Account>
              </Response>
            </Autodiscover>"#,
        );
        assert_eq!(result, AutodiscoverResult::EwsUrl("https://exch01.sirket.local/EWS/Exchange.asmx".parse().unwrap()));
    }

    #[test]
    fn autodiscover_reports_address_redirect() {
        let result = parse_autodiscover(account("<Action>redirectAddr</Action><RedirectAddr>ali@yeni.sirket.com</RedirectAddr>").as_bytes());
        assert_eq!(result, AutodiscoverResult::RedirectAddress("ali@yeni.sirket.com".into()));
    }

    #[test]
    fn an_error_response_carries_its_message() {
        let result = parse_autodiscover(
            br#"<Autodiscover xmlns="http://schemas.microsoft.com/exchange/autodiscover/responseschema/2006"><Response><Error><ErrorCode>500</ErrorCode><Message>The e-mail address cannot be found.</Message></Error></Response></Autodiscover>"#,
        );
        assert_eq!(result, AutodiscoverResult::Error(Some("The e-mail address cannot be found.".into())));
    }

    #[tokio::test]
    async fn finds_the_ews_url_at_the_first_candidate_and_asks_with_the_address() {
        let server = FakeEwsServer::new();
        server.on_url(AD1, FakeReply::Status(200, settings("https://mail.sirket.com/EWS/Exchange.asmx")));
        let url = discover(&server, " ali@sirket.com ").await.unwrap();
        assert_eq!(url.as_str(), "https://mail.sirket.com/EWS/Exchange.asmx");
        assert_eq!(server.urls(), [AD1]);
        let body = crate::xml::parse(server.url_bodies()[0].as_bytes()).unwrap();
        let req = body.get(crate::xml::ns::AUTOD_REQ, "Request").unwrap();
        assert_eq!(req.child_value(crate::xml::ns::AUTOD_REQ, "EMailAddress").as_deref(), Some("ali@sirket.com"));
        assert_eq!(req.child_value(crate::xml::ns::AUTOD_REQ, "AcceptableResponseSchema").as_deref(), Some(crate::xml::ns::AUTOD_RESP));
    }

    #[tokio::test]
    async fn autodiscover_tries_both_candidates_then_reports_hosts() {
        let server = FakeEwsServer::new();
        server.on_url(AD1, FakeReply::Error(TransportError::Lost("bağlantı reddedildi".into())));
        server.on_url(AD2, FakeReply::Status(404, String::new()));
        let Err(EwsError::AutodiscoverNotFound(lines)) = discover(&server, "ali@sirket.com").await else { panic!("not found expected") };
        assert_eq!(lines.len(), 2);
        assert!(lines[0].starts_with("autodiscover.sirket.com: "), "{lines:?}");
        assert!(lines[0].contains("bağlantı reddedildi"));
        assert!(lines[1].starts_with("sirket.com: "), "{lines:?}");
        assert!(lines[1].contains("404"));
    }

    #[tokio::test]
    async fn autodiscover_stops_at_first_401() {
        let server = FakeEwsServer::new();
        server.on_url(AD1, FakeReply::Status(401, String::new()));
        assert_eq!(discover(&server, "ali@sirket.com").await, Err(EwsError::PasswordRefused));
        assert_eq!(server.urls().len(), 1);
    }

    #[tokio::test]
    async fn autodiscover_follows_address_redirect_and_https_url_redirect_only() {
        let server = FakeEwsServer::new();
        server.on_url(AD1, FakeReply::Status(200, account("<Action>redirectAddr</Action><RedirectAddr>ali@yeni.example</RedirectAddr>")));
        server.on_url(
            "https://autodiscover.yeni.example/autodiscover/autodiscover.xml",
            FakeReply::Status(200, account("<Action>redirectUrl</Action><RedirectUrl>https://ad.yeni.example/autodiscover/autodiscover.xml</RedirectUrl>")),
        );
        server.on_url(
            "https://ad.yeni.example/autodiscover/autodiscover.xml",
            FakeReply::Status(200, settings("https://mail.yeni.example/EWS/Exchange.asmx")),
        );
        let url = discover(&server, "ali@sirket.com").await.unwrap();
        assert_eq!(url.as_str(), "https://mail.yeni.example/EWS/Exchange.asmx");
        assert!(server.url_bodies()[1].contains("ali@yeni.example"));

        // A redirect to plain http is not followed: the response counts as one without an address.
        let server = FakeEwsServer::new();
        server.on_url(
            AD1,
            FakeReply::Status(200, account("<Action>redirectUrl</Action><RedirectUrl>http://ad.sirket.com/autodiscover/autodiscover.xml</RedirectUrl>")),
        );
        server.on_url(AD2, FakeReply::Status(404, String::new()));
        assert!(matches!(discover(&server, "ali@sirket.com").await, Err(EwsError::AutodiscoverNotFound(_))));
        assert_eq!(server.urls(), [AD1, AD2]);
    }

    #[tokio::test]
    async fn an_http_redirect_is_followed_only_to_https() {
        let server = FakeEwsServer::new();
        server.on_url(AD1, FakeReply::Redirect(302, "https://ad.sirket.com/autodiscover/autodiscover.xml".into()));
        server.on_url("https://ad.sirket.com/autodiscover/autodiscover.xml", FakeReply::Status(200, settings("https://mail.sirket.com/EWS/Exchange.asmx")));
        assert_eq!(discover(&server, "ali@sirket.com").await.unwrap().as_str(), "https://mail.sirket.com/EWS/Exchange.asmx");

        let server = FakeEwsServer::new();
        server.on_url(AD1, FakeReply::Redirect(301, "http://ad.sirket.com/autodiscover/autodiscover.xml".into()));
        server.on_url(AD2, FakeReply::Status(404, String::new()));
        let Err(EwsError::AutodiscoverNotFound(lines)) = discover(&server, "ali@sirket.com").await else { panic!("not found expected") };
        assert!(lines[0].starts_with("autodiscover.sirket.com: "));
        assert_eq!(server.urls(), [AD1, AD2]);
    }

    #[tokio::test]
    async fn a_redirect_to_another_domain_is_not_followed_so_the_password_stays_home() {
        // A 3xx from the second candidate (often the company web site) or a redirectUrl may name any host; the password
        // goes only to the address's own domain and its subdomains.
        for target in [
            "https://kotu.example/autodiscover/autodiscover.xml",
            "https://kotusirket.com/autodiscover/autodiscover.xml",
            "https://sirket.com.kotu.example/autodiscover/autodiscover.xml",
        ] {
            for redirect_url in [false, true] {
                let server = FakeEwsServer::new();
                let reply = if redirect_url {
                    FakeReply::Status(200, account(&format!("<Action>redirectUrl</Action><RedirectUrl>{target}</RedirectUrl>")))
                } else {
                    FakeReply::Redirect(302, target.into())
                };
                server.on_url(AD1, reply);
                server.on_url(AD2, FakeReply::Status(404, String::new()));
                let Err(EwsError::AutodiscoverNotFound(lines)) = discover(&server, "ali@sirket.com").await else {
                    panic!("{target} was followed");
                };
                assert_eq!(server.urls(), [AD1, AD2], "{target}");
                assert!(lines[0].starts_with("autodiscover.sirket.com: "), "{lines:?}");
            }
        }
    }

    #[tokio::test]
    async fn a_redirect_within_the_domain_is_followed() {
        let server = FakeEwsServer::new();
        server.on_url(AD1, FakeReply::Redirect(302, AD2.into()));
        server.on_url(AD2, FakeReply::Status(200, settings("https://mail.sirket.com/EWS/Exchange.asmx")));
        assert!(discover(&server, "ALI@Sirket.COM").await.is_ok());
    }

    #[tokio::test]
    async fn redirects_stop_after_five() {
        let server = FakeEwsServer::new();
        let hop = |n: u32| format!("https://ad{n}.sirket.com/autodiscover/autodiscover.xml");
        server.on_url(AD1, FakeReply::Redirect(302, hop(1)));
        for n in 1..=6 {
            server.on_url(&hop(n), FakeReply::Redirect(302, hop(n + 1)));
        }
        assert!(matches!(discover(&server, "ali@sirket.com").await, Err(EwsError::AutodiscoverNotFound(_))));
        assert_eq!(server.urls().len(), 6); // the first answer and five redirects
    }

    #[tokio::test]
    async fn autodiscover_rejects_address_without_domain() {
        let server = FakeEwsServer::new();
        assert_eq!(discover(&server, "ali@").await, Err(EwsError::InvalidInput(InputProblem::InvalidEmail)));
        assert_eq!(discover(&server, "ali").await, Err(EwsError::InvalidInput(InputProblem::InvalidEmail)));
        assert!(server.urls().is_empty());
    }
}
