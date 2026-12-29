//! Bounded Kani model-checking harnesses for `t4a-session`.

use t4a_graph::{Diagnostic, Severity};

use crate::crypto::{
    CryptoError, EnvelopeV2Codec, HEADER_LEN, HEADER_LEN_V2, MAGIC_HEADER, MAGIC_HEADER_V2,
    MODE_APP_ENVELOPE, MODE_PASSPHRASE, PassphraseV1Codec, PlainJsonCodec, ReturnCodec,
    requires_passphrase,
};
use crate::export::has_blocking_diagnostic;

fn diag(severity: Severity) -> Diagnostic {
    Diagnostic {
        severity,
        message: String::new(),
        ids: Vec::new(),
        citation: None,
    }
}

fn severity_from_u8(v: u8) -> Severity {
    match v {
        0 => Severity::Error,
        1 => Severity::Unsupported,
        2 => Severity::Warning,
        _ => Severity::Info,
    }
}

fn is_blocking(sev: Severity) -> bool {
    matches!(sev, Severity::Error | Severity::Unsupported)
}

#[kani::proof]
fn export_refuses_any_error_or_unsupported_diagnostic() {
    assert!(!has_blocking_diagnostic(&[]));

    let s: u8 = kani::any();
    kani::assume(s < 4);
    let sev = severity_from_u8(s);
    assert_eq!(has_blocking_diagnostic(&[diag(sev)]), is_blocking(sev));
}

#[kani::proof]
#[kani::unwind(6)]
fn export_refuses_blocking_diagnostic_in_any_three_diagnostic_slice() {
    let s0: u8 = kani::any();
    let s1: u8 = kani::any();
    let s2: u8 = kani::any();
    kani::assume(s0 < 4 && s1 < 4 && s2 < 4);

    let sev0 = severity_from_u8(s0);
    let sev1 = severity_from_u8(s1);
    let sev2 = severity_from_u8(s2);
    let slice = [diag(sev0), diag(sev1), diag(sev2)];

    let expected = is_blocking(sev0) || is_blocking(sev1) || is_blocking(sev2);
    assert_eq!(has_blocking_diagnostic(&slice), expected);
}

#[kani::proof]
#[kani::unwind(16)]
fn crypto_magic_header_dispatch_and_length_bounds() {
    let is_v2: bool = kani::any();
    let mode: u8 = kani::any();
    let len: usize = kani::any();
    kani::assume(len <= 40);

    let mut buf = [0u8; 40];
    if is_v2 {
        buf[..MAGIC_HEADER_V2.len()].copy_from_slice(MAGIC_HEADER_V2);
        buf[MAGIC_HEADER_V2.len()] = mode;
    } else {
        buf[..MAGIC_HEADER.len()].copy_from_slice(MAGIC_HEADER);
    }

    let slice = &buf[..len];
    // Exclude full-length T4A_ENC_02 mode 0x01 frames so CBMC does not symbolically execute
    // HKDF-SHA256 + ChaCha20Poly1305 AEAD.
    kani::assume(!(is_v2 && len >= HEADER_LEN_V2 && mode == MODE_APP_ENVELOPE));

    let needs_pw = requires_passphrase(slice);
    if slice.starts_with(MAGIC_HEADER) {
        assert!(needs_pw);
        let res = PassphraseV1Codec.decode(slice, None);
        if len < HEADER_LEN {
            assert_eq!(res, Err(CryptoError::TooShort));
        } else {
            assert_eq!(res, Err(CryptoError::PassphraseRequired));
        }
    } else if slice.starts_with(MAGIC_HEADER_V2) {
        let mode_is_pw = slice.get(MAGIC_HEADER_V2.len()) == Some(&MODE_PASSPHRASE);
        assert_eq!(needs_pw, mode_is_pw);
        let res = EnvelopeV2Codec.decode(slice, None);
        if len < HEADER_LEN_V2 {
            assert_eq!(res, Err(CryptoError::TooShort));
        } else if mode_is_pw {
            assert_eq!(res, Err(CryptoError::PassphraseRequired));
        } else {
            assert_eq!(res, Err(CryptoError::InvalidHeader));
        }
    } else {
        assert!(!needs_pw);
    }
}

#[kani::proof]
#[kani::unwind(12)]
fn crypto_arbitrary_short_headers_and_v2_passphrase_mode() {
    let buf: [u8; 8] = kani::any();
    let len: usize = kani::any();
    kani::assume(len <= buf.len());
    let slice = &buf[..len];

    assert!(!requires_passphrase(slice));
    assert_eq!(
        PlainJsonCodec.can_decode(slice),
        slice.trim_ascii().first() == Some(&b'{')
    );

    let s0: u8 = kani::any();
    let mut v2_pw = [0u8; 40];
    v2_pw[..MAGIC_HEADER_V2.len()].copy_from_slice(MAGIC_HEADER_V2);
    v2_pw[MAGIC_HEADER_V2.len()] = MODE_PASSPHRASE;
    v2_pw[MAGIC_HEADER_V2.len() + 1] = s0;

    assert!(requires_passphrase(&v2_pw));
    assert_eq!(
        EnvelopeV2Codec.decode(&v2_pw, None),
        Err(CryptoError::PassphraseRequired)
    );
    assert_eq!(
        EnvelopeV2Codec.decode(&v2_pw, Some("")),
        Err(CryptoError::PassphraseRequired)
    );

    let mut v2_app = v2_pw;
    v2_app[MAGIC_HEADER_V2.len()] = MODE_APP_ENVELOPE;
    assert!(!requires_passphrase(&v2_app));
}
