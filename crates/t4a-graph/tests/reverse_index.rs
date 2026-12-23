use t4a_graph::{Citation, DerivedNodeDef, Graph, GraphError, Value};
use t4a_money::Money;

fn derived(id: &str, dep: &str) -> DerivedNodeDef {
    let pattern = dep.to_owned();
    DerivedNodeDef::new(
        id,
        id,
        "sum dependency",
        vec![Citation::new("Synthetic engine test")],
        vec![pattern.clone()],
        move |c| {
            Value::Money(if pattern.contains('*') {
                c.sum_money(&pattern)
            } else {
                c.get_money(&pattern)
            })
        },
    )
}

#[test]
fn new_inputs_exact_wildcard_overlap_and_deletions_remain_incremental() {
    let mut g = Graph::new();
    g.register_batch(|g| {
        g.register_derived(derived("test.exact", "test.input.0"))?;
        g.register_derived(derived("test.aggregate", "test.input.*"))?;
        g.register_derived(derived("test.downstream", "test.aggregate"))
    })
    .unwrap();
    g.recompute_all();
    for (id, value) in [
        ("test.input.0", Value::Money(Money::from_dollars(1))),
        ("test.input.1", Value::Money(Money::from_dollars(2))),
        ("test.input.0", Value::Absent),
        ("test.input.1", Value::Absent),
        ("test.input.0", Value::Money(Money::from_dollars(3))),
    ] {
        g.set_value(id, value);
        let incremental = g.values().clone();
        g.recompute_all();
        assert_eq!(&incremental, g.values());
    }
    // Rebuild must invalidate cached wildcard matches when new rules are installed.
    g.register_derived(derived("test.later", "test.input.*"))
        .unwrap();
    g.set_value("test.input.0", Value::Money(Money::from_dollars(5)));
    assert_eq!(
        g.get_value("test.later"),
        &Value::Money(Money::from_dollars(5))
    );
}

#[test]
fn batch_registration_still_refuses_cross_form_cycles() {
    let mut g = Graph::new();
    let error = g
        .register_batch(|g| {
            g.register_derived(derived("form_a.line", "form_b.line"))?;
            g.register_derived(derived("form_b.line", "form_a.line"))
        })
        .unwrap_err();
    assert!(matches!(error, GraphError::CycleDetected(_)));
}

#[test]
fn reads_and_prefix_queries_handle_unread_and_zero_segment_wildcards() {
    let mut g = Graph::new();
    g.register_input("test.unread.registered", "unread registered");
    g.register_batch(|g| {
        g.register_derived(derived("test.exact", "test.exact.input"))?;
        g.register_derived(derived("test.wildcard", "test.grp.**"))
    })
    .unwrap();

    // Unread inputs remain unreported even after registration and set_value (which inserts empty reverse entries).
    assert!(!g.reads("test.unread.registered"));
    g.set_value("test.unread.set", Value::Money(Money::from_dollars(99)));
    assert!(!g.reads("test.unread.registered"));
    assert!(!g.reads("test.unread.set"));
    assert!(!g.reads("test.grp2.0.val"));

    // Exact and wildcard matches (including dynamic unseen ids and zero-segment `**`).
    assert!(g.reads("test.exact.input"));
    assert!(g.reads("test.grp"));
    assert!(g.reads("test.grp.0.val"));
    assert!(g.reads("test.grp.99.nested.val"));

    // `**` matches both `"test.grp"` and `"test.grp.0.val"`, excluding `"test.grp2.0.val"`.
    g.set_value("test.grp", Value::Money(Money::from_dollars(10)));
    g.set_value("test.grp.0.val", Value::Money(Money::from_dollars(25)));
    g.set_value("test.grp2.0.val", Value::Money(Money::from_dollars(100)));
    assert_eq!(
        g.get_value("test.wildcard"),
        &Value::Money(Money::from_dollars(35))
    );
}

#[test]
fn deferred_inputs_then_recompute_all_matches_incremental_and_stays_incremental() {
    let build = || {
        let mut g = Graph::new();
        g.register_batch(|g| {
            g.register_derived(derived("test.exact", "test.input.0"))?;
            g.register_derived(derived("test.aggregate", "test.input.*"))?;
            g.register_derived(derived("test.downstream", "test.aggregate"))
        })
        .unwrap();
        g
    };

    let mut incremental = build();
    incremental.recompute_all();
    incremental.set_value("test.input.0", Value::Money(Money::from_dollars(10)));
    incremental.set_value("test.input.1", Value::Money(Money::from_dollars(25)));

    let mut deferred = build();
    assert!(deferred.set_input_deferred("test.input.0", Value::Money(Money::from_dollars(10))));
    assert!(!deferred.set_input_deferred("test.input.0", Value::Money(Money::from_dollars(10))));
    assert!(deferred.set_input_deferred("test.input.1", Value::Money(Money::from_dollars(25))));
    deferred.recompute_all();
    assert_eq!(deferred.values(), incremental.values());

    // Subsequent incremental updates must still populate lazy wildcard reverse edges.
    deferred.set_value("test.input.1", Value::Money(Money::from_dollars(40)));
    assert_eq!(
        deferred.get_value("test.downstream"),
        &Value::Money(Money::from_dollars(50))
    );
    deferred.set_value("test.input.2", Value::Money(Money::from_dollars(5)));
    assert_eq!(
        deferred.get_value("test.downstream"),
        &Value::Money(Money::from_dollars(55))
    );
}
