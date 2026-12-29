//! Bounded Kani model-checking harnesses for `t4a-model`.

use std::collections::BTreeMap;

use t4a_graph::{Graph, Value};

use crate::document::parse_doc_box_value;
use crate::interview::InterviewRegistry;
use crate::repeat::{GroupCounts, RepeatError, RepeatGroupDef};

#[kani::proof]
#[kani::unwind(18)]
fn repeat_group_add_remove_respects_max_and_leaves_no_orphans() {
    const ITEM_KEYS: [&str; 3] = ["g.0.v", "g.1.v", "g.2.v"];
    let max: usize = kani::any();
    kani::assume((1..=3).contains(&max));
    let remove_idx: usize = kani::any();
    kani::assume(remove_idx < max);

    let mut reg = InterviewRegistry::new();
    reg.register_group(RepeatGroupDef::new("g", "g", "items", "Item", max).owning("g.{i}."));

    let mut stored = GroupCounts::new();
    let mut facts = BTreeMap::new();
    let mut graph = Graph::new();

    for expected_idx in 0..max {
        let added = reg.add_instance("g", &mut stored, &graph);
        assert_eq!(added, Ok(expected_idx));
        let fact_id = ITEM_KEYS[expected_idx].to_string();
        let val = Value::Integer(expected_idx as i64);
        facts.insert(fact_id.clone(), val.clone());
        graph.set_input_deferred(fact_id, val);
    }

    assert!(matches!(
        reg.add_instance("g", &mut stored, &graph),
        Err(RepeatError::Limit { max: m, .. }) if m == max
    ));

    let removed = reg.remove_instance("g", remove_idx, &mut facts, &mut stored, &graph);
    assert_eq!(removed, Ok(()));

    let expected_remaining = max - 1;
    assert_eq!(facts.len(), expected_remaining);
    if expected_remaining == 0 {
        assert!(!stored.contains_key("g"));
    } else {
        assert_eq!(stored.get("g").copied(), Some(expected_remaining));
    }

    for k in 0..expected_remaining {
        let orig = if k < remove_idx { k } else { k + 1 };
        assert_eq!(facts.get(ITEM_KEYS[k]), Some(&Value::Integer(orig as i64)));
    }
    assert!(!facts.contains_key(ITEM_KEYS[expected_remaining]));

    let mut after_graph = Graph::new();
    for (k, v) in &facts {
        after_graph.set_input_deferred(k.clone(), v.clone());
    }
    assert!(matches!(
        reg.remove_instance(
            "g",
            expected_remaining,
            &mut facts,
            &mut stored,
            &after_graph
        ),
        Err(RepeatError::NoInstance { index, .. }) if index == expected_remaining
    ));
}

#[kani::proof]
#[kani::unwind(10)]
fn parse_doc_box_value_w2_never_panics() {
    const KEYS: [&str; 11] = [
        "1",
        "b",
        "c",
        "9",
        "12a.code",
        "12a.amount",
        "12a.year",
        "14.0.label",
        "14.0.amount",
        "15",
        "20",
    ];
    let key_idx: usize = kani::any();
    kani::assume(key_idx < KEYS.len());
    let key = KEYS[key_idx];

    let buf: [u8; 5] = kani::any();
    let len: usize = kani::any();
    kani::assume(len <= buf.len());
    kani::assume(buf[..len].iter().all(u8::is_ascii));

    if let Ok(raw) = std::str::from_utf8(&buf[..len]) {
        let val = parse_doc_box_value("w2", key, raw);
        if key == "15" || key == "12a.code" {
            assert!(matches!(val, Value::Enum(_)));
        }
    }
}

#[kani::proof]
#[kani::unwind(10)]
fn parse_doc_box_value_1099r_never_panics() {
    const KEYS: [&str; 8] = ["1", "2a", "4", "7", "11", "15", "18", "payer"];
    let key_idx: usize = kani::any();
    kani::assume(key_idx < KEYS.len());
    let key = KEYS[key_idx];

    let buf: [u8; 5] = kani::any();
    let len: usize = kani::any();
    kani::assume(len <= buf.len());
    kani::assume(buf[..len].iter().all(u8::is_ascii));

    if let Ok(raw) = std::str::from_utf8(&buf[..len]) {
        let val = parse_doc_box_value("1099-r", key, raw);
        if key == "7" {
            assert!(matches!(val, Value::Enum(_)));
        }
    }
}

#[kani::proof]
#[kani::unwind(10)]
fn parse_doc_box_value_1099b_never_panics() {
    const KEYS: [&str; 12] = [
        "1a",
        "1b",
        "1c",
        "1d",
        "1e",
        "2",
        "entry_mode",
        "14",
        "15",
        "lines.0.1d",
        "lines.0.2",
        "lines.1.1a",
    ];
    let key_idx: usize = kani::any();
    kani::assume(key_idx < KEYS.len());
    let key = KEYS[key_idx];

    let buf: [u8; 5] = kani::any();
    let len: usize = kani::any();
    kani::assume(len <= buf.len());
    kani::assume(buf[..len].iter().all(u8::is_ascii));

    if let Ok(raw) = std::str::from_utf8(&buf[..len]) {
        let val = parse_doc_box_value("1099-b", key, raw);
        if key == "2" || key == "entry_mode" || key == "lines.0.2" {
            assert!(matches!(val, Value::Enum(_)));
        }
    }
}
