//! Ordinary Social Security worksheet. Coupled IRA and lump-sum elections are explicit boundaries.
use super::*;
const C: &str =
    "i1040 (2025) p.32, Social Security Benefits Worksheet; Pub 915 (2025) p.16, Worksheet 1";
const P: &str = "us.f1040.ws.ssbenefits";
fn id(n: u8) -> String {
    format!("{P}.l{n}")
}

pub fn register(g: &mut Graph) -> Result<(), GraphError> {
    node(
        g,
        "us.f1040.l6c",
        "Lump-sum election checkbox",
        "An elected lump-sum method requires unsupported prior-year worksheets",
        "Pub 915 (2025) pp.11-14, Lump-Sum Election",
        &["us.ss.is_lump_sum_election"],
        |c| {
            let elected = c.get_bool("us.ss.is_lump_sum_election");
            if elected {
                unsupported(c, "us.ss.is_lump_sum_election", C);
            }
            Value::Bool(elected)
        },
    )?;
    node(
        g,
        "us.f1040.l6d",
        "MFS lived apart all year",
        "Check line 6d for MFS apart all year",
        C,
        &["us.filing_status", "us.married.lived_apart_all_year"],
        |c| {
            Value::Bool(
                status(c) == FilingStatus::Mfs && c.get_bool("us.married.lived_apart_all_year"),
            )
        },
    )?;
    money(
        g,
        &id(1),
        "Net Social Security benefits",
        "Beneficiary-owned SSA/RRB net benefits, spouses combined only on a joint return",
        C,
        &["us.ssa1099.benefits", "us.rrb-1099.*.box5"],
        |c| {
            let benefits = c.get_money("us.ssa1099.benefits") + c.sum_money("us.rrb-1099.*.box5");
            if benefits < Money::ZERO {
                unsupported(
                    c,
                    "us.ss.repayment_credit",
                    "Pub 915 (2025) p.15, Repayments More Than Gross Benefits",
                );
            }
            benefits.non_negative()
        },
    )?;
    for (line, input, high) in [
        (2, 1, false),
        (13, 12, false),
        (15, 11, true),
        (17, 1, true),
    ] {
        let input = id(input);
        let captured = input.clone();
        money(
            g,
            &id(line),
            "Social Security worksheet percentage",
            "Worksheet amount times the specified 50% or 85% rate",
            C,
            &[&input],
            move |c| {
                let p = &Params::load().social_security;
                c.get_money(&captured)
                    .mul_rate(if high { p.taxable_rate } else { p.half_rate })
            },
        )?;
    }
    sum(
        g,
        &id(3),
        "Other income (publication addback if Form 8815 supplied)",
        C,
        &[
            "us.f1040.l1z",
            "us.f1040.l2b",
            "us.f1040.l3b",
            "us.f1040.l4b",
            "us.f1040.l5b",
            "us.f1040.l7a",
            "us.f1040.l8",
            "us.f8815.l14",
        ],
    )?;
    sum(g, &id(4), "Tax-exempt interest", C, &["us.f1040.l2a"])?;
    sum(g, &id(5), "Combined income", C, &[&id(2), &id(3), &id(4)])?;
    sum(
        g,
        &id(6),
        "Permitted adjustments",
        C,
        &[
            "us.sch1.l11",
            "us.sch1.l12",
            "us.sch1.l13",
            "us.sch1.l14",
            "us.sch1.l15",
            "us.sch1.l16",
            "us.sch1.l17",
            "us.sch1.l18",
            "us.sch1.l19a",
            "us.sch1.l20",
            "us.sch1.l23",
            "us.sch1.l25",
        ],
    )?;
    difference(g, &id(7), "Adjusted combined income", C, &id(5), &id(6))?;
    for (line, band) in [(8, false), (10, true)] {
        money(
            g,
            &id(line),
            "Social Security worksheet threshold",
            "Filing-status base amount or second-band width; MFS living together skips bands",
            C,
            &["us.filing_status", "us.married.lived_apart_all_year"],
            move |c| {
                if status(c) == FilingStatus::Mfs && !c.get_bool("us.married.lived_apart_all_year")
                {
                    return Money::ZERO;
                }
                let p = &Params::load().social_security;
                *if band {
                    p.band.get(status(c))
                } else {
                    p.base.get(status(c))
                }
            },
        )?;
    }
    difference(g, &id(9), "Income above base", C, &id(7), &id(8))?;
    difference(
        g,
        &id(11),
        "Income above second threshold",
        C,
        &id(9),
        &id(10),
    )?;
    minimum(g, &id(12), "Income in lower band", C, &id(9), &id(10))?;
    minimum(g, &id(14), "Lower-tier benefits", C, &id(2), &id(13))?;
    money(
        g,
        &id(16),
        "Computed taxable benefits",
        "Lower-tier benefits plus 85% upper-tier excess; MFS living together uses 85% of adjusted combined income",
        C,
        &[
            &id(14),
            &id(15),
            &id(7),
            "us.filing_status",
            "us.married.lived_apart_all_year",
        ],
        |c| {
            if status(c) == FilingStatus::Mfs && !c.get_bool("us.married.lived_apart_all_year") {
                c.get_money(&id(7))
                    .mul_rate(Params::load().social_security.taxable_rate)
            } else {
                c.get_money(&id(14)) + c.get_money(&id(15))
            }
        },
    )?;
    minimum(g, &id(18), "Taxable benefits", C, &id(16), &id(17))?;
    money(
        g,
        "us.f1040.ws.ssb.l20",
        "Taxable Social Security transfer",
        "Worksheet line 18; unsupported elections/excluded-income situations must be resolved before filing",
        C,
        &[
            &id(18),
            &id(1),
            "us.ss.has_lump_sum",
            "us.ssa-1099.*.has_prior_year_lump_sum",
            "us.ss.has_treaty_exclusion",
            "us.ss.has_terrorist_disability_exclusion",
            "us.ss.has_excluded_income",
            "us.ss.has_coupled_ira",
            "us.f8815.l14",
            "us.f2555.l45",
            "us.f2555.l50",
            "us.f8839.l30",
            "us.f4563.l15",
            "us.ss.puerto_rico_exclusion",
            "us.filing_status",
            "us.married.lived_apart_all_year",
        ],
        |c| {
            if !c.get_money(&id(1)).is_zero() {
                if status(c) == FilingStatus::Mfs
                    && c.get("us.married.lived_apart_all_year").is_absent()
                {
                    c.emit_error("Confirm whether you lived apart from your spouse all year before computing MFS Social Security",vec!["us.married.lived_apart_all_year".into()],Some(C.into()));
                }
                for flag in [
                    "us.ss.has_lump_sum",
                    "us.ss.has_treaty_exclusion",
                    "us.ss.has_terrorist_disability_exclusion",
                    "us.ss.has_excluded_income",
                    "us.ss.has_coupled_ira",
                ] {
                    if c.get_bool(flag) {
                        unsupported(c, flag, C);
                    }
                }
                if c.query("us.ssa-1099.*.has_prior_year_lump_sum")
                    .iter()
                    .any(|(_, v)| v.as_bool() == Some(true))
                {
                    unsupported(c, "us.ss.has_lump_sum", C);
                }
                for input in [
                    "us.f8815.l14",
                    "us.f2555.l45",
                    "us.f2555.l50",
                    "us.f8839.l30",
                    "us.f4563.l15",
                    "us.ss.puerto_rico_exclusion",
                ] {
                    if !c.get_money(input).is_zero() {
                        unsupported(c, input, C);
                    }
                }
            }
            c.get_money(&id(18))
        },
    )?;
    // Publication 915's additional exclusion line shifts its subsequent worksheet numbers.
    for n in 1..=19 {
        if n == 5 {
            money(
                g,
                "us.f1040.ws.ssbenefitsp915.l5",
                "Excluded-income addbacks",
                "Unsupported excluded-income path defaults to zero",
                C,
                &[],
                |_| Money::ZERO,
            )?;
            continue;
        }
        let source = if n < 5 { n } else { n - 1 };
        sum(
            g,
            &format!("us.f1040.ws.ssbenefitsp915.l{n}"),
            "Publication 915 worksheet line",
            C,
            &[&id(source)],
        )?;
    }
    for (suffix, line) in [("la", 1), ("lb", 2), ("lc", 3), ("ld", 4), ("le", 5)] {
        sum(
            g,
            &format!("us.f1040.ws.ssquick.{suffix}"),
            "Quick benefits taxability check",
            "Pub 915 (2025) p.4, Worksheet A",
            &[&id(line)],
        )?;
    }
    Ok(())
}
