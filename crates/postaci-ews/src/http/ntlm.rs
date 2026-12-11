//! NTLM messages through the `sspi` crate: Type 1 (negotiate) and Type 3 (authenticate).

use sspi::{
    AuthIdentity, BufferType, ClientRequestFlags, CredentialUse, DataRepresentation, Ntlm, SecurityBuffer,
    SecurityStatus, Sspi, SspiImpl, Username,
};

use super::user::Account;

#[derive(Debug)]
pub struct NtlmError(pub String);

impl<E: std::fmt::Display> From<E> for NtlmError {
    fn from(e: E) -> Self {
        NtlmError(e.to_string())
    }
}

pub struct NtlmClient {
    ntlm: Ntlm,
    credentials: <Ntlm as SspiImpl>::CredentialsHandle,
}

const TARGET: &str = "HTTP";

impl NtlmClient {
    pub fn new(account: &Account, password: &str) -> Result<Self, NtlmError> {
        let username = match &account.domain {
            Some(domain) => Username::new(&account.user, Some(domain))?,
            None => Username::parse(&account.user)?,
        };
        let identity = AuthIdentity { username, password: password.to_string().into() };
        let mut ntlm = Ntlm::new();
        let credentials = ntlm
            .acquire_credentials_handle()
            .with_credential_use(CredentialUse::Outbound)
            .with_auth_data(&identity)
            .execute(&mut ntlm)?
            .credentials_handle;
        Ok(NtlmClient { ntlm, credentials })
    }

    /// The NEGOTIATE message.
    pub fn type1(&mut self) -> Result<Vec<u8>, NtlmError> {
        let mut output = vec![SecurityBuffer::new(Vec::new(), BufferType::Token)];
        let mut builder = self
            .ntlm
            .initialize_security_context()
            .with_credentials_handle(&mut self.credentials)
            .with_context_requirements(ClientRequestFlags::ALLOCATE_MEMORY)
            .with_target_data_representation(DataRepresentation::Native)
            .with_target_name(TARGET)
            .with_output(&mut output);
        self.ntlm.initialize_security_context_impl(&mut builder)?.resolve_to_result()?;
        Ok(std::mem::take(&mut output[0].buffer))
    }

    /// The AUTHENTICATE message for the server's CHALLENGE, with the channel binding
    /// (`cbt::tls_server_end_point`) when one is given.
    pub fn type3(&mut self, challenge: &[u8], channel_binding: Option<&[u8]>) -> Result<Vec<u8>, NtlmError> {
        if let Some(token) = channel_binding {
            self.ntlm.set_channel_bindings(token);
        }
        let mut input = vec![SecurityBuffer::new(challenge.to_vec(), BufferType::Token)];
        let mut output = vec![SecurityBuffer::new(Vec::new(), BufferType::Token)];
        let mut builder = self
            .ntlm
            .initialize_security_context()
            .with_credentials_handle(&mut self.credentials)
            .with_context_requirements(ClientRequestFlags::ALLOCATE_MEMORY)
            .with_target_data_representation(DataRepresentation::Native)
            .with_target_name(TARGET)
            .with_input(&mut input)
            .with_output(&mut output);
        let result = self.ntlm.initialize_security_context_impl(&mut builder)?.resolve_to_result()?;
        if [SecurityStatus::CompleteAndContinue, SecurityStatus::CompleteNeeded].contains(&result.status) {
            self.ntlm.complete_auth_token(&mut output)?;
        }
        Ok(std::mem::take(&mut output[0].buffer))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::http::user::parse_username;

    #[test]
    fn type1_is_ntlmssp_negotiate() {
        let mut c = NtlmClient::new(&parse_username(r"D\u"), "p").unwrap();
        let t1 = c.type1().unwrap();
        assert_eq!(&t1[..12], b"NTLMSSP\0\x01\0\0\0");
    }
}
