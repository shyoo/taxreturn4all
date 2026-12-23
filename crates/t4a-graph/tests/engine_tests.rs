use std::time::Instant;
use t4a_graph::{Citation, DerivedNodeDef, Graph, GraphError, Severity, Value};
use t4a_money::Money;

#[test]
fn test_w2_aggregation_and_incremental_recompute() {
    let mut graph = Graph::new();

    // Register input labels
    graph.register_input("us.filing_status", "Filing status");
    graph.register_input("us.w2.0.box1", "W-2 #1 Box 1 Wages");
    graph.register_input("us.w2.1.box1", "W-2 #2 Box 1 Wages");

    // Register line 1: sum of all W-2 box 1
    graph
        .register_derived(DerivedNodeDef::new(
            "us.demo.l1",
            "Total wages",
            "Sum of all W-2 Box 1 wages",
            vec![Citation::new("Demo Form Line 1")],
            vec!["us.w2.*.box1".to_string()],
            |ctx| Value::Money(ctx.sum_money("us.w2.*.box1")),
        ))
        .unwrap();

    // Register line 2: standard deduction based on filing status
    graph
        .register_derived(DerivedNodeDef::new(
            "us.demo.l2",
            "Standard deduction",
            "MFJ: $20,000; Single: $10,000",
            vec![Citation::new("Demo Rev. Proc.")],
            vec!["us.filing_status".to_string()],
            |ctx| {
                let status = ctx.get_str("us.filing_status").unwrap_or("single");
                let deduction = if status == "mfj" {
                    Money::from_dollars(20_000)
                } else {
                    Money::from_dollars(10_000)
                };
                Value::Money(deduction)
            },
        ))
        .unwrap();

    // Register line 3: taxable income = max(0, l1 - l2)
    graph
        .register_derived(DerivedNodeDef::new(
            "us.demo.l3",
            "Taxable income",
            "max(0, line 1 - line 2)",
            vec![Citation::new("Demo Form Line 3")],
            vec!["us.demo.l1".to_string(), "us.demo.l2".to_string()],
            |ctx| {
                let l1 = ctx.get_money("us.demo.l1");
                let l2 = ctx.get_money("us.demo.l2");
                let taxable = (l1 - l2).non_negative();
                Value::Money(taxable)
            },
        ))
        .unwrap();

    // Set filing status to single
    let changed = graph.set_value("us.filing_status", Value::Enum("single".to_string()));
    assert!(changed.contains(&"us.filing_status".to_string()));
    assert!(changed.contains(&"us.demo.l2".to_string()));
    assert_eq!(
        graph.get_value("us.demo.l2"),
        &Value::Money(Money::from_dollars(10_000))
    );
    assert_eq!(
        graph.get_value("us.demo.l3"),
        &Value::Money(Money::from_dollars(0))
    );

    // Add first W-2 wages: $50,000
    let changed = graph.set_value("us.w2.0.box1", Value::Money(Money::from_dollars(50_000)));
    assert!(changed.contains(&"us.w2.0.box1".to_string()));
    assert!(changed.contains(&"us.demo.l1".to_string()));
    assert!(changed.contains(&"us.demo.l3".to_string()));
    assert_eq!(
        graph.get_value("us.demo.l1"),
        &Value::Money(Money::from_dollars(50_000))
    );
    assert_eq!(
        graph.get_value("us.demo.l3"),
        &Value::Money(Money::from_dollars(40_000))
    );

    // Add second W-2 wages: $30,000
    let changed = graph.set_value("us.w2.1.box1", Value::Money(Money::from_dollars(30_000)));
    assert!(changed.contains(&"us.demo.l1".to_string()));
    assert_eq!(
        graph.get_value("us.demo.l1"),
        &Value::Money(Money::from_dollars(80_000))
    );
    assert_eq!(
        graph.get_value("us.demo.l3"),
        &Value::Money(Money::from_dollars(70_000))
    );

    // Changing filing status to MFJ should update deduction to $20,000 and taxable income to $60,000
    let changed = graph.set_value("us.filing_status", Value::Enum("mfj".to_string()));
    assert!(changed.contains(&"us.demo.l2".to_string()));
    assert!(changed.contains(&"us.demo.l3".to_string()));
    assert_eq!(
        graph.get_value("us.demo.l2"),
        &Value::Money(Money::from_dollars(20_000))
    );
    assert_eq!(
        graph.get_value("us.demo.l3"),
        &Value::Money(Money::from_dollars(60_000))
    );

    // Check explanation trace
    let exp = graph.explain("us.demo.l3").unwrap();
    assert_eq!(exp.id, "us.demo.l3");
    assert_eq!(exp.formula, "max(0, line 1 - line 2)");
    assert_eq!(exp.value, Some("60000.00".to_string()));
    assert_eq!(exp.inputs.len(), 2);
    assert_eq!(exp.citations[0].text, "Demo Form Line 3");
}

#[test]
fn test_cycle_detection() {
    let mut graph = Graph::new();

    // Node A depends on Node B
    graph
        .register_derived(DerivedNodeDef::new(
            "node.a",
            "Node A",
            "node.b",
            vec![],
            vec!["node.b".to_string()],
            |ctx| ctx.get("node.b").clone(),
        ))
        .unwrap();

    // Node B depends on Node A (Cycle!)
    let res = graph.register_derived(DerivedNodeDef::new(
        "node.b",
        "Node B",
        "node.a",
        vec![],
        vec!["node.a".to_string()],
        |ctx| ctx.get("node.a").clone(),
    ));

    match res {
        Err(GraphError::CycleDetected(path)) => {
            assert!(path.contains("node.a"));
            assert!(path.contains("node.b"));
        }
        _ => panic!("Expected cycle detection error, got {:?}", res),
    }
}

#[test]
fn test_diagnostics_emission() {
    let mut graph = Graph::new();
    graph.register_input("us.income", "Total income");

    graph
        .register_derived(DerivedNodeDef::new(
            "us.demo.check",
            "Check rules",
            "Verify income limit",
            vec![],
            vec!["us.income".to_string()],
            |ctx| {
                let inc = ctx.get_money("us.income");
                if inc > Money::from_dollars(1_000_000) {
                    ctx.emit_warning(
                        "Very high income triggers extra review",
                        vec!["us.income".to_string()],
                        Some("Demo Pub 1".to_string()),
                    );
                }
                Value::Money(inc)
            },
        ))
        .unwrap();

    graph.set_value("us.income", Value::Money(Money::from_dollars(500_000)));
    assert!(graph.get_diagnostics().is_empty());

    graph.set_value("us.income", Value::Money(Money::from_dollars(2_000_000)));
    let diags = graph.get_diagnostics();
    assert_eq!(diags.len(), 1);
    assert_eq!(diags[0].severity, Severity::Warning);
    assert_eq!(diags[0].ids, vec!["us.income".to_string()]);
    let by_node: Vec<_> = graph.diagnostics_by_node().collect();
    assert_eq!(by_node.len(), 1);
    assert_eq!(by_node[0].0, "us.demo.check");

    // Re-evaluation replaces the node's diagnostics, so a corrected input clears them.
    graph.set_value("us.income", Value::Money(Money::from_dollars(500_000)));
    assert_eq!(graph.diagnostics_by_node().count(), 0);
}

#[test]
fn test_incremental_recompute_benchmark() {
    let mut graph = Graph::new();

    // Create a chain of 20 derived nodes
    graph.register_input("chain.0", "Chain 0");
    for i in 1..=20 {
        let prev = format!("chain.{}", i - 1);
        let curr = format!("chain.{i}");
        let label = format!("Chain {i}");
        graph
            .register_derived(DerivedNodeDef::new(
                curr.clone(),
                label,
                format!("{prev} + 1"),
                vec![],
                vec![prev.clone()],
                move |ctx| {
                    let v = ctx.get_money(&prev);
                    Value::Money(v + Money::from_dollars(1))
                },
            ))
            .unwrap();
    }

    graph.set_value("chain.0", Value::Money(Money::from_dollars(100)));
    assert_eq!(
        graph.get_value("chain.20"),
        &Value::Money(Money::from_dollars(120))
    );

    // Benchmark 1000 single-input mutations
    let start = Instant::now();
    let iters = 1000;
    for i in 0..iters {
        graph.set_value("chain.0", Value::Money(Money::from_dollars(100 + i)));
    }
    let duration = start.elapsed();
    let per_recompute = duration / iters as u32;

    println!(
        "Benchmark: 1000 recomputes of 20-node chain took {:?} (average {:?} per recompute)",
        duration, per_recompute
    );

    // Requirement: recompute should take well under 1ms (1000 microseconds)
    assert!(
        per_recompute.as_micros() < 500,
        "Recompute took {:?}, expected well under 1ms",
        per_recompute
    );
}

#[test]
#[should_panic(expected = "read undeclared dependency demo.f1.secret")]
fn undeclared_read_is_refused() {
    // A rule that reads an id it did not declare would never be recomputed when that id changes.
    let mut graph = Graph::new();
    graph.register_input("demo.f1.declared", "Declared input");
    graph.register_input("demo.f1.secret", "Undeclared input");
    graph
        .register_derived(DerivedNodeDef::new(
            "demo.f1.l1",
            "Sneaky line",
            "declared + secret",
            vec![Citation::new("Demo Form Line 1")],
            vec!["demo.f1.declared".to_string()],
            |ctx| Value::Money(ctx.get_money("demo.f1.declared") + ctx.get_money("demo.f1.secret")),
        ))
        .unwrap();
    graph.set_value("demo.f1.declared", Value::Money(Money::from_dollars(1)));
}
