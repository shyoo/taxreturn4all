//! Form 1040 — U.S. Individual Income Tax Return (TY2026).

use super::{bool_node, money, status, text_node, unsupported};
use crate::Params;
use crate::tax_computation::{qdcgt_worksheet, regular_tax, schedule_d_tax_worksheet};
use t4a_graph::{Graph, GraphError};
use t4a_model::FilingStatus;
use t4a_money::{ExactRate, Money};
use t4a_tax_kernel::core_forms::{
    compute_f1040_agi, compute_f1040_applied_to_est, compute_f1040_non_itemizer_charity,
    compute_f1040_nonrefundable_credit_cap, compute_f1040_other_payments, compute_f1040_refund,
    compute_f1040_settlement, compute_f1040_taxable_income, compute_f1040_total_payments,
};

const CITE_1040: &str =
    "irs.f1040.2025, pp. 1-2; irs.f1040es.2026, pp. 10-12; irs.p505.2026, pp. 31-39";
const CITE_CHARITY: &str = "congress.pl119-21.2025 §§ 70424, 70425(a)(3), pp. 165-166; congress.usc26.2026 §§ 63(b)(4), 170(p), 170(b)(1)(G)(i), 170(b)(1)(I); irs.f1040es.2026, pp. 3, 12";
const CITE_TAX: &str =
    "irs.rp-25-32.2025 §§ 4.01, 4.03; irs.f1040es.2026, p. 10; irs.p505.2026, pp. 31, 38-39";

/// Registers all Form 1040 lines (`l1a..l38`) plus QDCGT & Schedule D tax worksheets.
pub fn register(g: &mut Graph) -> Result<(), GraphError> {
    let inputs = [
        ("us.f1040.wages_direct", "Direct wages not reported on W-2"),
        ("us.f1040.l1b", "Household employee wages not on W-2"),
        ("us.f1040.l1c", "Tip income not reported on line 1a"),
        ("us.f1040.l1d", "Medicaid waiver payments not on Form W-2"),
        (
            "us.f1040.l1g",
            "Unreported Social Security/Medicare wages (Form 8919)",
        ),
        ("us.f1040.l1h", "Other earned income"),
        (
            "us.itemizes_deductions",
            "Elects to itemize deductions on Schedule A",
        ),
        (
            "us.scha.itemize_election",
            "Schedule A itemization election",
        ),
        (
            "us.charity.non_itemizer_cash",
            "Cash/check/card charitable contributions to § 170(b)(1)(A) public charities",
        ),
        ("us.estimated_payments_made", "Estimated tax payments made"),
        (
            "us.estimated_payment.*.amount",
            "Quarterly estimated tax payment amount",
        ),
        (
            "us.f2210.prior_overpayment_applied",
            "Prior-year overpayment applied to 2026 estimated tax",
        ),
        (
            "us.payment_with_extension",
            "Amount paid with extension request (Form 4868)",
        ),
        (
            "us.f1040.other_withholding",
            "Other federal income tax withheld (Form 1099/etc.)",
        ),
        (
            "us.refund.apply_to_estimated_tax",
            "Amount of overpayment to apply to 2027 estimated tax",
        ),
        ("us.f1040.l38_input", "Direct estimated tax penalty"),
        ("us.f4972.tax", "Form 4972 lump-sum distribution tax"),
        (
            "us.schj.filed",
            "Filed Schedule J farm/fishing income averaging",
        ),
    ];
    for (id, label) in inputs {
        g.register_input(id, label);
    }

    money(
        g,
        "us.f1040.l1a",
        "Form 1040 line 1a: W-2 wages",
        "Sum of W-2 box 1 wages plus direct wages",
        CITE_1040,
        &["us.documents.wages", "us.f1040.wages_direct"],
        |c| c.get_money("us.documents.wages") + c.get_money("us.f1040.wages_direct"),
    )?;
    super::copy(g, "us.f1040.l1e", "us.f2441.l26", CITE_1040)?;
    super::copy(g, "us.f1040.l1f", "us.f8839.l31", CITE_1040)?;
    super::copy(g, "us.f1040.l1i", "us.documents.combat_pay", CITE_1040)?;
    super::sum(
        g,
        "us.f1040.l1z",
        "Form 1040 line 1z: Total earned wages",
        "Sum of Form 1040 lines 1a through 1h",
        CITE_1040,
        &[
            "us.f1040.l1a",
            "us.f1040.l1b",
            "us.f1040.l1c",
            "us.f1040.l1d",
            "us.f1040.l1e",
            "us.f1040.l1f",
            "us.f1040.l1g",
            "us.f1040.l1h",
        ],
    )?;
    money(
        g,
        "us.f1040.l1_boundary_check",
        "Form 1040 line 1d boundary check",
        "Flags Medicaid waiver payments as Unsupported",
        CITE_1040,
        &["us.f1040.l1d"],
        |c| {
            if c.get_money("us.f1040.l1d") > Money::ZERO {
                unsupported(c, "us.f1040.l1d", CITE_1040);
            }
            Money::ZERO
        },
    )?;

    money(
        g,
        "us.f1040.l2a",
        "Form 1040 line 2a: Tax-exempt interest",
        "Sum of 1099-INT box 8 tax-exempt interest and Schedule K-1 tax-exempt interest",
        CITE_1040,
        &[
            "us.documents.tax_exempt_interest",
            "us.k1.total_tax_exempt_interest",
        ],
        |c| {
            c.get_money("us.documents.tax_exempt_interest")
                + c.get_money("us.k1.total_tax_exempt_interest")
        },
    )?;
    super::copy(g, "us.f1040.l2b", "us.schb.l4", CITE_1040)?;
    money(
        g,
        "us.f1040.l3a",
        "Form 1040 line 3a: Qualified dividends",
        "Sum of 1099-DIV box 1b, direct qualified dividends, Schedule K-1 qualified dividends, and Form 8814 line 9",
        CITE_1040,
        &[
            "us.documents.qualified_dividends",
            "us.dividends.qualified_direct",
            "us.k1.total_qualified_dividends",
            "us.f8814.total_l9",
        ],
        |c| {
            c.get_money("us.documents.qualified_dividends")
                + c.get_money("us.dividends.qualified_direct")
                + c.get_money("us.k1.total_qualified_dividends")
                + c.get_money("us.f8814.total_l9")
        },
    )?;
    bool_node(
        g,
        "us.f1040.l3c.form8814",
        "Form 1040 line 3c Form 8814 checkbox",
        "True when Form 8814 qualified dividends are included on Form 1040 lines 3a/3b",
        CITE_1040,
        &["us.f8814.total_l9"],
        |c| c.get_money("us.f8814.total_l9") > Money::ZERO,
    )?;
    super::copy(g, "us.f1040.l3b", "us.schb.l6", CITE_1040)?;
    super::copy(g, "us.f1040.l6b", "us.f1040.ws.ssbenefits.l18", CITE_1040)?;

    bool_node(
        g,
        "us.f1040.l7b.noschd",
        "Schedule D not required checkbox",
        "True when capital gain distributions are reported directly without Schedule D",
        CITE_1040,
        &[
            "us.capital.schedule_required",
            "us.documents.capital_gain_distributions",
            "us.f8814.total_l10",
        ],
        |c| {
            !c.get_bool("us.capital.schedule_required")
                && (c.get_money("us.documents.capital_gain_distributions")
                    + c.get_money("us.f8814.total_l10"))
                    > Money::ZERO
        },
    )?;

    bool_node(
        g,
        "us.f1040.l7b.child",
        "Form 1040 line 7b Child (Form 8814) checkbox",
        "True when Form 8814 line 10 child capital gain distributions are included",
        CITE_1040,
        &["us.f8814.total_l10"],
        |c| c.get_money("us.f8814.total_l10") > Money::ZERO,
    )?;

    money(
        g,
        "us.f1040.l7a",
        "Form 1040 line 7a: Capital gain or (loss)",
        "Schedule D line 16 (if gain), Schedule D line 21 (if loss capped -$3,000/-$1,500 MFS), or direct/Form 8814 capital gain distributions",
        CITE_1040,
        &[
            "us.capital.schedule_required",
            "us.schd.l16",
            "us.schd.l21",
            "us.documents.capital_gain_distributions",
            "us.f8814.total_l10",
        ],
        |c| {
            if c.get_bool("us.capital.schedule_required") {
                let l16 = c.get_money("us.schd.l16");
                if l16 < Money::ZERO {
                    c.get_money("us.schd.l21")
                } else {
                    l16
                }
            } else {
                c.get_money("us.documents.capital_gain_distributions")
                    + c.get_money("us.f8814.total_l10")
            }
        },
    )?;

    super::copy(g, "us.f1040.l8", "us.sch1.l10", CITE_1040)?;
    super::sum(
        g,
        "us.f1040.l9",
        "Form 1040 line 9: Total income",
        "Lines 1z + 2b + 3b + 4b + 5b + 6b + 7a + 8",
        CITE_1040,
        &[
            "us.f1040.l1z",
            "us.f1040.l2b",
            "us.f1040.l3b",
            "us.f1040.l4b",
            "us.f1040.l5b",
            "us.f1040.l6b",
            "us.f1040.l7a",
            "us.f1040.l8",
        ],
    )?;
    super::copy(g, "us.f1040.l10", "us.sch1.l26", CITE_1040)?;

    money(
        g,
        "us.f1040.l11a",
        "Form 1040 line 11a: Adjusted gross income",
        "Total income (line 9) minus adjustments (line 10)",
        CITE_1040,
        &["us.f1040.l9", "us.f1040.l10"],
        |c| {
            Money::from_cents(compute_f1040_agi(
                c.get_money("us.f1040.l9").cents(),
                c.get_money("us.f1040.l10").cents(),
            ))
        },
    )?;
    super::copy(g, "us.f1040.l11b", "us.f1040.l11a", CITE_1040)?;

    // Line 12a-d checkboxes
    bool_node(
        g,
        "us.f1040.l12a.taxpayer",
        "Line 12a: You can be claimed as a dependent",
        "Taxpayer dependent checkbox",
        CITE_1040,
        &["us.taxpayer.can_be_claimed_as_dependent"],
        |c| c.get_bool("us.taxpayer.can_be_claimed_as_dependent"),
    )?;
    bool_node(
        g,
        "us.f1040.l12a.spouse",
        "Line 12a: Spouse can be claimed as a dependent",
        "Spouse dependent checkbox",
        CITE_1040,
        &["us.spouse.can_be_claimed_as_dependent"],
        |c| c.get_bool("us.spouse.can_be_claimed_as_dependent"),
    )?;
    bool_node(
        g,
        "us.f1040.l12b",
        "Line 12b: Spouse itemizes on separate return",
        "MFS spouse itemizing checkbox (§ 63(c)(6)(A))",
        CITE_1040,
        &["us.filing_status", "us.spouse.itemizes_separate"],
        |c| status(c) == FilingStatus::Mfs && c.get_bool("us.spouse.itemizes_separate"),
    )?;
    bool_node(
        g,
        "us.f1040.l12c",
        "Line 12c: Dual-status alien",
        "Dual-status checkbox (§ 63(c)(6)(B))",
        CITE_1040,
        &["us.taxpayer.is_dual_status"],
        |c| c.get_bool("us.taxpayer.is_dual_status"),
    )?;
    bool_node(
        g,
        "us.f1040.l12d.taxpayer.age",
        "Line 12d: Taxpayer born before Jan 2, 1962",
        "Taxpayer 65+ age checkbox",
        CITE_1040,
        &["us.std_ded.taxpayer_65_or_older"],
        |c| c.get_bool("us.std_ded.taxpayer_65_or_older"),
    )?;
    bool_node(
        g,
        "us.f1040.l12d.taxpayer.blind",
        "Line 12d: Taxpayer blind",
        "Taxpayer blind checkbox",
        CITE_1040,
        &["us.taxpayer.is_blind"],
        |c| c.get_bool("us.taxpayer.is_blind"),
    )?;
    bool_node(
        g,
        "us.f1040.l12d.spouse.age",
        "Line 12d: Spouse born before Jan 2, 1962",
        "Spouse 65+ age checkbox",
        CITE_1040,
        &["us.std_ded.spouse_65_or_older"],
        |c| c.get_bool("us.std_ded.spouse_65_or_older"),
    )?;
    bool_node(
        g,
        "us.f1040.l12d.spouse.blind",
        "Line 12d: Spouse blind",
        "Spouse blind checkbox",
        CITE_1040,
        &["us.spouse.is_blind"],
        |c| c.get_bool("us.spouse.is_blind"),
    )?;

    bool_node(
        g,
        "us.f1040.itemizes",
        "Taxpayer itemizes deductions",
        "True if Schedule A elected, MFS spouse itemizes, or Schedule A exceeds standard deduction",
        CITE_1040,
        &[
            "us.itemizes_deductions",
            "us.scha.itemize_election",
            "us.f1040.l12b",
            "us.scha.l18",
            "us.std_deduction.total",
        ],
        |c| {
            if c.get_bool("us.f1040.l12b") {
                return true;
            }
            let explicit = c.get("us.itemizes_deductions").as_bool();
            let election = c.get("us.scha.itemize_election").as_bool();
            if explicit == Some(true) || election == Some(true) {
                return true;
            }
            if explicit == Some(false) || election == Some(false) {
                return false;
            }
            c.get_money("us.scha.l18") > c.get_money("us.std_deduction.total")
        },
    )?;

    money(
        g,
        "us.f1040.l12e",
        "Form 1040 line 12e: Standard deduction or itemized deductions",
        "Schedule A line 18 if itemizing, otherwise standard deduction",
        CITE_1040,
        &["us.f1040.itemizes", "us.scha.l18", "us.std_deduction.total"],
        |c| {
            if c.get_bool("us.f1040.itemizes") {
                c.get_money("us.scha.l18")
            } else {
                c.get_money("us.std_deduction.total")
            }
        },
    )?;

    // NEW 2026: IRC §§ 63(b)(4), 170(p) non-itemizer cash charitable deduction
    money(
        g,
        "us.f1040.charity_non_itemizer",
        "Non-itemizer cash charitable deduction (IRC § 170(p))",
        "Up to $1,000 ($2,000 MFJ) cash gifts to § 170(b)(1)(A) public charities when not itemizing; capped at 60% of AGI; separate from l12e for AMT",
        CITE_CHARITY,
        &[
            "us.charity.non_itemizer_cash",
            "us.f1040.itemizes",
            "us.f1040.l12b",
            "us.filing_status",
            "us.f1040.l11b",
        ],
        |c| {
            let cash = c.get_money("us.charity.non_itemizer_cash").non_negative();
            if cash.is_zero() {
                return Money::ZERO;
            }
            if c.get_bool("us.f1040.l12b") {
                c.emit_unsupported(
                    "Non-itemizer charitable deduction (§ 170(p)) when MFS spouse itemizes separately requires final 2026 Form 1040 instructions",
                    vec!["us.f1040.charity_non_itemizer".into()],
                    Some(CITE_CHARITY.into()),
                );
                return Money::ZERO;
            }
            if c.get_bool("us.f1040.itemizes") {
                return Money::ZERO;
            }
            let p = Params::load();
            let cap = p.charity_cap(status(c));
            let agi_rate = ExactRate {
                num: p.charity_non_itemizer.agi_limit_rate.numerator(),
                den: p.charity_non_itemizer.agi_limit_rate.denominator(),
            };
            Money::from_cents(compute_f1040_non_itemizer_charity(
                cash.cents(),
                cap.cents(),
                c.get_money("us.f1040.l11b").cents(),
                agi_rate,
            ))
        },
    )?;

    super::copy(g, "us.f1040.l13a", "us.f8995.l15", CITE_1040)?;
    super::copy(g, "us.f1040.l13b", "us.sch1a.l38", CITE_1040)?;

    super::sum(
        g,
        "us.f1040.l14",
        "Form 1040 line 14: Total deductions",
        "Standard deduction (l12e) + non-itemizer charity (IRC § 170(p)) + QBI (l13a) + Schedule 1-A (l13b)",
        CITE_1040,
        &[
            "us.f1040.l12e",
            "us.f1040.charity_non_itemizer",
            "us.f1040.l13a",
            "us.f1040.l13b",
        ],
    )?;

    money(
        g,
        "us.f1040.l15",
        "Form 1040 line 15: Taxable income",
        "max(0, AGI - total deductions)",
        CITE_1040,
        &["us.f1040.l11b", "us.f1040.l14"],
        |c| {
            Money::from_cents(compute_f1040_taxable_income(
                c.get_money("us.f1040.l11b").cents(),
                c.get_money("us.f1040.l14").cents(),
            ))
        },
    )?;

    // Tax computation method determination and worksheets
    bool_node(
        g,
        "us.tax_calc.needs_schd_ws",
        "Requires Schedule D Tax Worksheet",
        "True when Schedule D lines 15 & 16 > 0 and lines 18 or 19 > 0, or Form 4952 line 4g > 0",
        CITE_TAX,
        &[
            "us.capital.schedule_required",
            "us.schd.l15",
            "us.schd.l16",
            "us.schd.l18",
            "us.schd.l19",
            "us.f4952.l4g",
        ],
        |c| {
            let f4952 = c.get_money("us.f4952.l4g") > Money::ZERO;
            if f4952 {
                unsupported(c, "us.f4952.l4g", CITE_TAX);
            }
            (c.get_bool("us.capital.schedule_required")
                && c.get_money("us.schd.l15") > Money::ZERO
                && c.get_money("us.schd.l16") > Money::ZERO
                && (c.get_money("us.schd.l18") > Money::ZERO
                    || c.get_money("us.schd.l19") > Money::ZERO))
                || f4952
        },
    )?;

    bool_node(
        g,
        "us.tax_calc.eligible_qdcgt",
        "Eligible for QDCGT Worksheet",
        "Qualified dividends or net capital gain without Schedule D lines 18/19",
        CITE_TAX,
        &[
            "us.tax_calc.needs_schd_ws",
            "us.f1040.l3a",
            "us.capital.schedule_required",
            "us.f1040.l7a",
            "us.schd.l15",
            "us.schd.l16",
        ],
        |c| {
            !c.get_bool("us.tax_calc.needs_schd_ws")
                && (c.get_money("us.f1040.l3a") > Money::ZERO
                    || (!c.get_bool("us.capital.schedule_required")
                        && c.get_money("us.f1040.l7a") > Money::ZERO)
                    || (c.get_bool("us.capital.schedule_required")
                        && c.get_money("us.schd.l15") > Money::ZERO
                        && c.get_money("us.schd.l16") > Money::ZERO))
        },
    )?;

    text_node(
        g,
        "us.tax_calc.method",
        "Selected tax computation method",
        "schd_tax_ws | qdcgt_ws | rate_schedule",
        CITE_TAX,
        &["us.tax_calc.needs_schd_ws", "us.tax_calc.eligible_qdcgt"],
        |c| {
            if c.get_bool("us.tax_calc.needs_schd_ws") {
                "schd_tax_ws".into()
            } else if c.get_bool("us.tax_calc.eligible_qdcgt") {
                "qdcgt_ws".into()
            } else {
                "rate_schedule".into()
            }
        },
    )?;

    let q_deps = &[
        "us.filing_status",
        "us.f1040.l15",
        "us.f1040.l3a",
        "us.f1040.l7a",
        "us.capital.schedule_required",
        "us.schd.l15",
        "us.schd.l16",
    ];
    let run_qdcgt = |c: &t4a_graph::EvalContext| {
        let ncg = if c.get_bool("us.capital.schedule_required") {
            c.get_money("us.schd.l15")
                .min(c.get_money("us.schd.l16"))
                .non_negative()
        } else {
            c.get_money("us.f1040.l7a").non_negative()
        };
        qdcgt_worksheet(
            status(c),
            c.get_money("us.f1040.l15"),
            c.get_money("us.f1040.l3a"),
            ncg,
        )
    };
    macro_rules! reg_qdcgt {
        ($field:ident, $id:literal) => {
            money(
                g,
                $id,
                $id,
                "Pub 505 Worksheet 2-7 line",
                CITE_TAX,
                q_deps,
                move |c| run_qdcgt(c).$field,
            )?;
        };
    }
    reg_qdcgt!(l4, "us.f1040.ws.qdcgt.l4");
    reg_qdcgt!(l5, "us.f1040.ws.qdcgt.l5");
    reg_qdcgt!(l9, "us.f1040.ws.qdcgt.l9");
    reg_qdcgt!(l17, "us.f1040.ws.qdcgt.l17");
    reg_qdcgt!(l22, "us.f1040.ws.qdcgt.l22");
    reg_qdcgt!(l25, "us.f1040.ws.qdcgt.l25");

    let schd_ws_deps = &[
        "us.filing_status",
        "us.f1040.l15",
        "us.f1040.l3a",
        "us.schd.l15",
        "us.schd.l16",
        "us.schd.l18",
        "us.schd.l19",
    ];
    let run_schd_ws = |c: &t4a_graph::EvalContext| {
        schedule_d_tax_worksheet(
            status(c),
            c.get_money("us.f1040.l15"),
            c.get_money("us.f1040.l3a"),
            Money::ZERO,
            Money::ZERO,
            c.get_money("us.schd.l15"),
            c.get_money("us.schd.l16"),
            c.get_money("us.schd.l18"),
            c.get_money("us.schd.l19"),
        )
    };
    for line_no in [10_usize, 13, 14, 18, 21, 47] {
        money(
            g,
            &format!("us.schd.ws.tax.l{line_no}"),
            &format!("Schedule D Tax Worksheet line {line_no}"),
            "TY2026 Schedule D Tax Worksheet line",
            CITE_TAX,
            schd_ws_deps,
            move |c| run_schd_ws(c).lines[line_no],
        )?;
    }

    money(
        g,
        "us.f1040.l16",
        "Form 1040 line 16: Tax",
        "Computed from TY2026 Rate Schedules (`Rev. Proc. 2025-32 § 4.01`), QDCGT Worksheet, Schedule D Tax Worksheet, Form 8615, or Form 2555 FEITW",
        CITE_TAX,
        &[
            "us.filing_status",
            "us.f1040.l15",
            "us.tax_calc.needs_schd_ws",
            "us.tax_calc.eligible_qdcgt",
            "us.f1040.ws.qdcgt.l25",
            "us.schd.ws.tax.l47",
            "us.f2555.filed",
            "us.f2555.feiw_tax",
            "us.f8615.active",
            "us.f8615.l18",
            "us.f4972.tax",
            "us.schj.filed",
            "us.f8814.total_l15",
        ],
        |c| {
            let p = Params::load();
            if c.get_money("us.f4972.tax") > Money::ZERO {
                unsupported(c, "us.f4972.tax", CITE_TAX);
            }
            if c.get_bool("us.schj.filed") {
                unsupported(c, "us.schj.filed", CITE_TAX);
            }

            let l15 = c.get_money("us.f1040.l15");
            let tax = if c.get_bool("us.f8615.active") {
                c.get_money("us.f8615.l18")
            } else if c.get_bool("us.f2555.filed") {
                c.get_money("us.f2555.feiw_tax")
            } else if c.get_bool("us.tax_calc.needs_schd_ws") {
                c.get_money("us.schd.ws.tax.l47")
            } else if c.get_bool("us.tax_calc.eligible_qdcgt") {
                c.get_money("us.f1040.ws.qdcgt.l25")
            } else {
                regular_tax(status(c), l15)
            };
            if l15 < p.tax_table.use_table_below
                && tax > Money::ZERO
                && !c.get_bool("us.f8615.active")
                && !c.get_bool("us.f2555.filed")
            {
                c.emit_info(
                    "Taxable income is under $100,000: regular tax is computed from the exact TY2026 Rate Schedules (`Rev. Proc. 2025-32 § 4.01`); final `i1040gi (2026)` Tax Table midpoints may differ by a few dollars.",
                    vec!["us.f1040.l16".into()],
                    Some(CITE_TAX.into()),
                );
            }
            tax + c.get_money("us.f8814.total_l15")
        },
    )?;

    bool_node(
        g,
        "us.f1040.l16.box1_8814",
        "Form 1040 line 16 Box 1 (Form 8814)",
        "True when Form 8814 line 15 tax is included in Form 1040 line 16",
        CITE_TAX,
        &["us.f8814.total_l15"],
        |c| c.get_money("us.f8814.total_l15") > Money::ZERO,
    )?;

    super::copy(g, "us.f1040.l17", "us.sch2.l3", CITE_1040)?;
    super::sum(
        g,
        "us.f1040.l18",
        "Form 1040 line 18",
        "Line 16 + line 17",
        CITE_1040,
        &["us.f1040.l16", "us.f1040.l17"],
    )?;
    super::copy(g, "us.f1040.l19", "us.sch8812.l14", CITE_1040)?;
    super::copy(g, "us.f1040.l20", "us.sch3.l8", CITE_1040)?;
    super::sum(
        g,
        "us.f1040.l21",
        "Form 1040 line 21: Nonrefundable credits",
        "Line 19 + line 20",
        CITE_1040,
        &["us.f1040.l19", "us.f1040.l20"],
    )?;

    money(
        g,
        "us.f1040.l22",
        "Form 1040 line 22",
        "max(0, line 18 - line 21)",
        CITE_1040,
        &["us.f1040.l18", "us.f1040.l21"],
        |c| {
            Money::from_cents(
                compute_f1040_nonrefundable_credit_cap(
                    c.get_money("us.f1040.l18").cents(),
                    c.get_money("us.f1040.l21").cents(),
                )
                .tax_after_credits_cents,
            )
        },
    )?;
    super::copy(g, "us.f1040.l23", "us.sch2.l21", CITE_1040)?;
    super::sum(
        g,
        "us.f1040.l24",
        "Form 1040 line 24: Total tax",
        "Line 22 + line 23",
        CITE_1040,
        &["us.f1040.l22", "us.f1040.l23"],
    )?;

    // Payments, credits, refund, balance due
    super::copy(g, "us.f1040.l25a", "us.documents.w2_withholding", CITE_1040)?;
    super::copy(
        g,
        "us.f1040.l25b",
        "us.documents.other_withholding",
        CITE_1040,
    )?;
    money(
        g,
        "us.f1040.l25c",
        "Form 1040 line 25c: Other withholding",
        "Form 8959 line 24 Additional Medicare withholding plus direct other withholding",
        CITE_1040,
        &["us.f8959.l24", "us.f1040.other_withholding"],
        |c| c.get_money("us.f8959.l24") + c.get_money("us.f1040.other_withholding"),
    )?;
    super::sum(
        g,
        "us.f1040.l25d",
        "Form 1040 line 25d: Total withholding",
        "Lines 25a + 25b + 25c",
        CITE_1040,
        &["us.f1040.l25a", "us.f1040.l25b", "us.f1040.l25c"],
    )?;
    money(
        g,
        "us.f1040.l26",
        "Form 1040 line 26: Estimated tax payments",
        "2026 estimated payments + prior-year overpayment applied",
        CITE_1040,
        &[
            "us.estimated_payments_made",
            "us.estimated_payment.*.amount",
            "us.f2210.prior_overpayment_applied",
        ],
        |c| {
            (c.get_money("us.estimated_payments_made")
                + c.sum_money("us.estimated_payment.*.amount")
                + c.get_money("us.f2210.prior_overpayment_applied"))
            .non_negative()
        },
    )?;

    super::copy(g, "us.f1040.l27a", "us.eic.credit", CITE_1040)?;
    super::copy(g, "us.f1040.l28", "us.sch8812.l27", CITE_1040)?;
    super::copy(g, "us.f1040.l29", "us.f8863.l8", CITE_1040)?;
    super::copy(g, "us.f1040.l30", "us.f8839.l13", CITE_1040)?;
    super::copy(g, "us.f1040.l31", "us.sch3.l15", CITE_1040)?;
    money(
        g,
        "us.f1040.l32",
        "Form 1040 line 32: Total other payments and refundable credits",
        "Lines 27a + 28 + 29 + 30 + 31 minus Schedule 3-A disallowed federal public benefit (line 32b)",
        CITE_1040,
        &[
            "us.f1040.l27a",
            "us.f1040.l28",
            "us.f1040.l29",
            "us.f1040.l30",
            "us.f1040.l31",
            "us.sch3a.l8",
        ],
        |c| {
            Money::from_cents(compute_f1040_other_payments(
                &[
                    c.get_money("us.f1040.l27a").cents(),
                    c.get_money("us.f1040.l28").cents(),
                    c.get_money("us.f1040.l29").cents(),
                    c.get_money("us.f1040.l30").cents(),
                    c.get_money("us.f1040.l31").cents(),
                ],
                c.get_money("us.sch3a.l8").cents(),
            ))
        },
    )?;
    money(
        g,
        "us.f1040.l33",
        "Form 1040 line 33: Total payments",
        "Lines 25d + 26 + 32",
        CITE_1040,
        &["us.f1040.l25d", "us.f1040.l26", "us.f1040.l32"],
        |c| {
            Money::from_cents(compute_f1040_total_payments(
                c.get_money("us.f1040.l25d").cents(),
                c.get_money("us.f1040.l26").cents(),
                c.get_money("us.f1040.l32").cents(),
            ))
        },
    )?;

    money(
        g,
        "us.f1040.l38",
        "Form 1040 line 38: Estimated tax penalty",
        "Form 2210 Regular Method penalty (us.f2210.penalty); raw us.f1040.l38_input remains Unsupported",
        CITE_1040,
        &["us.f1040.l38_input", "us.f2210.penalty"],
        |c| {
            let direct = c.get_money("us.f1040.l38_input").non_negative();
            if direct > Money::ZERO {
                c.emit_unsupported(
                    "Direct Form 1040 line 38 penalty override requires Form 2210 Regular Method computation (us.f2210.compute_regular_penalty)",
                    vec!["us.f1040.l38_input".into()],
                    Some("irs.dft.f2210.2026".into()),
                );
            }
            (direct + c.get_money("us.f2210.penalty")).non_negative()
        },
    )?;

    money(
        g,
        "us.f1040.l34",
        "Form 1040 line 34: Overpaid",
        "max(0, total payments - total tax)",
        CITE_1040,
        &["us.f1040.l33", "us.f1040.l24"],
        |c| {
            Money::from_cents(
                compute_f1040_settlement(
                    c.get_money("us.f1040.l24").cents(),
                    0,
                    c.get_money("us.f1040.l33").cents(),
                    0,
                )
                .overpaid_cents,
            )
        },
    )?;

    money(
        g,
        "us.f1040.l36",
        "Form 1040 line 36: Overpayment applied to next year's estimated tax",
        "min(requested applied amount, max(0, line 34 - line 38))",
        CITE_1040,
        &[
            "us.refund.apply_to_estimated_tax",
            "us.f1040.l34",
            "us.f1040.l38",
        ],
        |c| {
            Money::from_cents(compute_f1040_applied_to_est(
                c.get_money("us.f1040.l34").cents(),
                c.get_money("us.f1040.l38").cents(),
                c.get_money("us.refund.apply_to_estimated_tax").cents(),
            ))
        },
    )?;

    money(
        g,
        "us.f1040.l35a",
        "Form 1040 line 35a: Refunded to you",
        "max(0, line 34 - line 38 - line 36)",
        CITE_1040,
        &["us.f1040.l34", "us.f1040.l38", "us.f1040.l36"],
        |c| {
            Money::from_cents(compute_f1040_refund(
                c.get_money("us.f1040.l34").cents(),
                c.get_money("us.f1040.l38").cents(),
                c.get_money("us.f1040.l36").cents(),
            ))
        },
    )?;

    money(
        g,
        "us.f1040.l37",
        "Form 1040 line 37: Amount you owe",
        "max(0, total tax + penalty - total payments)",
        CITE_1040,
        &["us.f1040.l24", "us.f1040.l38", "us.f1040.l33"],
        |c| {
            Money::from_cents(
                compute_f1040_settlement(
                    c.get_money("us.f1040.l24").cents(),
                    c.get_money("us.f1040.l38").cents(),
                    c.get_money("us.f1040.l33").cents(),
                    0,
                )
                .amount_owed_cents,
            )
        },
    )?;

    Ok(())
}
