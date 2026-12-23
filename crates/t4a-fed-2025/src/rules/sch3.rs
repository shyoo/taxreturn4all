use super::*;
const C: &str = "Schedule 3 (2025) pp.1-2; i1040 (2025) pp.115-117";
pub fn register(g: &mut Graph) -> Result<(), GraphError> {
    sum(
        g,
        "us.sch3.l1",
        "Foreign tax credit",
        "irs.i1116.2025 pp.1-2; irs.f1040s3.2025 line 1",
        &["us.foreign_tax.credit"],
    )?;
    sum(
        g,
        "us.sch3.l2",
        "Credit for child and dependent care expenses",
        C,
        &["us.f2441.l11"],
    )?;
    sum(g, "us.sch3.l3", "Education credits", C, &["us.f8863.l19"])?;
    for (line, label, dep) in [
        ("5a", "Residential clean energy credit", "us.f5695.l15"),
        ("5b", "Home improvement credit", "us.f5695.l32"),
        ("6a", "General business credit", "us.f3800.l38"),
        ("6b", "Prior-year AMT credit", "us.f8801.l25"),
        ("6c", "Adoption credit", "us.f8839.l18a"),
        ("6d", "Elderly or disabled credit", "us.schr.l22"),
        ("6f", "Clean vehicle credit", "us.f8936.l13"),
        ("6g", "Mortgage interest credit", "us.f8396.l9"),
        ("6h", "DC homebuyer credit", "us.f8859.l3"),
        ("6i", "Electric vehicle credit", "us.f8834.l7"),
        ("6j", "Refueling property credit", "us.f8911.l19"),
        ("6k", "Tax credit bond credit", "us.f8912.l12"),
        ("6m", "Used vehicle credit", "us.f8936.l18"),
        (
            "6z",
            "Other nonrefundable credits",
            "us.other_nonrefundable_credits",
        ),
        ("9", "Net premium tax credit", "us.f8962.l26"),
        ("12", "Fuel tax credit", "us.f4136.l17"),
        ("13a", "Form 2439 credit", "us.f2439.box2"),
        ("13b", "Claim of right credit", "us.section1341.credit"),
        ("13c", "Elective payment", "us.f3800.part3.l6.j"),
        ("13d", "Deferred section 965 amount", "us.f965a.l3"),
        (
            "13z",
            "Other refundable credits",
            "us.other_refundable_credits",
        ),
    ] {
        if matches!(line, "5a" | "5b" | "6c" | "9") {
            sum(g, &format!("us.sch3.l{line}"), label, C, &[dep])?;
        } else {
            boundary(g, &format!("us.sch3.l{line}"), label, C, &[dep])?;
        }
    }
    sum(
        g,
        "us.sch3.l4",
        "Retirement savings credit",
        C,
        &["us.f8880.l12"],
    )?;
    money(
        g,
        "us.sch3.l6l",
        "Negative Form 8978 audit adjustment",
        "If Form 8978 line 14 is negative: min(absolute adjustment, Form 1040 line 18); positive amounts go to Form 1040 line 16",
        "i1040 (2025) p.116, Negative Form 8978 Adjustment Worksheet",
        &["us.f8978.l14", "us.f1040.l18"],
        |c| {
            if !c.get("us.f8978.l14").is_absent() {
                unsupported(c, "us.f8978.l14", C);
            }
            (-c.get_money("us.f8978.l14"))
                .non_negative()
                .min(c.get_money("us.f1040.l18"))
        },
    )?;
    sum(
        g,
        "us.sch3.l10",
        "Extension payment",
        C,
        &["us.payment_with_extension"],
    )?;
    money(
        g,
        "us.sch3.l11",
        "Excess Social Security withholding",
        "Compute separately by owner; cap each employer at statutory maximum; sum excess over one annual maximum",
        C,
        &[
            "us.filing_status",
            "us.w2.*.box4",
            "us.w2.*.owner",
            "us.w2.*.employer_key",
            "us.w2.*.box14_rrta_compensation",
        ],
        |c| {
            let p = Params::load();
            let cap = p
                .self_employment
                .ss_wage_base
                .mul_rate(p.core.employee_ss_rate);
            let mut employers = std::collections::BTreeMap::<(String, String), Money>::new();
            for (id, val) in c.query("us.w2.*.box4") {
                let prefix = id.trim_end_matches("box4");
                let owner = c.get_str(&format!("{prefix}owner")).unwrap_or("taxpayer");
                if owner == "spouse" && status(c) != FilingStatus::Mfj {
                    continue;
                }
                let employer = c
                    .get_str(&format!("{prefix}employer_key"))
                    .unwrap_or(prefix);
                *employers
                    .entry((owner.into(), employer.into()))
                    .or_default() += val.as_money().unwrap_or(Money::ZERO);
            }
            if !c.sum_money("us.w2.*.box14_rrta_compensation").is_zero() {
                unsupported(c, "us.w2.*.box14_rrta_compensation", C);
            }
            let mut totals = std::collections::BTreeMap::<String, Money>::new();
            for ((owner, _), amount) in employers {
                if amount > cap {
                    c.emit_warning("An employer overwithheld Social Security tax; request its refund from that employer",vec!["us.w2.*.box4".into()],Some(C.into()));
                }
                *totals.entry(owner).or_default() += amount.min(cap);
            }
            totals
                .values()
                .map(|amount| (*amount - cap).non_negative())
                .sum()
        },
    )?;
    let credits: Vec<_> = "abcdfghijklmz"
        .chars()
        .map(|a| format!("us.sch3.l6{a}"))
        .collect();
    sum(
        g,
        "us.sch3.l7",
        "Other nonrefundable credits",
        C,
        &credits.iter().map(String::as_str).collect::<Vec<_>>(),
    )?;
    sum(
        g,
        "us.sch3.l8",
        "Total nonrefundable credits",
        C,
        &[
            "us.sch3.l1",
            "us.sch3.l2",
            "us.sch3.l3",
            "us.sch3.l4",
            "us.sch3.l5a",
            "us.sch3.l5b",
            "us.sch3.l7",
        ],
    )?;
    sum(
        g,
        "us.sch3.l14",
        "Other refundable credits",
        C,
        &[
            "us.sch3.l13a",
            "us.sch3.l13b",
            "us.sch3.l13c",
            "us.sch3.l13d",
            "us.sch3.l13z",
        ],
    )?;
    sum(
        g,
        "us.sch3.l15",
        "Other payments and refundable credits",
        C,
        &[
            "us.sch3.l9",
            "us.sch3.l10",
            "us.sch3.l11",
            "us.sch3.l12",
            "us.sch3.l14",
        ],
    )
}
