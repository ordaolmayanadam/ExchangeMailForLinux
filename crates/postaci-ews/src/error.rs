//! What can go wrong. Kinds, not sentences: `postaci-core` turns them into Turkish or English text.

use std::fmt;

#[derive(Debug, Clone, PartialEq)]
pub enum EwsError {
    /// The server answered with an error: a `ResponseClass="Error"` message, a SOAP fault, or an HTTP error with XML.
    Server { code: Option<String>, message: String },
    /// The server refused the credentials. The client sends nothing more after this.
    PasswordRefused,
    /// The server could not be reached (after the retries a read gets).
    Unreachable(Unreachable),
    /// A certificate or TLS protocol problem: trying again would not help, and the network is fine.
    Tls(String),
    /// The answer was not XML.
    UnexpectedResponse { status: u16 },
    /// The SOAP body was empty.
    EmptyResponse,
    /// The answer was XML but lacked a part the operation needs (an item id, a response message, a subscription id).
    Malformed(String),
    /// Autodiscover found no EWS address; one "host: reason" line per address tried.
    AutodiscoverNotFound(Vec<String>),
    /// The request was refused before anything was sent.
    InvalidInput(InputProblem),
}

#[derive(Debug, Clone, PartialEq)]
pub enum Unreachable {
    Lost(String),
    Timeout,
    Gateway(u16),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InputProblem {
    NoRecipients,
    EndBeforeStart,
    InvalidEmail,
    /// A reply or forward without the message it answers.
    MissingReferenceItem,
    /// A contact without a given name or surname.
    NameRequired,
}

impl EwsError {
    /// The EWS response code, if the server gave one.
    pub fn response_code(&self) -> Option<&str> {
        match self {
            EwsError::Server { code, .. } => code.as_deref(),
            _ => None,
        }
    }
}

impl fmt::Display for EwsError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            EwsError::Server { code: Some(c), message } => write!(f, "{c}: {message}"),
            EwsError::Server { code: None, message } => f.write_str(message),
            EwsError::PasswordRefused => f.write_str("password refused"),
            EwsError::Unreachable(Unreachable::Lost(m)) => write!(f, "server unreachable: {m}"),
            EwsError::Unreachable(Unreachable::Timeout) => f.write_str("server did not answer in time"),
            EwsError::Unreachable(Unreachable::Gateway(s)) => write!(f, "gateway error HTTP {s}"),
            EwsError::Tls(m) => write!(f, "TLS: {m}"),
            EwsError::UnexpectedResponse { status } => write!(f, "unexpected response (HTTP {status})"),
            EwsError::EmptyResponse => f.write_str("empty response"),
            EwsError::Malformed(m) => write!(f, "malformed response: {m}"),
            EwsError::AutodiscoverNotFound(lines) => write!(f, "autodiscover found no server: {}", lines.join("; ")),
            EwsError::InvalidInput(p) => write!(f, "invalid input: {p:?}"),
        }
    }
}

impl std::error::Error for EwsError {}
