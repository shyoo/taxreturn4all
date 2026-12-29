//! Bounded Kani model-checking harnesses for `t4a-graph`.

use t4a_money::Money;

use crate::{DerivedNodeDef, Graph, GraphError, Value};

fn build_three_node_dag() -> Graph {
    let mut g = Graph::new();
    g.register_batch(|graph| {
        graph.register_input("in.a", "Input A");
        graph.register_input("in.b", "Input B");
        graph.register_derived(DerivedNodeDef::new(
            "d.1",
            "Derived 1",
            "in.a + 10",
            Vec::new(),
            vec!["in.a".into()],
            |ctx| Value::Money(ctx.get_money("in.a") + Money::from_dollars(10)),
        ))?;
        graph.register_derived(DerivedNodeDef::new(
            "d.2",
            "Derived 2",
            "d.1 + in.b",
            Vec::new(),
            vec!["d.1".into(), "in.b".into()],
            |ctx| Value::Money(ctx.get_money("d.1") + ctx.get_money("in.b")),
        ))?;
        graph.register_derived(DerivedNodeDef::new(
            "d.3",
            "Derived 3",
            "d.1 + d.2",
            Vec::new(),
            vec!["d.1".into(), "d.2".into()],
            |ctx| Value::Money(ctx.get_money("d.1") + ctx.get_money("d.2")),
        ))?;
        Ok(())
    })
    .expect("acyclic 3-node DAG");
    g
}

#[kani::proof]
#[kani::unwind(16)]
fn three_node_dag_set_value_matches_recompute_all() {
    let a1: i32 = kani::any();
    let b1: i32 = kani::any();
    let a2: i32 = kani::any();
    let b2: i32 = kani::any();
    kani::assume((-1_000_000..=1_000_000).contains(&a1));
    kani::assume((-1_000_000..=1_000_000).contains(&b1));
    kani::assume((-1_000_000..=1_000_000).contains(&a2));
    kani::assume((-1_000_000..=1_000_000).contains(&b2));

    let mut inc = build_three_node_dag();
    let mut cold = build_three_node_dag();

    inc.set_input_deferred("in.a", Value::Money(Money::from_cents(a1 as i64)));
    inc.set_input_deferred("in.b", Value::Money(Money::from_cents(b1 as i64)));
    inc.recompute_all();

    inc.set_value("in.a", Value::Money(Money::from_cents(a2 as i64)));
    inc.set_value("in.b", Value::Money(Money::from_cents(b2 as i64)));

    cold.set_input_deferred("in.a", Value::Money(Money::from_cents(a2 as i64)));
    cold.set_input_deferred("in.b", Value::Money(Money::from_cents(b2 as i64)));
    cold.recompute_all();

    for id in ["d.1", "d.2", "d.3"] {
        assert_eq!(inc.get_value(id), cold.get_value(id));
    }
}

#[kani::proof]
#[kani::unwind(16)]
fn deferred_inputs_plus_propagate_matches_recompute_all() {
    let a: i32 = kani::any();
    let b: i32 = kani::any();
    kani::assume((-1_000_000..=1_000_000).contains(&a));
    kani::assume((-1_000_000..=1_000_000).contains(&b));

    let mut deferred = build_three_node_dag();
    let mut cold = build_three_node_dag();

    let mut sources = Vec::new();
    if deferred.set_input_deferred("in.a", Value::Money(Money::from_cents(a as i64))) {
        sources.push("in.a".to_string());
    }
    if deferred.set_input_deferred("in.b", Value::Money(Money::from_cents(b as i64))) {
        sources.push("in.b".to_string());
    }
    deferred.propagate_inputs(&sources);

    cold.set_input_deferred("in.a", Value::Money(Money::from_cents(a as i64)));
    cold.set_input_deferred("in.b", Value::Money(Money::from_cents(b as i64)));
    cold.recompute_all();

    for id in ["in.a", "in.b", "d.1", "d.2", "d.3"] {
        assert_eq!(deferred.get_value(id), cold.get_value(id));
    }
}

#[kani::proof]
#[kani::unwind(16)]
fn reads_self_explicit_override_and_mask_self_soundness() {
    let v1: i32 = kani::any();
    let v2: i32 = kani::any();
    let ov: i32 = kani::any();
    let v3: i32 = kani::any();
    kani::assume((-100_000..=100_000).contains(&v1));
    kani::assume((-100_000..=100_000).contains(&v2));
    kani::assume((-100_000..=100_000).contains(&ov));
    kani::assume((-100_000..=100_000).contains(&v3));

    let mut g = Graph::new();
    g.register_batch(|graph| {
        graph.register_input("in.base", "Base");
        graph.register_derived(DerivedNodeDef::new(
            "d.self",
            "Self",
            "self",
            Vec::new(),
            vec!["in.base".into(), "d.self".into()],
            |ctx| {
                let current = ctx.get("d.self");
                if current.is_absent() {
                    Value::Money(ctx.get_money("in.base"))
                } else {
                    current.clone()
                }
            },
        ))?;
        Ok(())
    })
    .expect("self-reading node is not a cycle");

    // Without an explicit override, `mask_self` hides prior derived value so updates track `in.base`.
    g.set_value("in.base", Value::Money(Money::from_cents(v1 as i64)));
    assert_eq!(
        g.get_value("d.self"),
        &Value::Money(Money::from_cents(v1 as i64))
    );
    g.set_value("in.base", Value::Money(Money::from_cents(v2 as i64)));
    assert_eq!(
        g.get_value("d.self"),
        &Value::Money(Money::from_cents(v2 as i64))
    );

    // Setting an explicit derived override disables `mask_self` for that node.
    g.set_value("d.self", Value::Money(Money::from_cents(ov as i64)));
    g.set_value("in.base", Value::Money(Money::from_cents(v3 as i64)));
    assert_eq!(
        g.get_value("d.self"),
        &Value::Money(Money::from_cents(ov as i64))
    );

    // Clearing the override re-enables `mask_self` and restores computed output.
    g.set_value("d.self", Value::Absent);
    assert_eq!(
        g.get_value("d.self"),
        &Value::Money(Money::from_cents(v3 as i64))
    );
    g.recompute_all();
    assert_eq!(
        g.get_value("d.self"),
        &Value::Money(Money::from_cents(v3 as i64))
    );
}

#[kani::proof]
#[kani::unwind(16)]
fn direct_two_node_cycle_refused_by_register_batch() {
    let a_first: bool = kani::any();
    let mut g = Graph::new();
    let res = g.register_batch(|graph| {
        let def_a = DerivedNodeDef::new(
            "cycle.a",
            "A",
            "cycle.b",
            Vec::new(),
            vec!["cycle.b".into()],
            |ctx| Value::Money(ctx.get_money("cycle.b")),
        );
        let def_b = DerivedNodeDef::new(
            "cycle.b",
            "B",
            "cycle.a",
            Vec::new(),
            vec!["cycle.a".into()],
            |ctx| Value::Money(ctx.get_money("cycle.a")),
        );
        if a_first {
            graph.register_derived(def_a)?;
            graph.register_derived(def_b)?;
        } else {
            graph.register_derived(def_b)?;
            graph.register_derived(def_a)?;
        }
        Ok(())
    });

    assert!(matches!(res, Err(GraphError::CycleDetected(_))));
}
