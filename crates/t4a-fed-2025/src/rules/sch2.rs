use super::*;
const C: &str = "Schedule 2 (2025) pp.1-2; i1040 (2025) pp.111-115";
pub fn register(g: &mut Graph) -> Result<(), GraphError> {
    for (line, label, dep) in [
        ("1a", "Excess advance PTC repayment", "us.f8962.l29"),
        (
            "1b",
            "New vehicle credit repayment",
            "us.f8936.scha.part2.l4a",
        ),
        (
            "1c",
            "Used vehicle credit repayment",
            "us.f8936.scha.part4.l4a",
        ),
        ("1d", "Net EPE recapture", "us.f4255.l2a.l"),
        ("1e", "Excessive EPE payment", "us.f4255.excess_payment"),
        ("1f", "EPE penalty", "us.f4255.penalty"),
        ("1y", "Other tax additions", "us.other_additions_to_tax"),
        ("5", "Unreported tip FICA", "us.f4137.l13"),
        ("6", "Uncollected wage FICA", "us.f8919.l13"),
        ("9", "Household employment taxes", "us.schh.l26"),
        (
            "14",
            "Timeshare installment interest",
            "us.installment.timeshare_interest",
        ),
        (
            "15",
            "Large installment sale interest",
            "us.installment.large_sale_interest",
        ),
        ("16", "Low-income housing recapture", "us.f8611.l14"),
        ("19", "EPE recapture", "us.f4255.l1d.l"),
        ("20", "Section 965 memo installment", "us.f965a.l4"),
        ("17a", "Other credit recapture", "us.other_credit_recapture"),
        ("17b", "Mortgage subsidy recapture", "us.f8828.l21"),
        ("17c", "HSA distribution additional tax", "us.f8889.l17b"),
        ("17d", "HSA eligibility additional tax", "us.f8889.l21"),
        ("17e", "Archer MSA additional tax", "us.f8853.l9b"),
        ("17f", "Medicare MSA additional tax", "us.f8853.l13b"),
    ] {
        if matches!(line, "1a" | "9" | "17c" | "17d") {
            sum(g, &format!("us.sch2.l{line}"), label, C, &[dep])?;
        } else {
            boundary(g, &format!("us.sch2.l{line}"), label, C, &[dep])?;
        }
    }
    sum(g, "us.sch2.l4", "Self-employment tax", C, &["us.schse.l12"])?;
    for a in "ghijklmnopqz".chars() {
        boundary(
            g,
            &format!("us.sch2.l17{a}"),
            "Other additional tax",
            C,
            &[&format!("us.other_tax.l17{a}")],
        )?;
    }
    sum(
        g,
        "us.sch2.l1z",
        "Total additions to tax",
        C,
        &[
            "us.sch2.l1a",
            "us.sch2.l1b",
            "us.sch2.l1c",
            "us.sch2.l1d",
            "us.sch2.l1e",
            "us.sch2.l1f",
            "us.sch2.l1y",
        ],
    )?;
    sum(
        g,
        "us.sch2.l2",
        "Alternative minimum tax",
        C,
        &["us.f6251.l11"],
    )?;
    sum(
        g,
        "us.sch2.l3",
        "Tax from Schedule 2",
        C,
        &["us.sch2.l1z", "us.sch2.l2"],
    )?;
    sum(
        g,
        "us.sch2.l7",
        "Additional FICA",
        C,
        &["us.sch2.l5", "us.sch2.l6"],
    )?;
    money(
        g,
        "us.sch2.l8",
        "Additional retirement account taxes",
        "Form 5329 or direct code-1/no-exception distribution × Params.core.early_distribution_rate",
        C,
        &[
            "us.f5329.additional_tax",
            "us.early_distribution.is_code1_no_exception",
            "us.early_distribution.taxable",
        ],
        |c| {
            let computed = c.get_money("us.f5329.additional_tax");
            // The direct entry describes a distribution the 1099-R/Form 5329 rules may
            // already tax; summing both would count it twice.
            if !computed.is_zero() && !c.get_money("us.early_distribution.taxable").is_zero() {
                unsupported(c, "us.early_distribution.taxable", C);
            }
            computed
                + if c.get_bool("us.early_distribution.is_code1_no_exception") {
                    c.get_money("us.early_distribution.taxable")
                        .mul_rate(Params::load().core.early_distribution_rate)
                } else {
                    if !c.get_money("us.early_distribution.taxable").is_zero() {
                        unsupported(c, "us.early_distribution.taxable", C);
                    }
                    Money::ZERO
                }
        },
    )?;
    node(
        g,
        "us.sch2.l8.no_5329",
        "Form 5329 not required",
        "Only properly coded early distributions with no exceptions",
        C,
        &[
            "us.early_distribution.is_code1_no_exception",
            "us.early_distribution.taxable",
        ],
        |c| {
            Value::Bool(
                c.get_bool("us.early_distribution.is_code1_no_exception")
                    && c.get_money("us.early_distribution.taxable") > Money::ZERO,
            )
        },
    )?;
    sum(
        g,
        "us.sch2.l11",
        "Additional Medicare Tax",
        C,
        &["us.f8959.l18"],
    )?;
    sum(
        g,
        "us.sch2.l12",
        "Net investment income tax",
        C,
        &["us.f8960.l17"],
    )?;
    sum(
        g,
        "us.sch2.l13",
        "Uncollected FICA",
        C,
        &[
            "us.w2.*.box12_uncollected_fica",
            "us.documents.uncollected_fica",
        ],
    )?;
    let other: Vec<_> = "abcdefghijklmnopqz"
        .chars()
        .map(|a| format!("us.sch2.l17{a}"))
        .collect();
    sum(
        g,
        "us.sch2.l18",
        "Total additional taxes",
        C,
        &other.iter().map(String::as_str).collect::<Vec<_>>(),
    )?;
    sum(
        g,
        "us.sch2.l21",
        "Total other taxes",
        C,
        &[
            "us.sch2.l4",
            "us.sch2.l7",
            "us.sch2.l8",
            "us.sch2.l9",
            "us.sch2.l11",
            "us.sch2.l12",
            "us.sch2.l13",
            "us.sch2.l14",
            "us.sch2.l15",
            "us.sch2.l16",
            "us.sch2.l18",
            "us.sch2.l19",
        ],
    )
}
