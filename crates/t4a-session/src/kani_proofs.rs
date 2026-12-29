//! Bounded Kani model-checking harnesses for `t4a-session`.

use t4a_graph::{Diagnostic, Severity};

use crate::SessionError;
use crate::crypto::{
    CryptoError, HEADER_LEN, HEADER_LEN_V2, MAGIC_HEADER, MAGIC_HEADER_V2, MODE_APP_ENVELOPE,
    MODE_PASSPHRASE, decrypt_any, requires_passphrase,
};
use crate::export::validate_filing_diagnostics;

#[kani::proof]
#[kani::unwind(32)]
fn export_refuses_any_error_or_unsupported_diagnostic() {
    // Empty, Warning-only, and Info-only slices must pass the refusal gate.
    assert!(validate_filing_diagnostics(&[]).is_ok());
    assert!(
        validate_filing_diagnostics(&[
            Diagnostic {
                severity: Severity::Warning,
                message: String::from("advisory warning"),
                ids: Vec::new(),
                citation: None,
            },
            Diagnostic {
                severity: Severity::Info,
                message: String::from("informational note"),
                ids: Vec::new(),
                citation: None,
            },
        ])
        .is_ok()
    );

    // Calling `validate_filing_diagnostics` directly avoids `Session::new()`'s OnceLock
    // state-registry initialization and `getrandom::fill()` syscall under CBMC.
    let is_error: bool = kani::any();
    let severity = if is_error {
        Severity::Error
    } else {
        Severity::Unsupported
    };
    let diag = Diagnostic {
        severity,
        message: String::from("blocking"),
        ids: Vec::new(),
        citation: None,
    };

    let result = validate_filing_diagnostics(&[diag]);
    assert!(matches!(
        result,
        Err(SessionError::Graph(ref msg)) if msg.starts_with("Filing export refused")
    ));
}

#[kani::proof]
#[kani::unwind(32)]
fn export_refuses_blocking_diagnostic_alongside_warning_and_info() {
    let is_error: bool = kani::any();
    let severity = if is_error {
        Severity::Error
    } else {
        Severity::Unsupported
    };
    let diagnostics = [
        Diagnostic {
            severity: Severity::Warning,
            message: String::from("advisory"),
            ids: Vec::new(),
            citation: None,
        },
        Diagnostic {
            severity: Severity::Info,
            message: String::from("note"),
            ids: Vec::new(),
            citation: None,
        },
        Diagnostic {
            severity,
            message: String::from("blocker"),
            ids: Vec::new(),
            citation: None,
        },
    ];

    let result = validate_filing_diagnostics(&diagnostics);
    assert!(matches!(
        result,
        Err(SessionError::Graph(ref msg)) if msg.starts_with("Filing export refused")
    ));
}

#[kani::proof]
#[kani::unwind(44)]
fn crypto_requires_passphrase_and_decrypt_any_never_panic_on_headers() {
    let buf: [u8; 40] = kani::any();
    let len: usize = kani::any();
    kani::assume(len <= buf.len());
    let slice = &buf[..len];

    // Exclude full-length T4A_ENC_02 mode 0x01 frames so CBMC does not symbolically execute
    // HKDF-SHA256 (6x 64-round SHA-256) + ChaCha20Poly1305 AEAD on symbolic bytes.
    kani::assume(
        !(slice.starts_with(MAGIC_HEADER_V2)
            && slice.len() >= HEADER_LEN_V2
            && slice[MAGIC_HEADER_V2.len()] == MODE_APP_ENVELOPE),
    );

    let needs_pw = requires_passphrase(slice);
    // Avoid invoking the 19 MiB Argon2id KDF under CBMC by passing `None` for the passphrase.
    let res = decrypt_any(slice, None);

    if slice.starts_with(MAGIC_HEADER) {
        assert!(needs_pw);
        if slice.len() < HEADER_LEN {
            assert_eq!(res, Err(CryptoError::TooShort));
        } else {
            assert_eq!(res, Err(CryptoError::PassphraseRequired));
        }
    } else if slice.starts_with(MAGIC_HEADER_V2) {
        let mode_is_pw = slice.get(MAGIC_HEADER_V2.len()) == Some(&MODE_PASSPHRASE);
        assert_eq!(needs_pw, mode_is_pw);
        if slice.len() < HEADER_LEN_V2 {
            assert_eq!(res, Err(CryptoError::TooShort));
        } else if mode_is_pw {
            assert_eq!(res, Err(CryptoError::PassphraseRequired));
        } else if slice.get(MAGIC_HEADER_V2.len()) != Some(&MODE_APP_ENVELOPE) {
            assert_eq!(res, Err(CryptoError::InvalidHeader));
        }
    } else {
        assert!(!needs_pw);
        if slice.trim_ascii().first() != Some(&b'{') {
            assert_eq!(res, Err(CryptoError::InvalidHeader));
        }
    }
}

#[kani::proof]
fn crypto_enc_v2_mode_02_requires_passphrase() {
    let tail: [u8; 29] = kani::any();
    let mut v2_pw = [0u8; 40];
    v2_pw[..MAGIC_HEADER_V2.len()].copy_from_slice(MAGIC_HEADER_V2);
    v2_pw[MAGIC_HEADER_V2.len()] = MODE_PASSPHRASE;
    v2_pw[MAGIC_HEADER_V2.len() + 1..].copy_from_slice(&tail);

    assert!(requires_passphrase(&v2_pw));
    assert_eq!(
        decrypt_any(&v2_pw, None),
        Err(CryptoError::PassphraseRequired)
    );
    assert_eq!(
        decrypt_any(&v2_pw, Some("")),
        Err(CryptoError::PassphraseRequired)
    );

    let mut v2_app = v2_pw;
    v2_app[MAGIC_HEADER_V2.len()] = MODE_APP_ENVELOPE;
    assert!(!requires_passphrase(&v2_app));
}
