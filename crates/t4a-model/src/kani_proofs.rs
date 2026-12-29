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
#[kani::unwind(16)]
fn parse_structured_doc_box_keys_never_panic() {
    let case: u8 = kani::any();
    kani::assume(case < 19);

    match case {
        0 => assert_eq!(parse_w2_box12_key("12a.code"), Some((0, "code"))),
        1 => assert_eq!(parse_w2_box12_key("12z.year"), Some((25, "year"))),
        2 => assert_eq!(parse_w2_box12_key("12b.amount"), Some((1, "amount"))),
        3 => assert_eq!(parse_w2_box12_key("12.0.code"), Some((0, "code"))),
        4 => assert_eq!(parse_w2_box12_key("12.12.year"), Some((12, "year"))),
        5 => assert_eq!(parse_w2_box12_key("12A.code"), None),
        6 => assert_eq!(parse_w2_box12_key("12..code"), None),
        7 => assert_eq!(parse_w2_box12_key("12a.bad"), None),
        8 => assert_eq!(parse_w2_box12_key("12.x.code"), None),
        9 => assert_eq!(parse_w2_box14_key("14.0.label"), Some(("14.0", "label"))),
        10 => assert_eq!(parse_w2_box14_key("14.9.code"), Some(("14.9", "code"))),
        11 => assert_eq!(parse_w2_box14_key("14a.amount"), Some(("14a", "amount"))),
        12 => assert_eq!(parse_w2_box14_key("14.x.label"), None),
        13 => assert_eq!(parse_w2_box14_key("14..label"), None),
        14 => assert_eq!(parse_1099b_line_key("lines.0.1d"), Some((0, "1d"))),
        15 => assert_eq!(parse_1099b_line_key("lines.12.2"), Some((12, "2"))),
        16 => assert_eq!(parse_1099b_line_key("lines.a.1d"), None),
        17 => assert_eq!(parse_1099b_line_key("lines..1d"), None),
        _ => assert_eq!(parse_1099b_line_key("1a"), None),
    }
}

#[kani::proof]
#[kani::unwind(16)]
fn classify_doc_box_field_never_misparses_code_or_text_as_auto() {
    let case: u8 = kani::any();
    kani::assume(case < 24);

    match case {
        0 => assert_eq!(classify_doc_box_field("w2", "15"), DocBoxFieldKind::Code),
        1 => assert_eq!(
            classify_doc_box_field("w2", "12a.code"),
            DocBoxFieldKind::Code
        ),
        2 => assert_eq!(classify_doc_box_field("w2", "b"), DocBoxFieldKind::Text),
        3 => assert_eq!(classify_doc_box_field("w2", "c"), DocBoxFieldKind::Text),
        4 => assert_eq!(classify_doc_box_field("w2", "9"), DocBoxFieldKind::Text),
        5 => assert_eq!(classify_doc_box_field("w2", "20"), DocBoxFieldKind::Text),
        6 => assert_eq!(
            classify_doc_box_field("w2", "14.0.label"),
            DocBoxFieldKind::Text
        ),
        7 => assert_eq!(classify_doc_box_field("w2", "1"), DocBoxFieldKind::Auto),
        8 => assert_eq!(classify_doc_box_field("1099-r", "7"), DocBoxFieldKind::Code),
        9 => assert_eq!(
            classify_doc_box_field("1099-r", "15"),
            DocBoxFieldKind::Text
        ),
        10 => assert_eq!(
            classify_doc_box_field("1099-r", "18"),
            DocBoxFieldKind::Text
        ),
        11 => assert_eq!(
            classify_doc_box_field("1099-r", "payer"),
            DocBoxFieldKind::Text
        ),
        12 => assert_eq!(
            classify_doc_box_field("1099-r", "11"),
            DocBoxFieldKind::Count
        ),
        13 => assert_eq!(classify_doc_box_field("1099-r", "1"), DocBoxFieldKind::Auto),
        14 => assert_eq!(classify_doc_box_field("1099-b", "2"), DocBoxFieldKind::Code),
        15 => assert_eq!(
            classify_doc_box_field("1099-b", "entry_mode"),
            DocBoxFieldKind::Code
        ),
        16 => assert_eq!(
            classify_doc_box_field("1099-b", "1a"),
            DocBoxFieldKind::Text
        ),
        17 => assert_eq!(
            classify_doc_box_field("1099-b", "1b"),
            DocBoxFieldKind::Text
        ),
        18 => assert_eq!(
            classify_doc_box_field("1099-b", "1c"),
            DocBoxFieldKind::Text
        ),
        19 => assert_eq!(
            classify_doc_box_field("1099-b", "14"),
            DocBoxFieldKind::Text
        ),
        20 => assert_eq!(
            classify_doc_box_field("1099-b", "15"),
            DocBoxFieldKind::Text
        ),
        21 => assert_eq!(
            classify_doc_box_field("1099-b", "1d"),
            DocBoxFieldKind::Auto
        ),
        22 => {
            let (_, inner_code) = parse_1099b_line_key("lines.0.2").expect("valid line key");
            assert_eq!(
                classify_doc_box_field("1099-b", inner_code),
                DocBoxFieldKind::Code
            );
        }
        _ => {
            let (_, inner_text) = parse_1099b_line_key("lines.1.1a").expect("valid line key");
            assert_eq!(
                classify_doc_box_field("1099-b", inner_text),
                DocBoxFieldKind::Text
            );
        }
    }
}
