use super::*;
const C: &str = "Form 6251 (2025) pp.1-2; i6251 (2025) pp.1-2,9-10,12";
pub fn amt_tax(s: FilingStatus, income: Money) -> Money {
    let p = &Params::load().amt;
    let split = *p.rate_breakpoint.get(s);
    income.min(split).mul_rate(p.rate_low) + (income - split).non_negative().mul_rate(p.rate_high)
}

fn tax_without_adjustments(c: &EvalContext) -> Money {
    let p = Params::load();
    let s = status(c);
    let mut amti =
        c.get_money("us.f6251.l1b") + c.get_money("us.f6251.l2a") + c.get_money("us.f6251.l2b");
    if s == FilingStatus::Mfs {
        amti += (amti - p.amt.mfs_addback_start)
            .non_negative()
            .mul_rate(p.amt.phaseout_rate)
            .min(p.amt.exemption.mfs);
    }
    let exemption = (*p.amt.exemption.get(s)
        - (amti - *p.amt.phaseout_start.get(s))
            .non_negative()
            .mul_rate(p.amt.phaseout_rate)
            .round_dollars())
    .non_negative();
    let taxable = (amti - exemption).non_negative();
    let gain = taxable.min(c.get_money("us.f1040.ws.qdcgt.l4"));
    let ordinary = (taxable - gain).non_negative();
    let zero_band = (*p.capital_gains.zero_rate_max.get(s) - c.get_money("us.f1040.ws.qdcgt.l5"))
        .non_negative();
    let zero = gain.min(zero_band);
    let fifteen = (gain - zero).min(
        (*p.capital_gains.fifteen_rate_max.get(s)
            - zero_band
            - c.get_money("us.f1040.ws.qdcgt.l5"))
        .non_negative(),
    );
    (amt_tax(s, ordinary).round_dollars()
        + fifteen
            .mul_rate(p.capital_gains.rate_fifteen)
            .round_dollars()
        + (gain - zero - fifteen)
            .mul_rate(p.capital_gains.rate_twenty)
            .round_dollars())
    .min(amt_tax(s, taxable).round_dollars())
}
pub fn register(g: &mut Graph) -> Result<(), GraphError> {
    money(
        g,
        "us.f6251.l1a",
        "Deductions excluding senior deduction",
        "Form 1040 line 14 - Schedule 1-A line 37",
        C,
        &["us.f1040.l14", "us.sch1a.l37"],
        |c| c.get_money("us.f1040.l14") - c.get_money("us.sch1a.l37"),
    )?;
    money(
        g,
        "us.f6251.l1b",
        "Income less AMT-allowed deductions",
        "Form 1040 line 11b - line 1a (may be negative)",
        C,
        &["us.f1040.l11b", "us.f6251.l1a"],
        |c| c.get_money("us.f1040.l11b") - c.get_money("us.f6251.l1a"),
    )?;
    money(
        g,
        "us.f6251.l2a",
        "Deduction addback",
        "If Schedule A selected, its taxes; otherwise standard deduction",
        C,
        &["us.f1040.l12e", "us.scha.l7", "us.f1040.itemizes"],
        |c| {
            if c.get_bool("us.f1040.itemizes") {
                c.get_money("us.scha.l7")
            } else {
                c.get_money("us.f1040.l12e")
            }
        },
    )?;
    money(
        g,
        "us.f6251.l2b",
        "Tax refund adjustment",
        "Negative tax refunds included on Schedule 1 line 1 and applicable line 8z",
        C,
        &["us.sch1.l1", "us.amt.other_tax_refunds"],
        |c| -(c.get_money("us.sch1.l1") + c.get_money("us.amt.other_tax_refunds")),
    )?;
    sum(
        g,
        "us.f6251.l2g",
        "Private activity bond interest",
        C,
        &[
            "us.amt.private_activity_bond_interest",
            "us.documents.private_activity_interest",
        ],
    )?;
    sum(
        g,
        "us.f6251.l2i",
        "Incentive stock option spread",
        C,
        &["us.amt.iso_spread"],
    )?;
    for a in "cdefhjklmnopqrst".chars() {
        boundary(
            g,
            &format!("us.f6251.l2{a}"),
            "AMT adjustment requiring further rules",
            C,
            &[&format!("us.amt.adjustment2{a}")],
        )?;
    }
    boundary(
        g,
        "us.f6251.l3",
        "Other AMT adjustments",
        C,
        &["us.amt.other_adjustments"],
    )?;
    let mut all: Vec<_> = "abcdefghijklmnopqrst"
        .chars()
        .map(|a| format!("us.f6251.l2{a}"))
        .collect();
    all.extend(["us.f6251.l1b".into(), "us.f6251.l3".into()]);
    sum(
        g,
        "us.f6251.l4.base",
        "AMTI before MFS recapture",
        C,
        &all.iter().map(String::as_str).collect::<Vec<_>>(),
    )?;
    money(
        g,
        "us.f6251.l4",
        "Alternative minimum taxable income",
        "Preliminary AMTI plus MFS exemption recapture limited to MFS exemption",
        C,
        &["us.f6251.l4.base", "us.filing_status"],
        |c| {
            let base = c.get_money("us.f6251.l4.base");
            let p = &Params::load().amt;
            base + if status(c) == FilingStatus::Mfs {
                (base - p.mfs_addback_start)
                    .non_negative()
                    .mul_rate(p.phaseout_rate)
                    .min(p.exemption.mfs)
            } else {
                Money::ZERO
            }
        },
    )?;
    money(
        g,
        "us.f6251.l5",
        "AMT exemption",
        "Params exemption less rounded worksheet phaseout, floored at zero",
        C,
        &["us.f6251.l4", "us.filing_status"],
        |c| {
            let p = &Params::load().amt;
            let s = status(c);
            (*p.exemption.get(s)
                - (c.get_money("us.f6251.l4") - *p.phaseout_start.get(s))
                    .non_negative()
                    .mul_rate(p.phaseout_rate)
                    .round_dollars())
            .non_negative()
        },
    )?;
    difference(
        g,
        "us.f6251.l6",
        "AMTI above exemption",
        C,
        "us.f6251.l4",
        "us.f6251.l5",
    )?;
    sum(g, "us.f6251.l12", "AMT taxable income", C, &["us.f6251.l6"])?;
    money(
        g,
        "us.f6251.l13",
        "Preferential income",
        "QDCGT line 4 or Schedule D Tax Worksheet line 13, refigured for AMT",
        C,
        &[
            "us.tax_calc.needs_schd_ws",
            "us.f1040.ws.qdcgt.l4",
            "us.schd.ws.amt.l13",
        ],
        |c| {
            if c.get_bool("us.tax_calc.needs_schd_ws") {
                c.get_money("us.schd.ws.amt.l13")
            } else {
                c.get_money("us.f1040.ws.qdcgt.l4")
            }
        },
    )?;
    sum(
        g,
        "us.f6251.l14",
        "Unrecaptured section 1250 gain",
        C,
        &["us.schd.l19"],
    )?;
    money(
        g,
        "us.f6251.l15",
        "Preferential gain",
        "QDCGT: line 13; Schedule D: min(line 13+14, AMT Schedule D Worksheet line 10)",
        C,
        &[
            "us.tax_calc.needs_schd_ws",
            "us.f6251.l13",
            "us.f6251.l14",
            "us.schd.ws.amt.l10",
        ],
        |c| {
            if c.get_bool("us.tax_calc.needs_schd_ws") {
                (c.get_money("us.f6251.l13") + c.get_money("us.f6251.l14"))
                    .min(c.get_money("us.schd.ws.amt.l10"))
            } else {
                c.get_money("us.f6251.l13")
            }
        },
    )?;
    minimum(
        g,
        "us.f6251.l16",
        "AMT preferential income",
        C,
        "us.f6251.l12",
        "us.f6251.l15",
    )?;
    difference(
        g,
        "us.f6251.l17",
        "Ordinary AMT income",
        C,
        "us.f6251.l12",
        "us.f6251.l16",
    )?;
    for (line, dep) in [(18, "us.f6251.l17"), (39, "us.f6251.l12")] {
        money(
            g,
            &format!("us.f6251.l{line}"),
            "AMT ordinary rate tax",
            "Params AMT low/high marginal rates at parameter breakpoint",
            C,
            &["us.filing_status", dep],
            move |c| amt_tax(status(c), c.get_money(dep)),
        )?;
    }
    for (line, kind) in [(19, 0), (25, 1)] {
        money(
            g,
            &format!("us.f6251.l{line}"),
            "Capital gains rate threshold",
            "Params.capital_gains threshold[status]",
            C,
            &["us.filing_status"],
            move |c| {
                let p = &Params::load().capital_gains;
                *if kind == 0 {
                    p.zero_rate_max.get(status(c))
                } else {
                    p.fifteen_rate_max.get(status(c))
                }
            },
        )?;
    }
    for (n, schd) in [(20, "us.schd.ws.tax.l14"), (27, "us.schd.ws.tax.l21")] {
        money(
            g,
            &format!("us.f6251.l{n}"),
            "Regular ordinary taxable income",
            "QDCGT line 5 or corresponding regular Schedule D Tax Worksheet line",
            C,
            &["us.tax_calc.needs_schd_ws", "us.f1040.ws.qdcgt.l5", schd],
            move |c| {
                if c.get_bool("us.tax_calc.needs_schd_ws") {
                    c.get_money(schd)
                } else {
                    c.get_money("us.f1040.ws.qdcgt.l5")
                }
            },
        )?;
    }
    difference(
        g,
        "us.f6251.l21",
        "Available zero rate band",
        C,
        "us.f6251.l19",
        "us.f6251.l20",
    )?;
    minimum(
        g,
        "us.f6251.l22",
        "Eligible preferential income",
        C,
        "us.f6251.l12",
        "us.f6251.l13",
    )?;
    minimum(
        g,
        "us.f6251.l23",
        "Zero rate gain",
        C,
        "us.f6251.l21",
        "us.f6251.l22",
    )?;
    difference(
        g,
        "us.f6251.l24",
        "Gain above zero rate",
        C,
        "us.f6251.l22",
        "us.f6251.l23",
    )?;
    sum(
        g,
        "us.f6251.l26",
        "Zero rate band carried forward",
        C,
        &["us.f6251.l21"],
    )?;
    sum(
        g,
        "us.f6251.l28",
        "Ordinary plus zero rate band",
        C,
        &["us.f6251.l26", "us.f6251.l27"],
    )?;
    difference(
        g,
        "us.f6251.l29",
        "Remaining fifteen percent band",
        C,
        "us.f6251.l25",
        "us.f6251.l28",
    )?;
    minimum(
        g,
        "us.f6251.l30",
        "Fifteen percent gain",
        C,
        "us.f6251.l24",
        "us.f6251.l29",
    )?;
    money(
        g,
        "us.f6251.l31",
        "Fifteen percent tax",
        "line 30 × Params.capital_gains.rate_fifteen",
        C,
        &["us.f6251.l30"],
        |c| {
            c.get_money("us.f6251.l30")
                .mul_rate(Params::load().capital_gains.rate_fifteen)
        },
    )?;
    sum(
        g,
        "us.f6251.l32",
        "Gain taxed below twenty percent",
        C,
        &["us.f6251.l23", "us.f6251.l30"],
    )?;
    difference(
        g,
        "us.f6251.l33",
        "Twenty percent gain",
        C,
        "us.f6251.l22",
        "us.f6251.l32",
    )?;
    money(
        g,
        "us.f6251.l34",
        "Twenty percent tax",
        "line 33 × Params.capital_gains.rate_twenty",
        C,
        &["us.f6251.l33"],
        |c| {
            c.get_money("us.f6251.l33")
                .mul_rate(Params::load().capital_gains.rate_twenty)
        },
    )?;
    sum(
        g,
        "us.f6251.l35",
        "Income included in rate bands",
        C,
        &["us.f6251.l17", "us.f6251.l32", "us.f6251.l33"],
    )?;
    difference(
        g,
        "us.f6251.l36",
        "Residual section 1250 gain",
        C,
        "us.f6251.l12",
        "us.f6251.l35",
    )?;
    money(
        g,
        "us.f6251.l37",
        "Tax on section 1250 gain",
        "Residual gain × Params.capital_gains.rate_twenty_five when unrecaptured section 1250 gain applies",
        C,
        &["us.f6251.l14", "us.f6251.l36"],
        |c| {
            if c.get_money("us.f6251.l14").is_zero() {
                Money::ZERO
            } else {
                c.get_money("us.f6251.l36")
                    .mul_rate(Params::load().capital_gains.rate_twenty_five)
            }
        },
    )?;
    sum(
        g,
        "us.f6251.l38",
        "AMT preferential tax",
        C,
        &[
            "us.f6251.l18",
            "us.f6251.l31",
            "us.f6251.l34",
            "us.f6251.l37",
        ],
    )?;
    minimum(
        g,
        "us.f6251.l40",
        "AMT using maximum capital gain rates",
        C,
        "us.f6251.l38",
        "us.f6251.l39",
    )?;
    sum(
        g,
        "us.f6251.l7",
        "AMT before foreign tax credit",
        C,
        &["us.f6251.l40"],
    )?;
    money(
        g,
        "us.f6251.l8",
        "AMT foreign tax credit",
        "Direct § 904(j) election credit or AMT Form 1116 line 35",
        "irs.i6251.2025 p.10, Figuring the AMTFTC",
        &[
            "us.f1116.ws.election.l3",
            "us.f1116.full_form_active",
            "us.f1116.amt.l35",
            "us.foreign_tax.credit",
            "us.amt.foreign_tax_credit",
        ],
        |c| {
            if !c.get("us.amt.foreign_tax_credit").is_absent() {
                unsupported(c, "us.amt.foreign_tax_credit", C);
            }
            if c.get_bool("us.f1116.ws.election.l3") {
                c.get_money("us.foreign_tax.credit")
            } else if c.get_bool("us.f1116.full_form_active") {
                c.get_money("us.f1116.amt.l35")
            } else {
                Money::ZERO
            }
        },
    )?;
    difference(
        g,
        "us.f6251.l9",
        "Tentative minimum tax",
        C,
        "us.f6251.l7",
        "us.f6251.l8",
    )?;
    money(
        g,
        "us.f6251.l10",
        "Regular tax comparison",
        "1040 line 16 + Schedule 2 line 1z - Schedule 3 line 1; specialized tax adjustments unsupported",
        C,
        &[
            "us.f1040.l16",
            "us.sch2.l1z",
            "us.sch3.l1",
            "us.f4972.l30",
            "us.f8978.l14",
        ],
        |c| {
            (c.get_money("us.f1040.l16") - c.get_money("us.f4972.l30") + c.get_money("us.sch2.l1z")
                - c.get_money("us.sch3.l1")
                - (-c.get_money("us.f8978.l14")).non_negative())
            .non_negative()
        },
    )?;
    difference(
        g,
        "us.f6251.l11",
        "Alternative minimum tax",
        C,
        "us.f6251.l9",
        "us.f6251.l10",
    )?;
    node(
        g,
        "us.f6251.must_file",
        "Form 6251 must be attached",
        "Line 7 > line 10, relevant business/personal credits, or negative adjustments test",
        C,
        &[
            "us.f6251.l7",
            "us.f6251.l10",
            "us.f6251.l4.base",
            "us.f6251.l2a",
            "us.f6251.l2b",
            "us.f6251.l1b",
            "us.f1040.ws.qdcgt.l4",
            "us.f1040.ws.qdcgt.l5",
            "us.f3800.l6",
            "us.f3800.l25",
            "us.sch3.l6b",
            "us.sch3.l6i",
            "us.sch3.l6j",
            "us.filing_status",
        ],
        |c| {
            let adjustments = c.get_money("us.f6251.l4.base")
                - c.get_money("us.f6251.l1b")
                - c.get_money("us.f6251.l2a")
                - c.get_money("us.f6251.l2b");
            let negative = adjustments.is_negative();
            let negative_test =
                negative && tax_without_adjustments(c) > c.get_money("us.f6251.l10");
            Value::Bool(
                c.get_money("us.f6251.l7") > c.get_money("us.f6251.l10")
                    || [
                        "us.f3800.l6",
                        "us.f3800.l25",
                        "us.sch3.l6b",
                        "us.sch3.l6i",
                        "us.sch3.l6j",
                    ]
                    .iter()
                    .any(|id| c.get_money(id) > Money::ZERO)
                    || negative_test,
            )
        },
    )
}
