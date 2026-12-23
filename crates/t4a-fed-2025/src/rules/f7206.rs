//! Form 7206: Self-Employed Health Insurance Deduction — TY2025
use super::*;

const C: &str = "Form 7206 (2025) lines 1-14; i7206 (2025) pp.1-3; i1040gi (2025) pp.94-95";

pub fn register(g: &mut Graph) -> Result<(), GraphError> {
    for n in 0..5 {
        register_business_f7206(g, n)?;
    }

    // Schedule 1 line 17: Total self-employed health insurance deduction
    money(
        g,
        "us.sch1.l17",
        "Self-employed health insurance deduction",
        "Sum of Form 7206 line 14 for all businesses",
        C,
        &[
            "us.f7206.0.l14",
            "us.f7206.1.l14",
            "us.f7206.2.l14",
            "us.f7206.3.l14",
            "us.f7206.4.l14",
        ],
        |c| {
            (0..5)
                .map(|n| c.get_money(&format!("us.f7206.{n}.l14")))
                .sum()
        },
    )?;

    Ok(())
}

fn register_business_f7206(g: &mut Graph, n: usize) -> Result<(), GraphError> {
    let p = format!("us.f7206.{n}");
    let schc_p = format!("us.schc.{n}");

    // Line 1: Health insurance premiums paid
    money(
        g,
        &format!("{p}.l1"),
        "Health insurance premiums paid",
        "Premiums paid for health insurance established under this business",
        C,
        &[
            &format!("{schc_p}.sehi.premiums"),
            &format!("{p}.health_premiums"),
            "us.self_employed_health_insurance_premiums",
            "us.sehi.marketplace_aptc_or_ptc",
        ],
        {
            let schc_p = schc_p.clone();
            let p = p.clone();
            move |c| {
                if c.get_bool("us.sehi.marketplace_aptc_or_ptc") {
                    unsupported(c, "unsupported.sehi.ptc_interaction", C);
                }
                let specific = c.get_money(&format!("{schc_p}.sehi.premiums"))
                    + c.get_money(&format!("{p}.health_premiums"));
                if !specific.is_zero() {
                    return specific;
                }
                if n == 0 {
                    c.get_money("us.self_employed_health_insurance_premiums")
                } else {
                    Money::ZERO
                }
            }
        },
    )?;

    // Line 2: Qualified long-term care premiums (age-limited)
    money(
        g,
        &format!("{p}.l2"),
        "Qualified long-term care premiums",
        "Smaller of payments or age limits",
        C,
        &[
            &format!("{schc_p}.sehi.ltc_deductible"),
            &format!("{p}.ltc_premiums"),
            &format!("{schc_p}.sehi.ltc.*.premium"),
            &format!("{schc_p}.sehi.ltc.*.age"),
            "us.taxpayer.dob",
        ],
        {
            let schc_p = schc_p.clone();
            let p = p.clone();
            move |c| {
                let direct = c.get_money(&format!("{schc_p}.sehi.ltc_deductible"));
                if !direct.is_zero() {
                    return direct;
                }
                let mut sum = Money::ZERO;
                let limits = &Params::load().ltc_premium_limit;
                let ltc_direct = c.get_money(&format!("{p}.ltc_premiums"));
                if !ltc_direct.is_zero() {
                    let age = c
                        .get_date("us.taxpayer.dob")
                        .map(|d| d.age_on(2025, 12, 31))
                        .unwrap_or(40);
                    let cap = limits.limit_for_age(age);
                    sum += ltc_direct.min(cap);
                }
                let ltc_entries = c.query(&format!("{schc_p}.sehi.ltc.*.premium"));
                for (id, val) in ltc_entries {
                    let prefix = id.trim_end_matches("premium");
                    let age = c.get_integer(&format!("{prefix}age")) as i32;
                    let cap = limits.limit_for_age(age);
                    let paid = val.as_money().unwrap_or(Money::ZERO);
                    sum += paid.min(cap);
                }
                sum
            }
        },
    )?;

    // Line 3: Add lines 1 and 2
    money(
        g,
        &format!("{p}.l3"),
        "Total health and LTC premiums",
        "Line 1 + Line 2",
        C,
        &[&format!("{p}.l1"), &format!("{p}.l2")],
        {
            let p = p.clone();
            move |c| c.get_money(&format!("{p}.l1")) + c.get_money(&format!("{p}.l2"))
        },
    )?;

    // Line 4: Net profit from the business
    money(
        g,
        &format!("{p}.l4"),
        "Net profit from this business",
        "Schedule C net profit if positive",
        C,
        &[&format!("{schc_p}.l31")],
        {
            let schc_p = schc_p.clone();
            move |c| c.get_money(&format!("{schc_p}.l31")).non_negative()
        },
    )?;

    // Line 5: Total of all net profits from profitable businesses
    money(
        g,
        &format!("{p}.l5"),
        "Total net profits across profitable businesses",
        "Sum of profitable Schedule C businesses",
        C,
        &[
            "us.schc.0.l31",
            "us.schc.1.l31",
            "us.schc.2.l31",
            "us.schc.3.l31",
            "us.schc.4.l31",
        ],
        |c| {
            (0..5)
                .map(|k| c.get_money(&format!("us.schc.{k}.l31")).non_negative())
                .sum()
        },
    )?;

    // Line 10: Net profit less SE and retirement plan deductions
    money(
        g,
        &format!("{p}.l10"),
        "Net profit less SE and plan deductions",
        "Line 4 - Line 7 (SE tax share) - Line 9 (plan deductions)",
        C,
        &[
            &format!("{schc_p}.l31"),
            &format!("{schc_p}.sehi.retirement_plan_deduction"),
            "us.sch1.l15",
            "us.sch1.l16",
            "us.schc.0.l31",
            "us.schc.1.l31",
            "us.schc.2.l31",
            "us.schc.3.l31",
            "us.schc.4.l31",
        ],
        {
            let schc_p = schc_p.clone();
            move |c| {
                let l4 = c.get_money(&format!("{schc_p}.l31")).non_negative();
                if l4.is_zero() {
                    return Money::ZERO;
                }
                let total_positive: Money = (0..5)
                    .map(|k| c.get_money(&format!("us.schc.{k}.l31")).non_negative())
                    .sum();

                let se_tax = c.get_money("us.sch1.l15");
                let line7 = if total_positive > Money::ZERO {
                    let ratio = l4.ratio(total_positive).unwrap_or(Rate::ZERO);
                    se_tax.mul_rate(ratio)
                } else {
                    Money::ZERO
                };

                let plan_ded = {
                    let spec = c.get_money(&format!("{schc_p}.sehi.retirement_plan_deduction"));
                    if !spec.is_zero() {
                        spec
                    } else if n == 0 {
                        c.get_money("us.sch1.l16")
                    } else {
                        Money::ZERO
                    }
                };

                (l4 - line7 - plan_ded).non_negative()
            }
        },
    )?;

    // Line 14: Self-employed health insurance deduction for this business (min(line 3, line 10))
    money(
        g,
        &format!("{p}.l14"),
        "Self-employed health insurance deduction for business",
        "min(Line 3, Line 10)",
        C,
        &[&format!("{p}.l3"), &format!("{p}.l10")],
        {
            let p = p.clone();
            move |c| {
                c.get_money(&format!("{p}.l3"))
                    .min(c.get_money(&format!("{p}.l10")))
            }
        },
    )?;

    Ok(())
}
