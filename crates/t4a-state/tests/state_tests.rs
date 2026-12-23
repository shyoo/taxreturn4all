use std::sync::Arc;
use t4a_graph::{Graph, Value};
use t4a_model::ResidencyKind;
use t4a_money::Money;
use t4a_state::{DemoStateModule, StateModule, StateRegistry};

#[test]
fn test_state_registry() {
    let mut registry = StateRegistry::new();
    let demo = Arc::new(DemoStateModule::new(2025));
    registry.register(demo);

    assert_eq!(
        registry.available_states(2025),
        vec!["demo_state".to_string()]
    );
    assert!(registry.get("demo_state", 2025).is_some());
    assert!(registry.get("ca", 2025).is_none());
    assert!(registry.supports_residency("demo_state", 2025, ResidencyKind::FullYearResident));
    assert!(!registry.supports_residency("demo_state", 2025, ResidencyKind::Nonresident));
}

#[test]
fn test_demo_state_module_consumes_federal_result() {
    let mut graph = Graph::new();

    // Setup federal nodes
    graph.register_input("us.demo.l3", "Federal AGI");
    graph.set_value("us.demo.l3", Value::Money(Money::from_dollars(60_000)));

    // Setup W-2 state withholding
    graph.register_input("us.w2.0.box17", "W-2 #1 State Withholding");
    graph.set_value("us.w2.0.box17", Value::Money(Money::from_dollars(3_000)));

    // Register state rules
    let state_mod = DemoStateModule::new(2025);
    state_mod.register_rules(&mut graph).unwrap();

    // Recompute
    graph.recompute_all();

    // State starting income should equal federal AGI ($60,000)
    assert_eq!(
        graph.get_value("demo_state.f1.l1"),
        &Value::Money(Money::from_dollars(60_000))
    );

    // State taxable income = 60,000 - 5,000 (exemption) = $55,000
    assert_eq!(
        graph.get_value("demo_state.f1.l3"),
        &Value::Money(Money::from_dollars(55_000))
    );

    // State tax = 5% of 55,000 = $2,750
    assert_eq!(
        graph.get_value("demo_state.f1.l4"),
        &Value::Money(Money::from_dollars(2_750))
    );

    // State withholding = $3,000
    assert_eq!(
        graph.get_value("demo_state.f1.l5"),
        &Value::Money(Money::from_dollars(3_000))
    );

    // State refund = 3,000 - 2,750 = $250
    assert_eq!(
        graph.get_value("demo_state.f1.l6"),
        &Value::Money(Money::from_dollars(250))
    );
}
