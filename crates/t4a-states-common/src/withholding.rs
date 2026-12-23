//! State-filtered W-2 wages and W-2 / 1099 / W-2G withholding aggregation.

use t4a_graph::EvalContext;
use t4a_money::Money;

/// Fact-graph dependency patterns required by [`sum_state_w2_wages`].
pub const STATE_W2_WAGES_DEPS: &[&str] = &["us.w2.*.box16", "us.w2.*.box15"];

/// Fact-graph dependency patterns required by [`sum_state_w2_withholding`].
pub const STATE_W2_WITHHOLDING_DEPS: &[&str] = &["us.w2.*.box17", "us.w2.*.box15"];

/// Fact-graph dependency patterns required by [`sum_state_1099_withholding`].
pub const STATE_1099_WITHHOLDING_DEPS: &[&str] = &[
    "us.w2g.*.box15",
    "us.w2g.*.box13",
    "us.1099-r.*.box14",
    "us.1099-r.*.box15",
    "us.1099-int.*.box17",
    "us.1099-int.*.box15",
    "us.1099-div.*.box16",
    "us.1099-div.*.box14",
    "us.1099-misc.*.box16",
    "us.1099-misc.*.box17",
    "us.1099-nec.*.box5",
    "us.1099-nec.*.box6",
    "us.1099-oid.*.box14",
    "us.1099-oid.*.box12",
    "us.1099-k.*.box8",
    "us.1099-k.*.box6",
];

fn sum_matching_box(
    ctx: &EvalContext,
    amount_pattern: &str,
    amount_box: &str,
    state_box: &str,
    state_code: &str,
) -> Money {
    let target = state_code.trim();
    let mut total = Money::ZERO;
    for (id, value) in ctx.query(amount_pattern) {
        let Some(prefix) = id.strip_suffix(amount_box) else {
            continue;
        };
        let state_id = format!("{prefix}{state_box}");
        if ctx
            .get_str(&state_id)
            .is_some_and(|st| st.trim().eq_ignore_ascii_case(target))
        {
            total += value.as_money().unwrap_or(Money::ZERO);
        }
    }
    total
}

/// Sums W-2 Box 16 state wages where Box 15 matches `state_code` (case-insensitive).
pub fn sum_state_w2_wages(ctx: &EvalContext, state_code: &str) -> Money {
    sum_matching_box(ctx, "us.w2.*.box16", ".box16", ".box15", state_code)
}

/// Sums W-2 Box 17 state income tax withheld where Box 15 matches `state_code` (case-insensitive).
pub fn sum_state_w2_withholding(ctx: &EvalContext, state_code: &str) -> Money {
    sum_matching_box(ctx, "us.w2.*.box17", ".box17", ".box15", state_code)
}

/// Sums state income tax withheld across W-2G, 1099-R, 1099-INT, 1099-DIV, 1099-MISC, 1099-NEC,
/// 1099-OID, and 1099-K where the corresponding state code box matches `state_code`
/// (case-insensitive).
pub fn sum_state_1099_withholding(ctx: &EvalContext, state_code: &str) -> Money {
    const SPECS: &[(&str, &str, &str)] = &[
        ("us.w2g.*.box15", ".box15", ".box13"),
        ("us.1099-r.*.box14", ".box14", ".box15"),
        ("us.1099-int.*.box17", ".box17", ".box15"),
        ("us.1099-div.*.box16", ".box16", ".box14"),
        ("us.1099-misc.*.box16", ".box16", ".box17"),
        ("us.1099-nec.*.box5", ".box5", ".box6"),
        ("us.1099-oid.*.box14", ".box14", ".box12"),
        ("us.1099-k.*.box8", ".box8", ".box6"),
    ];

    let mut total = Money::ZERO;
    for &(pattern, tax_box, state_box) in SPECS {
        total += sum_matching_box(ctx, pattern, tax_box, state_box, state_code);
    }
    total
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeMap;
    use t4a_graph::Value;

    fn d(dollars: i64) -> Value {
        Value::Money(Money::from_dollars(dollars))
    }

    #[test]
    fn sums_w2_wages_and_withholding_filtered_case_insensitively() {
        let mut values = BTreeMap::new();
        values.insert("us.w2.0.box15".into(), Value::Text("ma".into()));
        values.insert("us.w2.0.box16".into(), d(60_000));
        values.insert("us.w2.0.box17".into(), d(3_000));
        values.insert("us.w2.1.box15".into(), Value::Text("NY".into()));
        values.insert("us.w2.1.box16".into(), d(40_000));
        values.insert("us.w2.1.box17".into(), d(2_500));
        values.insert("us.w2.2.box15".into(), Value::Enum(" MA ".into()));
        values.insert("us.w2.2.box16".into(), d(15_000));
        values.insert("us.w2.2.box17".into(), d(750));
        // Unlabeled W-2 should not be included
        values.insert("us.w2.3.box16".into(), d(10_000));
        values.insert("us.w2.3.box17".into(), d(500));

        let mut deps: Vec<String> = Vec::new();
        deps.extend(STATE_W2_WAGES_DEPS.iter().map(|&s| s.to_string()));
        deps.extend(STATE_W2_WITHHOLDING_DEPS.iter().map(|&s| s.to_string()));
        let ctx = EvalContext::for_node(&values, "test.w2", &deps);

        assert_eq!(sum_state_w2_wages(&ctx, "MA"), Money::from_dollars(75_000));
        assert_eq!(
            sum_state_w2_withholding(&ctx, "ma"),
            Money::from_dollars(3_750)
        );
        assert_eq!(sum_state_w2_wages(&ctx, "ny"), Money::from_dollars(40_000));
        assert_eq!(sum_state_w2_withholding(&ctx, "TX"), Money::ZERO);
    }

    #[test]
    fn sums_all_1099_and_w2g_state_withholding_types() {
        let mut values = BTreeMap::new();
        // Matching state ("IL") across all 8 non-W-2 document kinds
        values.insert("us.w2g.0.box13".into(), Value::Text("IL".into()));
        values.insert("us.w2g.0.box15".into(), d(100));
        values.insert("us.1099-r.0.box15".into(), Value::Text("il".into()));
        values.insert("us.1099-r.0.box14".into(), d(200));
        values.insert("us.1099-int.0.box15".into(), Value::Text("IL".into()));
        values.insert("us.1099-int.0.box17".into(), d(30));
        values.insert("us.1099-div.0.box14".into(), Value::Text("IL".into()));
        values.insert("us.1099-div.0.box16".into(), d(40));
        values.insert("us.1099-misc.0.box17".into(), Value::Text("IL".into()));
        values.insert("us.1099-misc.0.box16".into(), d(50));
        values.insert("us.1099-nec.0.box6".into(), Value::Text("IL".into()));
        values.insert("us.1099-nec.0.box5".into(), d(60));
        values.insert("us.1099-oid.0.box12".into(), Value::Text("IL".into()));
        values.insert("us.1099-oid.0.box14".into(), d(70));
        values.insert("us.1099-k.0.box6".into(), Value::Text("IL".into()));
        values.insert("us.1099-k.0.box8".into(), d(80));

        // Different state ("WI") should be excluded
        values.insert("us.1099-r.1.box15".into(), Value::Text("WI".into()));
        values.insert("us.1099-r.1.box14".into(), d(9_999));

        let deps: Vec<String> = STATE_1099_WITHHOLDING_DEPS
            .iter()
            .map(|&s| s.to_string())
            .collect();
        let ctx = EvalContext::for_node(&values, "test.1099", &deps);

        // 100 + 200 + 30 + 40 + 50 + 60 + 70 + 80 = 630
        assert_eq!(
            sum_state_1099_withholding(&ctx, "IL"),
            Money::from_dollars(630)
        );
        assert_eq!(
            sum_state_1099_withholding(&ctx, "WI"),
            Money::from_dollars(9_999)
        );
    }
}
