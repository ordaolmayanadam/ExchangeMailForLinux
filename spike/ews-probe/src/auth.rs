//! The HTTP authentication handshake as a pure state machine: no network here.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Scheme {
    Ntlm,
    Negotiate,
    Basic,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Phase {
    Probe,
    SentType1,
    SentType3,
    SentBasic,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Next {
    SendType1(Scheme),
    SendType3 { challenge: Vec<u8> },
    SendBasic,
    Done,
    PasswordRejected,
    ConnectionLost,
    Unexpected(String),
}

use base64::Engine;

/// The scheme name of a `WWW-Authenticate` value ("NTLM", "Negotiate", "Basic"), lower-cased.
fn scheme_name(value: &str) -> String {
    value.split_whitespace().next().unwrap_or_default().to_ascii_lowercase()
}

/// NTLM first, then Negotiate (carrying a raw NTLM token, which IIS accepts), then Basic.
pub fn pick_scheme(www_authenticate: &[&str]) -> Option<Scheme> {
    let has = |name: &str| www_authenticate.iter().any(|v| scheme_name(v) == name);
    if has("ntlm") {
        Some(Scheme::Ntlm)
    } else if has("negotiate") {
        Some(Scheme::Negotiate)
    } else if has("basic") {
        Some(Scheme::Basic)
    } else {
        None
    }
}

/// The base64 token after "NTLM " or "Negotiate ", decoded.
fn challenge(www_authenticate: &[&str]) -> Option<Vec<u8>> {
    www_authenticate.iter().find_map(|v| {
        let mut parts = v.split_whitespace();
        let name = parts.next()?.to_ascii_lowercase();
        let token = parts.next()?;
        if name != "ntlm" && name != "negotiate" {
            return None;
        }
        base64::engine::general_purpose::STANDARD.decode(token).ok()
    })
}

/// What to do after a response. `status` is None when the connection closed instead of answering.
/// Any status but 401 after credentials were sent means authenticated: the body carries the SOAP result.
pub fn next(phase: Phase, status: Option<u16>, www_authenticate: &[&str]) -> Next {
    let Some(status) = status else { return Next::ConnectionLost };
    match (phase, status) {
        (Phase::Probe, 401) => match pick_scheme(www_authenticate) {
            Some(Scheme::Basic) => Next::SendBasic,
            Some(scheme) => Next::SendType1(scheme),
            None => Next::Unexpected("sunucu desteklenen bir kimlik doğrulama yolu sunmadı (NTLM, Negotiate, Basic)".into()),
        },
        (Phase::SentType1, 401) => match challenge(www_authenticate) {
            Some(challenge) => Next::SendType3 { challenge },
            None => Next::Unexpected("sunucu NTLM sorusunu (Type 2) göndermedi".into()),
        },
        (Phase::SentType3 | Phase::SentBasic, 401) => Next::PasswordRejected,
        (_, 401) => Next::Unexpected("beklenmeyen 401".into()),
        (_, 200..=299 | 500) => Next::Done,
        (_, other) => Next::Unexpected(format!("HTTP {other}")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn picks_ntlm_first() {
        assert!(matches!(pick_scheme(&["Negotiate", "NTLM"]), Some(Scheme::Ntlm)));
    }
    #[test]
    fn picks_negotiate_when_ntlm_missing() {
        assert!(matches!(pick_scheme(&["Negotiate"]), Some(Scheme::Negotiate)));
    }
    #[test]
    fn picks_basic_last() {
        assert!(matches!(pick_scheme(&[r#"Basic realm="x""#]), Some(Scheme::Basic)));
    }
    #[test]
    fn probe_401_sends_type1() {
        assert!(matches!(next(Phase::Probe, Some(401), &["NTLM"]), Next::SendType1(Scheme::Ntlm)));
    }
    #[test]
    fn type1_challenge_sends_type3() {
        // "TlRMTVNTUAACAAAA" = base64("NTLMSSP\0\x02\0\0\0")
        assert!(matches!(next(Phase::SentType1, Some(401), &["NTLM TlRMTVNTUAACAAAA"]), Next::SendType3 { .. }));
    }
    #[test]
    fn type3_rejected_stops_without_retry() {
        assert!(matches!(next(Phase::SentType3, Some(401), &["NTLM"]), Next::PasswordRejected));
    }
    #[test]
    fn type3_ok_is_done() {
        assert!(matches!(next(Phase::SentType3, Some(200), &[]), Next::Done));
    }
    #[test]
    fn connection_closed_mid_handshake_is_not_auth_failure() {
        assert!(matches!(next(Phase::SentType1, None, &[]), Next::ConnectionLost));
    }
}
