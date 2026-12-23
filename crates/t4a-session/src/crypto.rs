//! Authenticated encryption for save files using Argon2id, HKDF-SHA256, and ChaCha20Poly1305.

use std::sync::Arc;

use argon2::{Algorithm, Argon2, Params, Version};
use chacha20poly1305::aead::{Aead, KeyInit, Payload};
use chacha20poly1305::{ChaCha20Poly1305, Key, Nonce};
use sha2::{Digest, Sha256};

pub const MAGIC_HEADER: &[u8; 10] = b"T4A_ENC_01";
pub const MAGIC_HEADER_V2: &[u8; 10] = b"T4A_ENC_02";
pub const MODE_APP_ENVELOPE: u8 = 0x01;
pub const MODE_PASSPHRASE: u8 = 0x02;
pub const SALT_LEN: usize = 16;
pub const NONCE_LEN: usize = 12;
pub const HEADER_LEN: usize = MAGIC_HEADER.len() + SALT_LEN + NONCE_LEN; // 38 bytes
pub const HEADER_LEN_V2: usize = MAGIC_HEADER_V2.len() + 1 + SALT_LEN + NONCE_LEN; // 39 bytes

const APP_ENVELOPE_SECRET: &[u8] = b"taxreturn4all-t4a-enc-v2-app-envelope-key-2026";
const APP_ENVELOPE_INFO: &[u8] = b"t4a-enc-02-mode-01";
const SHA256_BLOCK_LEN: usize = 64;

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum CryptoError {
    #[error("file is corrupted or too short")]
    TooShort,
    #[error("invalid magic header in encrypted file")]
    InvalidHeader,
    #[error("random generation error: {0}")]
    Random(String),
    #[error("key derivation failed: {0}")]
    KeyDerivation(String),
    #[error("passphrase required to open encrypted file")]
    PassphraseRequired,
    #[error("decryption failed: invalid passphrase or corrupted data")]
    DecryptionFailed,
    #[error("encryption failed")]
    EncryptionFailed,
}

/// Protection mode used when serializing a `.t4a` return.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SaveProtection {
    AppEncrypted,
    Passphrase(String),
    PlaintextJson,
}

/// Pluggable return decoder registered in [`CodecRegistry`].
pub trait ReturnCodec: Send + Sync {
    fn id(&self) -> &'static str;
    fn can_decode(&self, data: &[u8]) -> bool;
    fn requires_passphrase(&self, data: &[u8]) -> bool;
    fn decode(&self, data: &[u8], passphrase: Option<&str>) -> Result<Vec<u8>, CryptoError>;
}

/// Codec for `T4A_ENC_02` files (both app-envelope mode `0x01` and passphrase mode `0x02`).
pub struct EnvelopeV2Codec;

impl ReturnCodec for EnvelopeV2Codec {
    fn id(&self) -> &'static str {
        "t4a-enc-v2"
    }

    fn can_decode(&self, data: &[u8]) -> bool {
        data.starts_with(MAGIC_HEADER_V2)
    }

    fn requires_passphrase(&self, data: &[u8]) -> bool {
        data.starts_with(MAGIC_HEADER_V2)
            && data.get(MAGIC_HEADER_V2.len()) == Some(&MODE_PASSPHRASE)
    }

    fn decode(&self, data: &[u8], passphrase: Option<&str>) -> Result<Vec<u8>, CryptoError> {
        decrypt_envelope_v2(data, passphrase)
    }
}

/// Codec for legacy `T4A_ENC_01` passphrase-encrypted files.
pub struct PassphraseV1Codec;

impl ReturnCodec for PassphraseV1Codec {
    fn id(&self) -> &'static str {
        "t4a-enc-v1"
    }

    fn can_decode(&self, data: &[u8]) -> bool {
        data.starts_with(MAGIC_HEADER)
    }

    fn requires_passphrase(&self, data: &[u8]) -> bool {
        data.starts_with(MAGIC_HEADER)
    }

    fn decode(&self, data: &[u8], passphrase: Option<&str>) -> Result<Vec<u8>, CryptoError> {
        if data.len() < HEADER_LEN {
            return Err(CryptoError::TooShort);
        }
        let Some(pw) = passphrase.filter(|s| !s.is_empty()) else {
            return Err(CryptoError::PassphraseRequired);
        };
        decrypt_with_passphrase(data, pw)
    }
}

/// Codec for unencrypted JSON `.t4a` files.
pub struct PlainJsonCodec;

impl ReturnCodec for PlainJsonCodec {
    fn id(&self) -> &'static str {
        "plain-json"
    }

    fn can_decode(&self, data: &[u8]) -> bool {
        let trimmed = data.trim_ascii();
        !trimmed.is_empty() && trimmed.first() == Some(&b'{')
    }

    fn requires_passphrase(&self, _data: &[u8]) -> bool {
        false
    }

    fn decode(&self, data: &[u8], _passphrase: Option<&str>) -> Result<Vec<u8>, CryptoError> {
        if !self.can_decode(data) {
            return Err(CryptoError::InvalidHeader);
        }
        Ok(data.to_vec())
    }
}

/// Ordered registry of [`ReturnCodec`] implementations for opening `.t4a` payloads.
#[derive(Default)]
pub struct CodecRegistry {
    codecs: Vec<Arc<dyn ReturnCodec>>,
}

impl CodecRegistry {
    pub fn new() -> Self {
        Self { codecs: Vec::new() }
    }

    pub fn register(&mut self, codec: Arc<dyn ReturnCodec>) {
        self.codecs.push(codec);
    }

    pub fn default_registry() -> Self {
        let mut reg = Self::new();
        reg.register(Arc::new(EnvelopeV2Codec));
        reg.register(Arc::new(PassphraseV1Codec));
        reg.register(Arc::new(PlainJsonCodec));
        reg
    }

    pub fn codec_for(&self, data: &[u8]) -> Option<&Arc<dyn ReturnCodec>> {
        self.codecs.iter().find(|codec| codec.can_decode(data))
    }

    pub fn requires_passphrase(&self, data: &[u8]) -> bool {
        self.codec_for(data)
            .is_some_and(|codec| codec.requires_passphrase(data))
    }

    pub fn decode(&self, data: &[u8], passphrase: Option<&str>) -> Result<Vec<u8>, CryptoError> {
        let codec = self.codec_for(data).ok_or(CryptoError::InvalidHeader)?;
        codec.decode(data, passphrase)
    }
}

/// Encrypts plaintext data with a passphrase (`T4A_ENC_01`).
/// Output format: `T4A_ENC_01` (10 B) || salt (16 B) || nonce (12 B) || ciphertext + tag.
pub fn encrypt_with_passphrase(plaintext: &[u8], passphrase: &str) -> Result<Vec<u8>, CryptoError> {
    let mut salt = [0u8; SALT_LEN];
    getrandom::fill(&mut salt).map_err(|e| CryptoError::Random(e.to_string()))?;

    let mut nonce_bytes = [0u8; NONCE_LEN];
    getrandom::fill(&mut nonce_bytes).map_err(|e| CryptoError::Random(e.to_string()))?;

    let key_bytes = derive_key(passphrase, &salt)?;
    let cipher = ChaCha20Poly1305::new(&Key::from(key_bytes));
    let nonce = Nonce::from(nonce_bytes);

    let ciphertext = cipher
        .encrypt(&nonce, plaintext)
        .map_err(|_| CryptoError::EncryptionFailed)?;

    let mut output = Vec::with_capacity(HEADER_LEN + ciphertext.len());
    output.extend_from_slice(MAGIC_HEADER);
    output.extend_from_slice(&salt);
    output.extend_from_slice(&nonce_bytes);
    output.extend_from_slice(&ciphertext);

    Ok(output)
}

/// Decrypts `T4A_ENC_01` data using the passphrase.
pub fn decrypt_with_passphrase(data: &[u8], passphrase: &str) -> Result<Vec<u8>, CryptoError> {
    if data.len() < HEADER_LEN {
        return Err(CryptoError::TooShort);
    }

    if &data[..MAGIC_HEADER.len()] != MAGIC_HEADER {
        return Err(CryptoError::InvalidHeader);
    }

    let salt = &data[MAGIC_HEADER.len()..MAGIC_HEADER.len() + SALT_LEN];
    let nonce_bytes = &data[MAGIC_HEADER.len() + SALT_LEN..HEADER_LEN];
    let ciphertext = &data[HEADER_LEN..];

    let mut nonce_arr = [0u8; NONCE_LEN];
    nonce_arr.copy_from_slice(nonce_bytes);

    let key_bytes = derive_key(passphrase, salt)?;
    let cipher = ChaCha20Poly1305::new(&Key::from(key_bytes));
    let nonce = Nonce::from(nonce_arr);

    cipher
        .decrypt(&nonce, ciphertext)
        .map_err(|_| CryptoError::DecryptionFailed)
}

/// Encrypts plaintext into `T4A_ENC_02` format.
///
/// Uses mode `0x02` (Argon2id passphrase protection) when `passphrase` is `Some(pw)` with
/// `!pw.is_empty()`, and mode `0x01` (HKDF-SHA256 app-envelope protection) otherwise.
/// Binds the full 39-byte header as ChaCha20Poly1305 AEAD AAD.
pub fn encrypt_envelope_v2(
    plaintext: &[u8],
    passphrase: Option<&str>,
) -> Result<Vec<u8>, CryptoError> {
    let mut salt = [0u8; SALT_LEN];
    getrandom::fill(&mut salt).map_err(|e| CryptoError::Random(e.to_string()))?;

    let mut nonce_bytes = [0u8; NONCE_LEN];
    getrandom::fill(&mut nonce_bytes).map_err(|e| CryptoError::Random(e.to_string()))?;

    let active_pw = passphrase.filter(|s| !s.is_empty());
    let (mode, key_bytes) = match active_pw {
        Some(pw) => (MODE_PASSPHRASE, derive_key(pw, &salt)?),
        None => (
            MODE_APP_ENVELOPE,
            hkdf_sha256_32(&salt, APP_ENVELOPE_SECRET, APP_ENVELOPE_INFO),
        ),
    };

    let mut header = Vec::with_capacity(HEADER_LEN_V2);
    header.extend_from_slice(MAGIC_HEADER_V2);
    header.push(mode);
    header.extend_from_slice(&salt);
    header.extend_from_slice(&nonce_bytes);

    let cipher = ChaCha20Poly1305::new(&Key::from(key_bytes));
    let nonce = Nonce::from(nonce_bytes);
    let ciphertext = cipher
        .encrypt(
            &nonce,
            Payload {
                msg: plaintext,
                aad: &header,
            },
        )
        .map_err(|_| CryptoError::EncryptionFailed)?;

    let mut output = Vec::with_capacity(HEADER_LEN_V2 + ciphertext.len());
    output.extend_from_slice(&header);
    output.extend_from_slice(&ciphertext);
    Ok(output)
}

fn decrypt_envelope_v2(data: &[u8], passphrase: Option<&str>) -> Result<Vec<u8>, CryptoError> {
    if data.len() < HEADER_LEN_V2 {
        return Err(CryptoError::TooShort);
    }
    if &data[..MAGIC_HEADER_V2.len()] != MAGIC_HEADER_V2 {
        return Err(CryptoError::InvalidHeader);
    }

    let mode = data[MAGIC_HEADER_V2.len()];
    let salt_start = MAGIC_HEADER_V2.len() + 1;
    let nonce_start = salt_start + SALT_LEN;
    let header = &data[..HEADER_LEN_V2];
    let salt = &data[salt_start..nonce_start];
    let nonce_bytes = &data[nonce_start..HEADER_LEN_V2];
    let ciphertext = &data[HEADER_LEN_V2..];

    let key_bytes = match mode {
        MODE_APP_ENVELOPE => hkdf_sha256_32(salt, APP_ENVELOPE_SECRET, APP_ENVELOPE_INFO),
        MODE_PASSPHRASE => {
            let Some(pw) = passphrase.filter(|s| !s.is_empty()) else {
                return Err(CryptoError::PassphraseRequired);
            };
            derive_key(pw, salt)?
        }
        _ => return Err(CryptoError::InvalidHeader),
    };

    let mut nonce_arr = [0u8; NONCE_LEN];
    nonce_arr.copy_from_slice(nonce_bytes);

    let cipher = ChaCha20Poly1305::new(&Key::from(key_bytes));
    let nonce = Nonce::from(nonce_arr);
    cipher
        .decrypt(
            &nonce,
            Payload {
                msg: ciphertext,
                aad: header,
            },
        )
        .map_err(|_| CryptoError::DecryptionFailed)
}

/// Decodes any supported `.t4a` payload (`T4A_ENC_02`, `T4A_ENC_01`, or plaintext JSON).
pub fn decrypt_any(data: &[u8], passphrase: Option<&str>) -> Result<Vec<u8>, CryptoError> {
    CodecRegistry::default_registry().decode(data, passphrase)
}

/// Returns `true` only when `data` requires a user passphrase (`T4A_ENC_01` or `T4A_ENC_02`
/// with `mode == MODE_PASSPHRASE`). Returns `false` for `T4A_ENC_02` mode `0x01` and JSON.
pub fn requires_passphrase(data: &[u8]) -> bool {
    data.starts_with(MAGIC_HEADER)
        || (data.starts_with(MAGIC_HEADER_V2)
            && data.get(MAGIC_HEADER_V2.len()) == Some(&MODE_PASSPHRASE))
}

fn hmac_sha256(key: &[u8], data: &[u8]) -> [u8; 32] {
    let mut k0 = [0u8; SHA256_BLOCK_LEN];
    if key.len() > SHA256_BLOCK_LEN {
        let hashed = Sha256::digest(key);
        k0[..32].copy_from_slice(&hashed);
    } else {
        k0[..key.len()].copy_from_slice(key);
    }

    let mut ipad = [0u8; SHA256_BLOCK_LEN];
    let mut opad = [0u8; SHA256_BLOCK_LEN];
    for i in 0..SHA256_BLOCK_LEN {
        ipad[i] = k0[i] ^ 0x36;
        opad[i] = k0[i] ^ 0x5c;
    }

    let inner = Sha256::new()
        .chain_update(ipad)
        .chain_update(data)
        .finalize();
    let outer = Sha256::new()
        .chain_update(opad)
        .chain_update(inner)
        .finalize();

    let mut out = [0u8; 32];
    out.copy_from_slice(&outer);
    out
}

fn hkdf_sha256_extract(salt: &[u8], ikm: &[u8]) -> [u8; 32] {
    let zero_salt = [0u8; 32];
    let effective_salt = if salt.is_empty() { &zero_salt } else { salt };
    hmac_sha256(effective_salt, ikm)
}

fn hkdf_sha256_expand(prk: &[u8; 32], info: &[u8], okm: &mut [u8]) {
    let mut prev: Option<[u8; 32]> = None;
    let mut offset = 0;
    let mut counter: u8 = 1;

    while offset < okm.len() {
        let mut input = Vec::with_capacity(32 + info.len() + 1);
        if let Some(p) = &prev {
            input.extend_from_slice(p);
        }
        input.extend_from_slice(info);
        input.push(counter);

        let block = hmac_sha256(prk, &input);
        prev = Some(block);

        let take = (okm.len() - offset).min(32);
        okm[offset..offset + take].copy_from_slice(&block[..take]);
        offset += take;
        counter = counter.wrapping_add(1);
    }
}

fn hkdf_sha256_32(salt: &[u8], ikm: &[u8], info: &[u8]) -> [u8; 32] {
    let prk = hkdf_sha256_extract(salt, ikm);
    let mut okm = [0u8; 32];
    hkdf_sha256_expand(&prk, info, &mut okm);
    okm
}

fn derive_key(passphrase: &str, salt: &[u8]) -> Result<[u8; 32], CryptoError> {
    // 19456 KiB, 2 iterations, 1 lane (standard Argon2id recommended config)
    let params = Params::new(19456, 2, 1, Some(32))
        .map_err(|e| CryptoError::KeyDerivation(e.to_string()))?;
    let argon2 = Argon2::new(Algorithm::Argon2id, Version::V0x13, params);

    let mut key = [0u8; 32];
    argon2
        .hash_password_into(passphrase.as_bytes(), salt, &mut key)
        .map_err(|e| CryptoError::KeyDerivation(e.to_string()))?;

    Ok(key)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_encryption_round_trip() {
        let secret_data = b"Sensitive taxpayer information";
        let passphrase = "correct-horse-battery-staple";

        let encrypted = encrypt_with_passphrase(secret_data, passphrase).unwrap();
        assert_eq!(&encrypted[..MAGIC_HEADER.len()], MAGIC_HEADER);
        assert!(requires_passphrase(&encrypted));

        // Decrypt with correct passphrase
        let decrypted = decrypt_with_passphrase(&encrypted, passphrase).unwrap();
        assert_eq!(decrypted, secret_data);
        assert_eq!(
            decrypt_any(&encrypted, Some(passphrase)).unwrap(),
            secret_data
        );

        // Missing or empty passphrase fails via decrypt_any
        assert_eq!(
            decrypt_any(&encrypted, None),
            Err(CryptoError::PassphraseRequired)
        );
        assert_eq!(
            decrypt_any(&encrypted, Some("")),
            Err(CryptoError::PassphraseRequired)
        );

        // Decrypt with wrong passphrase fails
        let wrong_res = decrypt_with_passphrase(&encrypted, "wrong-password");
        assert_eq!(wrong_res, Err(CryptoError::DecryptionFailed));
    }

    #[test]
    fn test_rfc5869_hkdf_sha256_vector_1() {
        let ikm = [0x0bu8; 22];
        let salt = [
            0x00, 0x01, 0x02, 0x03, 0x04, 0x05, 0x06, 0x07, 0x08, 0x09, 0x0a, 0x0b, 0x0c,
        ];
        let info = [0xf0, 0xf1, 0xf2, 0xf3, 0xf4, 0xf5, 0xf6, 0xf7, 0xf8, 0xf9];

        let prk = hkdf_sha256_extract(&salt, &ikm);
        let expected_prk = [
            0x07, 0x77, 0x09, 0x36, 0x2c, 0x2e, 0x32, 0xdf, 0x0d, 0xdc, 0x3f, 0x0d, 0xc4, 0x7b,
            0xba, 0x63, 0x90, 0xb6, 0xc7, 0x3b, 0xb5, 0x0f, 0x9c, 0x31, 0x22, 0xec, 0x84, 0x4a,
            0xd7, 0xc2, 0xb3, 0xe5,
        ];
        assert_eq!(prk, expected_prk);

        let mut okm = [0u8; 42];
        hkdf_sha256_expand(&prk, &info, &mut okm);
        let expected_okm = [
            0x3c, 0xb2, 0x5f, 0x25, 0xfa, 0xac, 0xd5, 0x7a, 0x90, 0x43, 0x4f, 0x64, 0xd0, 0x36,
            0x2f, 0x2a, 0x2d, 0x2d, 0x0a, 0x90, 0xcf, 0x1a, 0x5a, 0x4c, 0x5d, 0xb0, 0x2d, 0x56,
            0xec, 0xc4, 0xc5, 0xbf, 0x34, 0x00, 0x72, 0x08, 0xd5, 0xb8, 0x87, 0x18, 0x58, 0x65,
        ];
        assert_eq!(okm, expected_okm);
    }

    #[test]
    fn test_envelope_v2_app_mode_round_trip_and_aad() {
        let payload = br#"{"tax_year":2026}"#;
        let encrypted = encrypt_envelope_v2(payload, None).unwrap();
        assert_eq!(&encrypted[..MAGIC_HEADER_V2.len()], MAGIC_HEADER_V2);
        assert_eq!(encrypted[MAGIC_HEADER_V2.len()], MODE_APP_ENVELOPE);
        assert!(encrypted.len() > HEADER_LEN_V2);
        assert!(!requires_passphrase(&encrypted));

        // Empty passphrase also selects mode 0x01
        let encrypted_empty = encrypt_envelope_v2(payload, Some("")).unwrap();
        assert_eq!(encrypted_empty[MAGIC_HEADER_V2.len()], MODE_APP_ENVELOPE);
        assert!(!requires_passphrase(&encrypted_empty));

        assert_eq!(decrypt_any(&encrypted, None).unwrap(), payload);
        assert_eq!(decrypt_any(&encrypted, Some("ignored")).unwrap(), payload);
        assert_eq!(decrypt_any(&encrypted_empty, None).unwrap(), payload);

        // Tampering with header (salt/nonce/mode) breaks AAD verification
        let mut tampered_salt = encrypted.clone();
        tampered_salt[MAGIC_HEADER_V2.len() + 1] ^= 0x01;
        assert_eq!(
            decrypt_any(&tampered_salt, None),
            Err(CryptoError::DecryptionFailed)
        );

        let mut tampered_mode = encrypted.clone();
        tampered_mode[MAGIC_HEADER_V2.len()] = MODE_PASSPHRASE;
        assert!(requires_passphrase(&tampered_mode));
        assert_eq!(
            decrypt_any(&tampered_mode, Some("anything")),
            Err(CryptoError::DecryptionFailed)
        );

        let mut bad_mode = encrypted;
        bad_mode[MAGIC_HEADER_V2.len()] = 0x7f;
        assert_eq!(
            decrypt_any(&bad_mode, None),
            Err(CryptoError::InvalidHeader)
        );
    }

    #[test]
    fn test_envelope_v2_passphrase_mode_round_trip_and_aad() {
        let payload = br#"{"tax_year":2026,"facts":{}}"#;
        let pw = "v2-passphrase-secret";
        let encrypted = encrypt_envelope_v2(payload, Some(pw)).unwrap();
        assert_eq!(&encrypted[..MAGIC_HEADER_V2.len()], MAGIC_HEADER_V2);
        assert_eq!(encrypted[MAGIC_HEADER_V2.len()], MODE_PASSPHRASE);
        assert!(requires_passphrase(&encrypted));

        assert_eq!(
            decrypt_any(&encrypted, None),
            Err(CryptoError::PassphraseRequired)
        );
        assert_eq!(
            decrypt_any(&encrypted, Some("")),
            Err(CryptoError::PassphraseRequired)
        );
        assert_eq!(
            decrypt_any(&encrypted, Some("wrong")),
            Err(CryptoError::DecryptionFailed)
        );
        assert_eq!(decrypt_any(&encrypted, Some(pw)).unwrap(), payload);

        // Tampering with nonce breaks AAD
        let mut tampered_nonce = encrypted;
        tampered_nonce[HEADER_LEN_V2 - 1] ^= 0xff;
        assert_eq!(
            decrypt_any(&tampered_nonce, Some(pw)),
            Err(CryptoError::DecryptionFailed)
        );
    }

    #[test]
    fn test_codec_registry_json_and_invalid_inputs() {
        let reg = CodecRegistry::default_registry();

        let json_with_ws = b"  \n\t { \"tax_year\": 2025 }\n ";
        assert!(!reg.requires_passphrase(json_with_ws));
        assert_eq!(
            reg.codec_for(json_with_ws).map(|c| c.id()),
            Some("plain-json")
        );
        assert_eq!(reg.decode(json_with_ws, None).unwrap(), json_with_ws);

        // Non-JSON / binary garbage / empty should not match PlainJsonCodec
        assert_eq!(reg.decode(b"", None), Err(CryptoError::InvalidHeader));
        assert_eq!(reg.decode(b"   \n", None), Err(CryptoError::InvalidHeader));
        assert_eq!(
            reg.decode(b"\x00\x01\x02binary-garbage", None),
            Err(CryptoError::InvalidHeader)
        );
        assert_eq!(
            reg.decode(b"%PDF-1.7", None),
            Err(CryptoError::InvalidHeader)
        );

        // Truncated magic headers yield TooShort
        assert_eq!(
            reg.decode(b"T4A_ENC_01short", Some("pw")),
            Err(CryptoError::TooShort)
        );
        assert_eq!(
            reg.decode(b"T4A_ENC_02short", None),
            Err(CryptoError::TooShort)
        );
    }
}
