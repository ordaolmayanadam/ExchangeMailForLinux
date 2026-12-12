//! The demo's sign-in without a network (C# `DemoLoginHandler`): Autodiscover finds the demo server for the demo
//! mailbox's own domain (autodiscover.<domain>) and no server for any other; the password "yanlis" or "wrong" is
//! refused; every step takes a moment, so the steps on the sign-in page can be seen. After signing in, requests go to
//! the [`DemoTransport`].

use crate::transport::{DemoOptions, DemoTransport, EWS_URL};
use async_trait::async_trait;
use postaci_core::login::{Credentials, TransportFactory};
use postaci_ews::transport::{HttpRequest, HttpResponse, StreamingResponse, Transport, TransportError};
use secrecy::ExposeSecret;
use std::sync::Arc;
use std::time::Duration;

/// How long each sign-in step takes.
pub const STEP_TIME: Duration = Duration::from_millis(1500);

/// Passwords the demo refuses, to show the sign-in page's error.
const REFUSED: [&str; 2] = ["yanlis", "wrong"];

/// Makes the sign-in page's transports for the demo mailbox (`--demo-login`).
pub struct DemoLogin {
    demo: DemoTransport,
    options: DemoOptions,
}

impl DemoLogin {
    pub fn new(demo: DemoTransport, options: DemoOptions) -> DemoLogin {
        DemoLogin { demo, options }
    }
}

impl TransportFactory for DemoLogin {
    fn create(&self, creds: Credentials) -> Result<Arc<dyn Transport>, TransportError> {
        let refused = REFUSED.contains(&creds.password.expose_secret());
        let domain = self.demo.mailbox().me.address.rsplit_once('@').map(|(_, d)| d.to_owned()).unwrap_or_default();
        Ok(Arc::new(LoginTransport { inner: self.demo.transport(&self.options), refused, domain }))
    }
}

struct LoginTransport {
    inner: Arc<dyn Transport>,
    refused: bool,
    domain: String,
}

impl LoginTransport {
    fn unauthorized() -> HttpResponse {
        HttpResponse { status: 401, headers: Vec::new(), body: Vec::new() }
    }

    fn no_host(host: &str) -> TransportError {
        TransportError::Lost(format!("No such host is known. ({host}:443)"))
    }
}

#[async_trait]
impl Transport for LoginTransport {
    async fn post(&self, request: HttpRequest) -> Result<HttpResponse, TransportError> {
        let host = request.url.host_str().unwrap_or_default().to_owned();
        if request.url.path().eq_ignore_ascii_case("/autodiscover/autodiscover.xml") {
            if host != format!("autodiscover.{}", self.domain) {
                return Err(Self::no_host(&host));
            }
            tokio::time::sleep(STEP_TIME).await;
            if self.refused {
                return Ok(Self::unauthorized());
            }
            let body = format!(
                "<Autodiscover xmlns=\"http://schemas.microsoft.com/exchange/autodiscover/responseschema/2006\">\
                 <Response xmlns=\"http://schemas.microsoft.com/exchange/autodiscover/outlook/responseschema/2006a\">\
                 <Account><AccountType>email</AccountType><Action>settings</Action>\
                 <Protocol><Type>EXPR</Type><EwsUrl>{EWS_URL}</EwsUrl></Protocol></Account></Response></Autodiscover>"
            );
            return Ok(HttpResponse { status: 200, headers: Vec::new(), body: body.into_bytes() });
        }
        if request.url.as_str() != EWS_URL {
            return Err(Self::no_host(&host));
        }
        if self.refused {
            return Ok(Self::unauthorized());
        }
        self.inner.post(request).await
    }

    async fn post_streaming(&self, request: HttpRequest) -> Result<StreamingResponse, TransportError> {
        if request.url.as_str() != EWS_URL {
            return Err(Self::no_host(request.url.host_str().unwrap_or_default()));
        }
        if self.refused {
            let (_, chunks) = tokio::sync::mpsc::channel(1);
            return Ok(StreamingResponse { status: 401, chunks });
        }
        self.inner.post_streaming(request).await
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::{Local, TimeZone};
    use postaci_core::strings::Lang;
    use postaci_ews::autodiscover::discover_ews_url;
    use postaci_ews::{ClientOptions, EwsClient, EwsError};
    use secrecy::SecretString;

    fn login() -> DemoLogin {
        let mailbox = crate::DemoMailbox::new(Lang::Tr, Local.with_ymd_and_hms(2026, 10, 28, 10, 0, 0).unwrap());
        DemoLogin::new(DemoTransport::new(mailbox), DemoOptions::default())
    }

    fn creds(password: &str) -> Credentials {
        Credentials { user: "deniz.kaya@kuzeylojistik.example".into(), password: SecretString::from(password.to_owned()) }
    }

    #[tokio::test(start_paused = true)]
    async fn the_demo_server_is_found_for_its_own_domain_and_signs_in() {
        let transport = login().create(creds("parola")).unwrap();
        let started = tokio::time::Instant::now();
        let url = discover_ews_url("deniz.kaya@kuzeylojistik.example", transport.clone()).await.unwrap();
        assert_eq!(url.as_str(), EWS_URL);
        assert!(started.elapsed() >= STEP_TIME); // the step can be seen
        let client = EwsClient::new(url, transport, ClientOptions::default());
        assert!(!client.find_items("inbox", 0, 5, None).await.unwrap().items.is_empty());
    }

    #[tokio::test(start_paused = true)]
    async fn the_wrong_password_is_refused() {
        for password in ["yanlis", "wrong"] {
            let transport = login().create(creds(password)).unwrap();
            assert_eq!(discover_ews_url("deniz.kaya@kuzeylojistik.example", transport.clone()).await, Err(EwsError::PasswordRefused));
            let client = EwsClient::new(EWS_URL.parse().unwrap(), transport, ClientOptions::default());
            assert_eq!(client.find_items("inbox", 0, 5, None).await.unwrap_err(), EwsError::PasswordRefused);
        }
    }

    #[tokio::test(start_paused = true)]
    async fn no_server_is_found_for_another_domain() {
        let transport = login().create(creds("parola")).unwrap();
        assert!(matches!(discover_ews_url("ali@baska.example", transport.clone()).await, Err(EwsError::AutodiscoverNotFound(_))));
        let client = EwsClient::new("https://mail.baska.example/EWS/Exchange.asmx".parse().unwrap(), transport, ClientOptions::default());
        assert!(matches!(client.find_items("inbox", 0, 5, None).await, Err(EwsError::Unreachable(_))));
    }
}
