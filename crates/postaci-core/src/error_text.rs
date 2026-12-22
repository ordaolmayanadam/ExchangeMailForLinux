//! What an error says to the user: the Windows version's texts for the same failures (its `EwsException` messages).

use crate::strings::{fmt, text, S};
pub use postaci_ews::EwsError;
use postaci_ews::{InputProblem, Unreachable};

/// The text for an error, in the interface language.
/// The error's kind for the diagnostics log ("Unreachable", "Server"): never its text, which may name mail.
/// A server error also names the EWS response code ("Server ErrorInvalidAttachmentId"), a fixed name; a code that is
/// not one (anything but letters and digits) is left out. An answer that was not EWS's names its HTTP status.
pub fn kind(e: &EwsError) -> String {
    match e.response_code().filter(|c| !c.is_empty() && c.len() <= 64 && c.chars().all(|ch| ch.is_ascii_alphanumeric())) {
        Some(code) => format!("Server {code}"),
        None => match e {
            EwsError::UnexpectedResponse { status } => format!("UnexpectedResponse({status})"),
            _ => simple_kind(e).to_owned(),
        },
    }
}

fn simple_kind(e: &EwsError) -> &'static str {
    match e {
        EwsError::Server { .. } => "Server",
        EwsError::PasswordRefused => "PasswordRefused",
        EwsError::Unreachable(_) => "Unreachable",
        EwsError::Tls(_) => "Tls",
        EwsError::UnexpectedResponse { .. } => "UnexpectedResponse",
        EwsError::EmptyResponse => "EmptyResponse",
        EwsError::Malformed(_) => "Malformed",
        EwsError::AutodiscoverNotFound(_) => "AutodiscoverNotFound",
        EwsError::InvalidInput(_) => "InvalidInput",
    }
}

pub fn describe(e: &EwsError) -> String {
    match e {
        EwsError::Server { code, message } => {
            if !message.trim().is_empty() {
                message.clone()
            } else if let Some(c) = code.as_deref().filter(|c| !c.trim().is_empty()) {
                c.to_owned()
            } else {
                text(S::Ews_UnknownError).to_owned()
            }
        }
        EwsError::PasswordRefused => text(S::Ews_AuthFailed).to_owned(),
        EwsError::Unreachable(Unreachable::Lost(m)) | EwsError::Tls(m) => fmt(S::Ews_ServerUnreachable, &[m]),
        EwsError::Unreachable(Unreachable::Timeout) => text(S::Ews_Timeout).to_owned(),
        EwsError::Unreachable(Unreachable::Gateway(status)) => {
            fmt(S::Ews_ServerUnreachable, &[&format!("HTTP {status} {}", reason(*status)).trim_end()])
        }
        EwsError::UnexpectedResponse { status } => fmt(S::Ews_UnexpectedResponse, &[status, &reason(*status)]),
        EwsError::EmptyResponse => text(S::Ews_EmptyResponse).to_owned(),
        EwsError::Malformed(_) => text(S::Ews_NoResponseMessage).to_owned(),
        EwsError::AutodiscoverNotFound(lines) => {
            let mut t = text(S::Autodiscover_NotFound).to_owned();
            for line in lines {
                t.push('\n');
                t.push_str(line);
            }
            t
        }
        EwsError::InvalidInput(p) => text(match p {
            InputProblem::NoRecipients => S::Ews_RecipientRequired,
            InputProblem::EndBeforeStart => S::Common_EndBeforeStart,
            InputProblem::InvalidEmail => S::Common_InvalidEmail,
            InputProblem::MissingReferenceItem => S::Ews_ReferenceItemRequired,
            InputProblem::NameRequired => S::Contacts_NameRequired,
        })
        .to_owned(),
    }
}

/// The status line's words .NET shows after the number ("Not Found").
fn reason(status: u16) -> &'static str {
    match status {
        400 => "Bad Request",
        401 => "Unauthorized",
        403 => "Forbidden",
        404 => "Not Found",
        405 => "Method Not Allowed",
        408 => "Request Timeout",
        411 => "Length Required",
        413 => "Request Entity Too Large",
        429 => "Too Many Requests",
        440 => "Login Timeout",
        500 => "Internal Server Error",
        501 => "Not Implemented",
        502 => "Bad Gateway",
        503 => "Service Unavailable",
        504 => "Gateway Timeout",
        _ => "",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use postaci_ews::{InputProblem, Unreachable};

    #[test]
    fn the_log_names_the_servers_code_but_nothing_else_it_said() {
        let server = |code: Option<&str>| EwsError::Server { code: code.map(str::to_owned), message: "Ayşe'nin eki geçersiz".into() };
        assert_eq!(kind(&server(Some("ErrorInvalidAttachmentId"))), "Server ErrorInvalidAttachmentId");
        assert_eq!(kind(&server(None)), "Server");
        assert_eq!(kind(&server(Some("Ayşe <a@b> eki"))), "Server", "only a code's letters and digits");
        assert_eq!(kind(&server(Some(&"E".repeat(65)))), "Server");
        assert_eq!(kind(&EwsError::PasswordRefused), "PasswordRefused");
    }

    #[test]
    fn the_log_names_an_unexpected_answers_http_status() {
        assert_eq!(kind(&EwsError::UnexpectedResponse { status: 401 }), "UnexpectedResponse(401)");
    }

    #[test]
    fn refused_password_text_matches_windows() {
        assert_eq!(describe(&EwsError::PasswordRefused), "Kimlik doğrulama başarısız. Kullanıcı adı ve parolayı kontrol edin.");
    }

    #[test]
    fn connection_texts_match_windows() {
        assert_eq!(
            describe(&EwsError::Unreachable(Unreachable::Lost("Connection reset".into()))),
            "Sunucuya ulaşılamadı: Connection reset"
        );
        assert_eq!(describe(&EwsError::Unreachable(Unreachable::Timeout)), "Sunucu zamanında yanıt vermedi.");
        assert_eq!(describe(&EwsError::Unreachable(Unreachable::Gateway(503))), "Sunucuya ulaşılamadı: HTTP 503 Service Unavailable");
        assert_eq!(describe(&EwsError::Tls("UnknownIssuer".into())), "Sunucuya ulaşılamadı: UnknownIssuer");
    }

    #[test]
    fn response_texts_match_windows() {
        assert_eq!(
            describe(&EwsError::UnexpectedResponse { status: 404 }),
            "Sunucudan beklenmeyen yanıt alındı (HTTP 404 Not Found). EWS adresini kontrol edin."
        );
        assert_eq!(describe(&EwsError::EmptyResponse), "Boş SOAP yanıtı alındı.");
        assert_eq!(describe(&EwsError::Malformed("no ItemId".into())), "Yanıtta ResponseMessage yok.");
        assert_eq!(
            describe(&EwsError::Server { code: Some("ErrorItemNotFound".into()), message: "The item was not found.".into() }),
            "The item was not found."
        );
        assert_eq!(describe(&EwsError::Server { code: Some("ErrorX".into()), message: " ".into() }), "ErrorX");
        assert_eq!(describe(&EwsError::Server { code: None, message: String::new() }), "Bilinmeyen EWS hatası");
    }

    #[test]
    fn autodiscover_not_found_lists_what_each_address_said() {
        let text = describe(&EwsError::AutodiscoverNotFound(vec!["autodiscover.b.example: HTTP 404".into()]));
        assert!(text.starts_with("Autodiscover EWS adresini bulamadı."), "{text}");
        assert!(text.ends_with("\nautodiscover.b.example: HTTP 404"), "{text}");
    }

    #[test]
    fn input_problems_have_their_own_texts() {
        for (p, text) in [
            (InputProblem::NoRecipients, "En az bir alıcı gerekli."),
            (InputProblem::InvalidEmail, "Geçerli bir e-posta adresi girin."),
            (InputProblem::MissingReferenceItem, "Yanıt ve iletme için ReferenceItemId gerekli."),
        ] {
            assert_eq!(describe(&EwsError::InvalidInput(p)), text);
        }
        assert!(!describe(&EwsError::InvalidInput(InputProblem::EndBeforeStart)).is_empty());
        assert!(!describe(&EwsError::InvalidInput(InputProblem::NameRequired)).is_empty());
    }
}
