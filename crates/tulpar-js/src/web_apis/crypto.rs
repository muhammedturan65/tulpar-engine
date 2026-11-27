//! W3C Web Cryptography API (SubtleCrypto & Crypto) (ADR-0027).
//!
//! Exposes cryptographic algorithms backed by audited Rust `ring` primitives:
//! - SHA-256, SHA-384, SHA-512 digests
//! - HMAC-SHA256 constant-time signing and verification
//! - AES-256-GCM authenticated encryption/decryption
//! - CSPRNG random values and RFC 4122 v4 UUIDs

use tulpar_security::{
    aes_gcm_decrypt, aes_gcm_encrypt, digest_sha256, digest_sha384, digest_sha512,
    get_random_values, hmac_sha256_sign, hmac_sha256_verify, random_uuid,
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CryptoKey {
    pub algorithm: String,
    pub extractable: bool,
    pub key_type: String, // "secret", "public", "private"
    pub usages: Vec<String>,
    pub raw: Vec<u8>,
}

#[derive(Debug, Clone, Default)]
pub struct SubtleCrypto;

impl SubtleCrypto {
    pub fn new() -> Self {
        Self
    }

    /// Computes cryptographic message digest (SHA-256, SHA-384, SHA-512).
    pub fn digest(&self, algorithm: &str, data: &[u8]) -> Result<Vec<u8>, String> {
        match algorithm.to_ascii_uppercase().as_str() {
            "SHA-256" | "SHA256" => Ok(digest_sha256(data)),
            "SHA-384" | "SHA384" => Ok(digest_sha384(data)),
            "SHA-512" | "SHA512" => Ok(digest_sha512(data)),
            other => Err(format!(
                "NotSupportedError: Unsupported digest algorithm '{}'",
                other
            )),
        }
    }

    /// Imports a raw key for HMAC or AES-GCM.
    pub fn import_key(
        &self,
        format: &str,
        key_data: &[u8],
        algorithm: &str,
        extractable: bool,
        key_usages: &[&str],
    ) -> Result<CryptoKey, String> {
        if !format.eq_ignore_ascii_case("raw") {
            return Err("NotSupportedError: Only 'raw' format is currently supported".into());
        }

        let algo_upper = algorithm.to_ascii_uppercase();
        if algo_upper == "HMAC" || algo_upper == "HMAC-SHA256" {
            Ok(CryptoKey {
                algorithm: "HMAC-SHA256".into(),
                extractable,
                key_type: "secret".into(),
                usages: key_usages.iter().map(|s| s.to_string()).collect(),
                raw: key_data.to_vec(),
            })
        } else if algo_upper == "AES-GCM" {
            if key_data.len() != 32 {
                return Err("DataError: AES-GCM key must be 32 bytes (256-bit)".into());
            }
            Ok(CryptoKey {
                algorithm: "AES-GCM".into(),
                extractable,
                key_type: "secret".into(),
                usages: key_usages.iter().map(|s| s.to_string()).collect(),
                raw: key_data.to_vec(),
            })
        } else {
            Err(format!(
                "NotSupportedError: Unsupported algorithm '{}'",
                algorithm
            ))
        }
    }

    /// Exports a key in raw format.
    pub fn export_key(&self, format: &str, key: &CryptoKey) -> Result<Vec<u8>, String> {
        if !key.extractable {
            return Err("InvalidAccessError: Key is not extractable".into());
        }
        if !format.eq_ignore_ascii_case("raw") {
            return Err("NotSupportedError: Only 'raw' format is supported".into());
        }
        Ok(key.raw.clone())
    }

    /// Signs data with an imported HMAC key.
    pub fn sign(&self, algorithm: &str, key: &CryptoKey, data: &[u8]) -> Result<Vec<u8>, String> {
        if !key.usages.iter().any(|u| u == "sign") {
            return Err("InvalidAccessError: Key does not permit signing".into());
        }
        let algo_upper = algorithm.to_ascii_uppercase();
        if algo_upper == "HMAC" || algo_upper == "HMAC-SHA256" {
            Ok(hmac_sha256_sign(&key.raw, data))
        } else {
            Err(format!(
                "NotSupportedError: Unsupported signing algorithm '{}'",
                algorithm
            ))
        }
    }

    /// Verifies signature with an imported HMAC key in constant time.
    pub fn verify(
        &self,
        algorithm: &str,
        key: &CryptoKey,
        signature: &[u8],
        data: &[u8],
    ) -> Result<bool, String> {
        if !key.usages.iter().any(|u| u == "verify") {
            return Err("InvalidAccessError: Key does not permit verification".into());
        }
        let algo_upper = algorithm.to_ascii_uppercase();
        if algo_upper == "HMAC" || algo_upper == "HMAC-SHA256" {
            Ok(hmac_sha256_verify(&key.raw, data, signature))
        } else {
            Err(format!(
                "NotSupportedError: Unsupported algorithm '{}'",
                algorithm
            ))
        }
    }

    /// Encrypts data using AES-GCM (12-byte IV/nonce).
    pub fn encrypt(
        &self,
        algorithm: &str,
        key: &CryptoKey,
        iv: &[u8; 12],
        plaintext: &[u8],
    ) -> Result<Vec<u8>, String> {
        if !key.usages.iter().any(|u| u == "encrypt") {
            return Err("InvalidAccessError: Key does not permit encryption".into());
        }
        if !algorithm.eq_ignore_ascii_case("AES-GCM") {
            return Err("NotSupportedError: Only AES-GCM is supported for encryption".into());
        }
        aes_gcm_encrypt(&key.raw, iv, plaintext)
    }

    /// Decrypts data using AES-GCM.
    pub fn decrypt(
        &self,
        algorithm: &str,
        key: &CryptoKey,
        iv: &[u8; 12],
        ciphertext: &[u8],
    ) -> Result<Vec<u8>, String> {
        if !key.usages.iter().any(|u| u == "decrypt") {
            return Err("InvalidAccessError: Key does not permit decryption".into());
        }
        if !algorithm.eq_ignore_ascii_case("AES-GCM") {
            return Err("NotSupportedError: Only AES-GCM is supported for decryption".into());
        }
        aes_gcm_decrypt(&key.raw, iv, ciphertext)
    }
}

/// Window Crypto facade providing `crypto.getRandomValues`, `crypto.randomUUID`, and `crypto.subtle`.
#[derive(Debug, Clone, Default)]
pub struct WebCrypto {
    pub subtle: SubtleCrypto,
}

impl WebCrypto {
    pub fn new() -> Self {
        Self {
            subtle: SubtleCrypto::new(),
        }
    }

    pub fn get_random_values(&self, buf: &mut [u8]) -> Result<(), String> {
        get_random_values(buf)
    }

    pub fn random_uuid(&self) -> String {
        random_uuid()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_web_crypto_subtle_operations() {
        let crypto = WebCrypto::new();

        // 1. Digest
        let hash = crypto.subtle.digest("SHA-256", b"webcrypto test").unwrap();
        assert_eq!(hash.len(), 32);

        // 2. HMAC import, sign & verify
        let hmac_key = crypto
            .subtle
            .import_key(
                "raw",
                b"hmac-test-secret-key-0123456789",
                "HMAC",
                true,
                &["sign", "verify"],
            )
            .unwrap();
        let sig = crypto
            .subtle
            .sign("HMAC", &hmac_key, b"data to sign")
            .unwrap();
        let valid = crypto
            .subtle
            .verify("HMAC", &hmac_key, &sig, b"data to sign")
            .unwrap();
        assert!(valid);

        // 3. AES-GCM import, encrypt & decrypt
        let raw_aes_key = [0x5au8; 32];
        let iv = [0x33u8; 12];
        let aes_key = crypto
            .subtle
            .import_key(
                "raw",
                &raw_aes_key,
                "AES-GCM",
                true,
                &["encrypt", "decrypt"],
            )
            .unwrap();

        let ciphertext = crypto
            .subtle
            .encrypt("AES-GCM", &aes_key, &iv, b"Confidential Web Payload")
            .unwrap();
        let decrypted = crypto
            .subtle
            .decrypt("AES-GCM", &aes_key, &iv, &ciphertext)
            .unwrap();
        assert_eq!(decrypted, b"Confidential Web Payload");
    }
}
