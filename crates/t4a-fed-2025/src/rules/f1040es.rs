//! 2026 Estimated Tax (Form 1040-ES) Worksheets and Vouchers
use super::*;

const C: &str = "Form 1040-ES (2026) pp.1-12; Pub 505 (2026) pp.22-28";

pub fn register(g: &mut Graph) -> Result<(), GraphError> {
    // 2026 Self-Employment Tax Worksheet (taxpayer)
    money(
        g,
        "us.f1040es.ws.se.taxpayer.l10",
        "Expected 2026 self-employment tax",
        "2026 SE tax worksheet line 10",
        C,
        &[
            "us.es2026.expected_se_income.taxpayer",
            "us.es2026.expected_wages_ss.taxpayer",
            "us.schc.0.l31",
            "us.schc.1.l31",
            "us.schc.2.l31",
            "us.schc.3.l31",
            "us.schc.4.l31",
            "us.schc.0.owner",
            "us.schc.1.owner",
            "us.schc.2.owner",
            "us.schc.3.owner",
            "us.schc.4.owner",
        ],
        |c| {
            let direct = c.get_money("us.es2026.expected_se_income.taxpayer");
            let se_income = if !direct.is_zero() {
                direct
            } else {
                let mut sum = Money::ZERO;
                for n in 0..5 {
                    let owner = c
                        .get_str(&format!("us.schc.{n}.owner"))
                        .unwrap_or("taxpayer");
                    if owner == "taxpayer" {
                        sum += c.get_money(&format!("us.schc.{n}.l31"));
                    }
                }
                sum
            };

            if se_income <= Money::ZERO {
                return Money::ZERO;
            }

            let es = &Params::load().es_2026;
            let l3 = se_income.mul_rate(es.net_earnings_factor);
            if l3 < Params::load().self_employment.min_net_earnings {
                return Money::ZERO;
            }
            let med_tax = l3.mul_rate(es.medicare_rate);
            let wages = c.get_money("us.es2026.expected_wages_ss.taxpayer");
            let remaining_base = (es.ss_wage_base - wages).non_negative();
            let ss_tax = l3.min(remaining_base).mul_rate(es.ss_rate);
            med_tax + ss_tax
        },
    )?;

    // 2026 Estimated Tax Worksheet Line 1: Expected AGI
    money(
        g,
        "us.f1040es.ws.est.l1",
        "Expected 2026 AGI",
        "Expected 2026 AGI (default 2025 AGI)",
        C,
        &[
            "us.es2026.expected_agi",
            "us.f1040.l11a",
            "us.f1040es.ws.se.taxpayer.l10",
        ],
        |c| {
            let direct = c.get_money("us.es2026.expected_agi");
            if !direct.is_zero() {
                direct
            } else {
                c.get_money("us.f1040.l11a")
            }
        },
    )?;

    // Line 2a: Deductions (itemized or 2026 standard deduction + non-itemizer charity)
    money(
        g,
        "us.f1040es.ws.est.l2a",
        "Expected 2026 standard or itemized deductions",
        "2026 standard deduction + cash charity up to $1,000 ($2,000 MFJ)",
        C,
        &[
            "us.filing_status",
            "us.es2026.filing_status",
            "us.es2026.itemize",
            "us.es2026.itemized_total",
            "us.es2026.cash_charity",
        ],
        |c| {
            if c.get_bool("us.es2026.itemize") {
                return c.get_money("us.es2026.itemized_total");
            }
            let fs = if let Some(s) = c.get_str("us.es2026.filing_status") {
                match s {
                    "mfj" => FilingStatus::Mfj,
                    "mfs" => FilingStatus::Mfs,
                    "hoh" => FilingStatus::Hoh,
                    "qss" => FilingStatus::Qss,
                    _ => FilingStatus::Single,
                }
            } else {
                status(c)
            };
            let es = &Params::load().es_2026;
            let std_ded = *es.standard_deduction.get(fs);
            let charity_cap = if fs == FilingStatus::Mfj {
                es.charity_non_itemizer.mfj
            } else {
                es.charity_non_itemizer.other
            };
            let charity = c.get_money("us.es2026.cash_charity").min(charity_cap);
            std_ded + charity
        },
    )?;

    // Line 2d: Add lines 2a, 2b (QBI estimate), 2c (Schedule 1-A estimate)
    money(
        g,
        "us.f1040es.ws.est.l2d",
        "Total expected 2026 deductions",
        "Line 2a + Line 2b + Line 2c",
        C,
        &[
            "us.f1040es.ws.est.l2a",
            "us.es2026.qbi_estimate",
            "us.es2026.sch1a_estimate",
        ],
        |c| {
            c.get_money("us.f1040es.ws.est.l2a")
                + c.get_money("us.es2026.qbi_estimate")
                + c.get_money("us.es2026.sch1a_estimate")
        },
    )?;

    // Line 3: Taxable income (line 1 minus line 2d)
    money(
        g,
        "us.f1040es.ws.est.l3",
        "Expected 2026 taxable income",
        "max(0, Line 1 - Line 2d)",
        C,
        &["us.f1040es.ws.est.l1", "us.f1040es.ws.est.l2d"],
        |c| {
            (c.get_money("us.f1040es.ws.est.l1") - c.get_money("us.f1040es.ws.est.l2d"))
                .non_negative()
        },
    )?;

    // Line 4: 2026 Tax from rate schedules
    money(
        g,
        "us.f1040es.ws.est.l4",
        "Expected 2026 tax from rate schedules",
        "2026 Tax Rate Schedules on line 3",
        C,
        &[
            "us.filing_status",
            "us.es2026.filing_status",
            "us.f1040es.ws.est.l3",
        ],
        |c| {
            let fs = if let Some(s) = c.get_str("us.es2026.filing_status") {
                match s {
                    "mfj" => FilingStatus::Mfj,
                    "mfs" => FilingStatus::Mfs,
                    "hoh" => FilingStatus::Hoh,
                    "qss" => FilingStatus::Qss,
                    _ => FilingStatus::Single,
                }
            } else {
                status(c)
            };
            let l3 = c.get_money("us.f1040es.ws.est.l3");
            let brackets = Params::load().es_2026.rate_schedule.get(fs);
            crate::bracket_tax(brackets, l3)
        },
    )?;

    // Line 11c: Total 2026 estimated tax
    money(
        g,
        "us.f1040es.ws.est.l11c",
        "Total 2026 estimated tax",
        "Line 4 + line 9 (SE tax) + line 10 (other) - line 11b (credits)",
        C,
        &[
            "us.f1040es.ws.est.l4",
            "us.f1040es.ws.se.taxpayer.l10",
            "us.es2026.other_taxes",
            "us.es2026.credits",
            "us.es2026.refundable_credits",
        ],
        |c| {
            let l4 = c.get_money("us.f1040es.ws.est.l4");
            let se_tax = c.get_money("us.f1040es.ws.se.taxpayer.l10");
            let other_taxes = c.get_money("us.es2026.other_taxes");
            let credits = c.get_money("us.es2026.credits");
            let ref_credits = c.get_money("us.es2026.refundable_credits");
            ((l4 - credits).non_negative() + se_tax + other_taxes - ref_credits).non_negative()
        },
    )?;

    // Line 12a: Line 11c * 90%
    money(
        g,
        "us.f1040es.ws.est.l12a",
        "90% of expected 2026 tax",
        "Line 11c * 90%",
        C,
        &["us.f1040es.ws.est.l11c"],
        |c| {
            let l11c = c.get_money("us.f1040es.ws.est.l11c");
            l11c.mul_rate(Params::load().estimated_tax.current_year_pct)
        },
    )?;

    // Line 12b: Prior year safe harbor
    money(
        g,
        "us.f1040es.ws.est.l12b",
        "Required payment based on 2025 tax",
        "2025 tax * 100% (110% if 2025 AGI > threshold)",
        C,
        &[
            "us.filing_status",
            "us.f1040.l24",
            "us.f1040.l11a",
            "us.prior.tax_2025",
        ],
        |c| {
            let tax_2025 = {
                let direct = c.get_money("us.prior.tax_2025");
                if !direct.is_zero() {
                    direct
                } else {
                    c.get_money("us.f1040.l24")
                }
            };
            if tax_2025.is_zero() {
                return Money::ZERO;
            }
            let agi_2025 = c.get_money("us.f1040.l11a");
            let p = &Params::load().estimated_tax;
            let threshold = *p.high_agi_threshold.get(status(c));
            let rate = if agi_2025 > threshold {
                p.prior_year_pct_high_agi
            } else {
                p.prior_year_pct
            };
            tax_2025.mul_rate(rate)
        },
    )?;

    // Line 12c: Smaller of 12a or 12b
    money(
        g,
        "us.f1040es.ws.est.l12c",
        "Required annual payment to avoid penalty",
        "min(Line 12a, Line 12b)",
        C,
        &["us.f1040es.ws.est.l12a", "us.f1040es.ws.est.l12b"],
        |c| {
            let l12a = c.get_money("us.f1040es.ws.est.l12a");
            let l12b = c.get_money("us.f1040es.ws.est.l12b");
            if !l12b.is_zero() {
                l12a.min(l12b)
            } else {
                l12a
            }
        },
    )?;

    // Line 14a: Line 12c minus withholding
    money(
        g,
        "us.f1040es.ws.est.l14a",
        "Estimated tax to be paid",
        "max(0, Line 12c - Expected withholding)",
        C,
        &["us.f1040es.ws.est.l12c", "us.es2026.expected_withholding"],
        |c| {
            let l12c = c.get_money("us.f1040es.ws.est.l12c");
            let with = c.get_money("us.es2026.expected_withholding");
            (l12c - with).non_negative()
        },
    )?;

    // Line 14b: Line 11c minus withholding
    money(
        g,
        "us.f1040es.ws.est.l14b",
        "Balance of estimated tax",
        "Line 11c - Expected withholding",
        C,
        &["us.f1040es.ws.est.l11c", "us.es2026.expected_withholding"],
        |c| {
            let l11c = c.get_money("us.f1040es.ws.est.l11c");
            let with = c.get_money("us.es2026.expected_withholding");
            l11c - with
        },
    )?;

    // Line 15: First installment due April 15, 2026
    money(
        g,
        "us.f1040es.ws.est.l15",
        "First installment payment",
        "1/4 of Line 14a minus 2025 overpayment applied",
        C,
        &[
            "us.f1040es.ws.est.l14a",
            "us.f1040es.ws.est.l14b",
            "us.f1040.l36",
        ],
        |c| {
            let l14a = c.get_money("us.f1040es.ws.est.l14a");
            let l14b = c.get_money("us.f1040es.ws.est.l14b");
            if l14a.is_zero() || l14b < Params::load().estimated_tax.min_balance_due {
                return Money::ZERO;
            }
            let regular_installment = l14a.mul_rate(Rate::new(1, 4)).round_dollars();
            let applied_overpayment = c.get_money("us.f1040.l36");
            (regular_installment - applied_overpayment).non_negative()
        },
    )?;

    // Vouchers 1 through 4
    for v in 1..=4 {
        money(
            g,
            &format!("us.f1040es.voucher.{v}.amount"),
            "Estimated tax voucher amount",
            "Regular installment less overpayment applied",
            C,
            &[
                "us.f1040es.ws.est.l14a",
                "us.f1040es.ws.est.l14b",
                "us.f1040.l36",
            ],
            move |c| {
                let l14a = c.get_money("us.f1040es.ws.est.l14a");
                let l14b = c.get_money("us.f1040es.ws.est.l14b");
                if l14a.is_zero() || l14b < Params::load().estimated_tax.min_balance_due {
                    return Money::ZERO;
                }
                let regular = l14a.mul_rate(Rate::new(1, 4)).round_dollars();
                let applied = c.get_money("us.f1040.l36");
                if v == 1 {
                    (regular - applied).non_negative()
                } else {
                    let unapplied = (applied - regular).non_negative();
                    if v == 2 && unapplied > Money::ZERO {
                        (regular - unapplied).non_negative()
                    } else {
                        regular
                    }
                }
            },
        )?;
    }

    Ok(())
}
