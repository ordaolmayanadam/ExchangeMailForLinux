//! Channel binding for Extended Protection: RFC 5929 `tls-server-end-point`.

use sha2::{Digest, Sha256, Sha384, Sha512};

const PREFIX: &[u8] = b"tls-server-end-point:";

/// "tls-server-end-point:" followed by the certificate's hash. The hash is the one in the
/// certificate's signature algorithm, except that MD5 and SHA-1 become SHA-256 (RFC 5929 4.1).
/// A certificate that cannot be parsed is hashed with SHA-256.
pub fn tls_server_end_point(cert_der: &[u8]) -> Vec<u8> {
    let oid = x509_parser::parse_x509_certificate(cert_der)
        .map(|(_, c)| c.signature_algorithm.algorithm.to_id_string())
        .unwrap_or_default();
    let hash: Vec<u8> = match oid.as_str() {
        // ecdsa-with-SHA384, sha384WithRSAEncryption
        "1.2.840.10045.4.3.3" | "1.2.840.113549.1.1.12" => Sha384::digest(cert_der).to_vec(),
        // ecdsa-with-SHA512, sha512WithRSAEncryption
        "1.2.840.10045.4.3.4" | "1.2.840.113549.1.1.13" => Sha512::digest(cert_der).to_vec(),
        _ => Sha256::digest(cert_der).to_vec(),
    };
    [PREFIX, &hash].concat()
}

#[cfg(test)]
mod tests {
    use super::*;
    use sha2::Digest;

    /// A self-signed ECDSA P-256 certificate, signed with SHA-256.
    fn test_cert_sha256() -> Vec<u8> {
        let key = rcgen::KeyPair::generate_for(&rcgen::PKCS_ECDSA_P256_SHA256).unwrap();
        let params = rcgen::CertificateParams::new(vec!["exchange.sirket.example".into()]).unwrap();
        params.self_signed(&key).unwrap().der().to_vec()
    }

    #[test]
    fn cbt_is_prefix_plus_sha256_of_cert() {
        let der = test_cert_sha256();
        let mut want = b"tls-server-end-point:".to_vec();
        want.extend(sha2::Sha256::digest(&der));
        assert_eq!(tls_server_end_point(&der), want);
    }
}
