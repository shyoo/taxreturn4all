//! Bounded Kani model-checking harnesses for `t4a-session`.

use t4a_graph::{DerivedNodeDef, Value};

use crate::crypto::{
    CryptoError, HEADER_LEN, HEADER_LEN_V2, MAGIC_HEADER, MAGIC_HEADER_V2, MODE_APP_ENVELOPE,
    MODE_PASSPHRASE, decrypt_any, requires_passphrase,
};
use crate::export::export_pdf_bytes_impl;
use crate::{Session, SessionError};

#[kani::proof]
#[kani::unwind(8)]
fn export_refuses_any_error_or_unsupported_diagnostic() {
    let is_error: bool = kani::any();
    let mut session = Session::new();
    session
        .graph_mut()
        .register_derived(DerivedNodeDef::new(
            "kani.blocker",
            "Kani blocker",
            "emits blocking diagnostic",
            Vec::new(),
            Vec::new(),
            move |ctx| {
                if is_error {
                    ctx.emit_error("blocking error", vec!["kani.blocker".into()], None);
                } else {
                    ctx.emit_unsupported("unsupported case", vec!["kani.blocker".into()], None);
                }
                Value::Bool(true)
            },
        ))
        .expect("register blocker");
    session.graph_mut().recompute_all();

    let result = export_pdf_bytes_impl(&session);
    assert!(matches!(
        result,
        Err(SessionError::Graph(ref msg)) if msg.contains("Filing export refused")
    ));
}

#[kani::proof]
#[kani::unwind(8)]
fn export_refuses_blocking_diagnostic_alongside_warning_and_info() {
    let is_error: bool = kani::any();
    let mut session = Session::new();
    session
        .graph_mut()
        .register_derived(DerivedNodeDef::new(
            "kani.mixed",
            "Kani mixed diagnostics",
            "emits warning, info, and blocker",
            Vec::new(),
            Vec::new(),
            move |ctx| {
                ctx.emit_warning("advisory warning", vec!["kani.mixed".into()], None);
                ctx.emit_info("informational note", vec!["kani.mixed".into()], None);
                if is_error {
                    ctx.emit_error("blocking error", vec!["kani.mixed".into()], None);
                } else {
                    ctx.emit_unsupported("unsupported case", vec!["kani.mixed".into()], None);
                }
                Value::Bool(true)
            },
        ))
        .expect("register mixed diagnostics");
    session.graph_mut().recompute_all();

    let result = export_pdf_bytes_impl(&session);
    assert!(matches!(
        result,
        Err(SessionError::Graph(ref msg)) if msg.contains("Filing export refused")
    ));
}

#[kani::proof]
#[kani::unwind(68)]
fn crypto_requires_passphrase_and_decrypt_any_never_panic_on_headers() {
    let buf: [u8; 48] = kani::any();
    let len: usize = kani::any();
    kani::assume(len <= buf.len());
    let slice = &buf[..len];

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
    let tail: [u8; 37] = kani::any();
    let mut v2_pw = [0u8; 48];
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
