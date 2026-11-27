//! Audited WebCrypto Primitives backed by `ring` v0.17 (ADR-0027).
//!
//! Provides constant-time hashing, HMAC signing/verification, AES-256-GCM authenticated
//! encryption, CSPRNG randomness, and RFC 4122 v4 UUID generation.

use ring::aead::{
    Aad, BoundKey, Nonce, NonceSequence, OpeningKey, SealingKey, UnboundKey, AES_256_GCM,
};
use ring::digest::{digest, SHA256, SHA384, SHA512};
use ring::hmac::Key;
use ring::rand::{SecureRandom, SystemRandom};

/// Cryptographically secure random byte generator using OS CSPRNG.
pub fn get_random_values(buf: &mut [u8]) -> Result<(), String> {
    let rng = SystemRandom::new();
    rng.fill(buf)
        .map_err(|_| "CryptographicError: Failed to generate secure random bytes".to_string())
}

/// Generates an RFC 4122 version 4 UUID.
pub fn random_uuid() -> String {
    let mut bytes = [0u8; 16];
    let rng = SystemRandom::new();
    let _ = rng.fill(&mut bytes);

    // Set version 4 (bits 12-15 of time_hi_and_version to 0100)
    bytes[6] = (bytes[6] & 0x0f) | 0x40;
    // Set variant (bits 6-7 of clock_seq_hi_and_reserved to 10)
    bytes[8] = (bytes[8] & 0x3f) | 0x80;

    format!(
        "{:02x}{:02x}{:02x}{:02x}-{:02x}{:02x}-{:02x}{:02x}-{:02x}{:02x}-{:02x}{:02x}{:02x}{:02x}{:02x}{:02x}",
        bytes[0], bytes[1], bytes[2], bytes[3],
        bytes[4], bytes[5],
        bytes[6], bytes[7],
        bytes[8], bytes[9],
        bytes[10], bytes[11], bytes[12], bytes[13], bytes[14], bytes[15]
    )
}

/// Computes SHA-256 digest.
pub fn digest_sha256(data: &[u8]) -> Vec<u8> {
    digest(&SHA256, data).as_ref().to_vec()
}

/// Computes SHA-384 digest.
pub fn digest_sha384(data: &[u8]) -> Vec<u8> {
    digest(&SHA384, data).as_ref().to_vec()
}

/// Computes SHA-512 digest.
pub fn digest_sha512(data: &[u8]) -> Vec<u8> {
    digest(&SHA512, data).as_ref().to_vec()
}

/// Signs data using HMAC-SHA256 with constant-time security.
pub fn hmac_sha256_sign(key: &[u8], data: &[u8]) -> Vec<u8> {
    let s_key = Key::new(ring::hmac::HMAC_SHA256, key);
    let tag = ring::hmac::sign(&s_key, data);
    tag.as_ref().to_vec()
}

/// Verifies Ed25519 digital signature over a message using the given 32-byte public key.
pub fn ed25519_verify(public_key: &[u8], message: &[u8], signature: &[u8]) -> Result<(), String> {
    let peer_public_key = ring::signature::UnparsedPublicKey::new(&ring::signature::ED25519, public_key);
    peer_public_key
        .verify(message, signature)
        .map_err(|_| "SignatureVerificationError: Invalid Ed25519 signature".to_string())
}

/// Generates an Ed25519 keypair for signing tests and package verification (returns PKCS8 doc and public key bytes).
pub fn ed25519_generate_keypair() -> Result<(Vec<u8>, Vec<u8>), String> {
    let rng = SystemRandom::new();
    let doc = ring::signature::Ed25519KeyPair::generate_pkcs8(&rng)
        .map_err(|_| "KeyGenerationError: Failed to generate Ed25519 keypair".to_string())?;
    let keypair = ring::signature::Ed25519KeyPair::from_pkcs8(doc.as_ref())
        .map_err(|_| "KeyParsingError: Failed to parse generated PKCS8 keypair".to_string())?;
    use ring::signature::KeyPair;
    let public_key = keypair.public_key().as_ref().to_vec();
    Ok((doc.as_ref().to_vec(), public_key))
}

/// Signs a message using an Ed25519 PKCS8 private key document.
pub fn ed25519_sign(pkcs8_doc: &[u8], message: &[u8]) -> Result<Vec<u8>, String> {
    let keypair = ring::signature::Ed25519KeyPair::from_pkcs8(pkcs8_doc)
        .map_err(|_| "KeyParsingError: Invalid PKCS8 key".to_string())?;
    let sig = keypair.sign(message);
    Ok(sig.as_ref().to_vec())
}

/// Verifies HMAC-SHA256 signature in constant time against timing attacks.
pub fn hmac_sha256_verify(key: &[u8], data: &[u8], signature: &[u8]) -> bool {
    let s_key = Key::new(ring::hmac::HMAC_SHA256, key);
    ring::hmac::verify(&s_key, data, signature).is_ok()
}

struct OneNonce(Option<[u8; 12]>);

impl NonceSequence for OneNonce {
    fn advance(&mut self) -> Result<Nonce, ring::error::Unspecified> {
        self.0
            .take()
            .map(Nonce::assume_unique_for_key)
            .ok_or(ring::error::Unspecified)
    }
}

/// Encrypts plaintext using AES-256-GCM AEAD.
/// Returns ciphertext with appended 16-byte authentication tag.
pub fn aes_gcm_encrypt(key: &[u8], nonce: &[u8; 12], plaintext: &[u8]) -> Result<Vec<u8>, String> {
    let unbound_key = UnboundKey::new(&AES_256_GCM, key)
        .map_err(|_| "InvalidKeyError: AES-256 key must be 32 bytes".to_string())?;

    let mut in_out = plaintext.to_vec();
    let mut sealing_key = SealingKey::new(unbound_key, OneNonce(Some(*nonce)));

    sealing_key
        .seal_in_place_append_tag(Aad::empty(), &mut in_out)
        .map_err(|_| "OperationError: AES-GCM encryption failed".to_string())?;

    Ok(in_out)
}

/// Decrypts ciphertext and verifies the 16-byte authentication tag using AES-256-GCM.
pub fn aes_gcm_decrypt(
    key: &[u8],
    nonce: &[u8; 12],
    ciphertext_and_tag: &[u8],
) -> Result<Vec<u8>, String> {
    let unbound_key = UnboundKey::new(&AES_256_GCM, key)
        .map_err(|_| "InvalidKeyError: AES-256 key must be 32 bytes".to_string())?;

    let mut in_out = ciphertext_and_tag.to_vec();
    let mut opening_key = OpeningKey::new(unbound_key, OneNonce(Some(*nonce)));

    let decrypted = opening_key
        .open_in_place(Aad::empty(), &mut in_out)
        .map_err(|_| "OperationError: Tag mismatch or corrupted ciphertext".to_string())?;

    Ok(decrypted.to_vec())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_random_values_and_uuid() {
        let mut buf = [0u8; 32];
        assert!(get_random_values(&mut buf).is_ok());
        assert_ne!(buf, [0u8; 32]);

        let uuid1 = random_uuid();
        let uuid2 = random_uuid();
        assert_eq!(uuid1.len(), 36);
        assert_ne!(uuid1, uuid2);
        assert_eq!(&uuid1[14..15], "4"); // UUID v4
    }

    #[test]
    fn test_sha_digests() {
        let data = b"hello tulpar";
        let h256 = digest_sha256(data);
        assert_eq!(h256.len(), 32);

        let h384 = digest_sha384(data);
        assert_eq!(h384.len(), 48);

        let h512 = digest_sha512(data);
        assert_eq!(h512.len(), 64);
    }

    #[test]
    fn test_hmac_sign_and_verify() {
        let key = b"secret-test-key-0123456789abcdef";
        let data = b"payload to authenticate";

        let sig = hmac_sha256_sign(key, data);
        assert!(hmac_sha256_verify(key, data, &sig));
        assert!(!hmac_sha256_verify(key, b"tampered data", &sig));
        assert!(!hmac_sha256_verify(b"wrong key", data, &sig));
    }

    #[test]
    fn test_aes_gcm_roundtrip() {
        let key = [0x42u8; 32]; // 256-bit key
        let nonce = [0x11u8; 12];
        let message = b"Confidential browser storage message";

        let encrypted = aes_gcm_encrypt(&key, &nonce, message).expect("Encrypt failed");
        assert_ne!(&encrypted[..message.len()], message);

        let decrypted = aes_gcm_decrypt(&key, &nonce, &encrypted).expect("Decrypt failed");
        assert_eq!(decrypted, message);

        // Tamper test
        let mut tampered = encrypted.clone();
        tampered[0] ^= 0xff;
        assert!(aes_gcm_decrypt(&key, &nonce, &tampered).is_err());
    }

    #[test]
    fn test_ed25519_sign_and_verify() {
        let (pkcs8, pubkey) = ed25519_generate_keypair().expect("Keygen failed");
        let message = b"Payload to sign with Ed25519";
        let sig = ed25519_sign(&pkcs8, message).expect("Signing failed");

        assert!(ed25519_verify(&pubkey, message, &sig).is_ok());
        assert!(ed25519_verify(&pubkey, b"Tampered payload", &sig).is_err());
    }
}
