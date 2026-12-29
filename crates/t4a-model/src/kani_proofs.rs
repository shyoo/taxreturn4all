//! Bounded Kani model-checking harnesses for `t4a-model`.

use crate::document::{
    DocBoxFieldKind, classify_doc_box_field, parse_1099b_line_key, parse_w2_box12_key,
    parse_w2_box14_key,
};
use crate::repeat::{parse_index, shift_instance_index};

#[kani::proof]
fn repeat_index_shift_is_dense_order_preserving_bijection() {
    let max: usize = kani::any();
    let removed: usize = kani::any();
    let a: usize = kani::any();
    let b: usize = kani::any();
    kani::assume((1..=8).contains(&max));
    kani::assume(removed < max && a < max && b < max);

    assert_eq!(shift_instance_index(removed, removed), None);

    let sa = shift_instance_index(a, removed);
    let sb = shift_instance_index(b, removed);

    if a != removed {
        let idx_a = sa.expect("non-removed index shifts to Some");
        assert!(idx_a < max - 1);
    }
    if a != removed && b != removed {
        let idx_a = sa.expect("shifted a");
        let idx_b = sb.expect("shifted b");
        if a < b {
            assert!(idx_a < idx_b);
        }
        if a != b {
            assert_ne!(idx_a, idx_b);
        }
    }
}

#[kani::proof]
#[kani::unwind(6)]
fn parse_index_rejects_leading_zeros_and_non_digits() {
    let buf: [u8; 2] = kani::any();
    let len: usize = kani::any();
    kani::assume(len <= buf.len());
    kani::assume(buf[..len].iter().all(u8::is_ascii));

    let s = std::str::from_utf8(&buf[..len]).expect("ASCII bytes");
    let parsed = parse_index(s);
    match len {
        0 => assert_eq!(parsed, None),
        1 => {
            if buf[0].is_ascii_digit() {
                assert_eq!(parsed, Some((buf[0] - b'0') as usize));
            } else {
                assert_eq!(parsed, None);
            }
        }
        _ => {
            let valid = (b'1'..=b'9').contains(&buf[0]) && buf[1].is_ascii_digit();
            if valid {
                let expected = ((buf[0] - b'0') as usize) * 10 + ((buf[1] - b'0') as usize);
                assert_eq!(parsed, Some(expected));
            } else {
                assert_eq!(parsed, None);
            }
        }
    }
}

#[kani::proof]
#[kani::unwind(12)]
fn parse_structured_doc_box_keys_never_panic() {
    let c: u8 = kani::any();
    kani::assume(c.is_ascii());

    let b12 = [b'1', b'2', c, b'.', b'c', b'o', b'd', b'e'];
    let k12 = std::str::from_utf8(&b12).expect("ASCII");
    assert_eq!(parse_w2_box12_key(k12).is_some(), c.is_ascii_lowercase());

    let b14 = [b'1', b'4', b'.', c, b'.', b'l', b'a', b'b', b'e', b'l'];
    let k14 = std::str::from_utf8(&b14).expect("ASCII");
    assert_eq!(parse_w2_box14_key(k14).is_some(), c.is_ascii_digit());

    let b1099b = [b'l', b'i', b'n', b'e', b's', b'.', c, b'.', b'1', b'd'];
    let k1099b = std::str::from_utf8(&b1099b).expect("ASCII");
    assert_eq!(parse_1099b_line_key(k1099b).is_some(), c.is_ascii_digit());
}

#[kani::proof]
#[kani::unwind(10)]
fn classify_doc_box_field_never_misparses_code_or_text_as_auto() {
    const W2_CODE: [&str; 2] = ["15", "12a.code"];
    const W2_TEXT: [&str; 5] = ["b", "c", "9", "20", "14.0.label"];
    const R_TEXT: [&str; 3] = ["15", "18", "payer"];
    const B_CODE: [&str; 2] = ["2", "entry_mode"];
    const B_TEXT: [&str; 5] = ["1a", "1b", "1c", "14", "15"];

    let idx: usize = kani::any();
    if idx < W2_CODE.len() {
        assert_eq!(
            classify_doc_box_field("w2", W2_CODE[idx]),
            DocBoxFieldKind::Code
        );
    }
    if idx < W2_TEXT.len() {
        assert_eq!(
            classify_doc_box_field("w2", W2_TEXT[idx]),
            DocBoxFieldKind::Text
        );
    }
    assert_eq!(classify_doc_box_field("w2", "1"), DocBoxFieldKind::Auto);

    assert_eq!(classify_doc_box_field("1099-r", "7"), DocBoxFieldKind::Code);
    if idx < R_TEXT.len() {
        assert_eq!(
            classify_doc_box_field("1099-r", R_TEXT[idx]),
            DocBoxFieldKind::Text
        );
    }
    assert_eq!(
        classify_doc_box_field("1099-r", "11"),
        DocBoxFieldKind::Count
    );
    assert_eq!(classify_doc_box_field("1099-r", "1"), DocBoxFieldKind::Auto);

    if idx < B_CODE.len() {
        assert_eq!(
            classify_doc_box_field("1099-b", B_CODE[idx]),
            DocBoxFieldKind::Code
        );
    }
    if idx < B_TEXT.len() {
        assert_eq!(
            classify_doc_box_field("1099-b", B_TEXT[idx]),
            DocBoxFieldKind::Text
        );
    }
    assert_eq!(
        classify_doc_box_field("1099-b", "1d"),
        DocBoxFieldKind::Auto
    );

    let (_, inner_code) = parse_1099b_line_key("lines.0.2").expect("valid line key");
    assert_eq!(
        classify_doc_box_field("1099-b", inner_code),
        DocBoxFieldKind::Code
    );
    let (_, inner_text) = parse_1099b_line_key("lines.1.1a").expect("valid line key");
    assert_eq!(
        classify_doc_box_field("1099-b", inner_text),
        DocBoxFieldKind::Text
    );
}
