//! Schedule 1 — Additional Income and Adjustments to Income (`irs.f1040s1.2025`,
//! `irs.rp-25-32.2025 §§ 4.12, 4.29`, `irs.p970.2025`).

use super::{money, status};
use crate::Params;
use t4a_graph::{Graph, GraphError};
use t4a_model::FilingStatus;
use t4a_money::Money;
use t4a_tax_kernel::core_forms::{
    StudentLoanInterestParams, compute_sch1_additional_income, compute_sch1_educator_expenses,
    compute_sch1_student_loan_interest, compute_sch1_total_adjustments,
};

const CITE: &str = "irs.f1040s1.2025, pp. 1-2; irs.rp-25-32.2025 §§ 4.12, 4.29, pp. 17, 23; irs.p970.2025, pp. 30-33";

/// Registers Schedule 1 income lines (`l1..l10`) and adjustment lines (`l11..l26`).
pub fn register(g: &mut Graph) -> Result<(), GraphError> {
    let inputs = [
        (
            "us.sch1.l1",
            "Taxable refunds, credits, or offsets of state and local income taxes",
        ),
        ("us.sch1.l2a", "Alimony received"),
        (
            "us.sch1.unemployment_direct",
            "Direct unemployment compensation not on 1099-G",
        ),
        ("us.sch1.other_income", "Schedule 1 line 8z other income"),
        (
            "us.sch1.l8o",
            "Schedule 1 line 8o: Form 8992 § 951A(a) Net CFC Tested Income (NCTI) inclusion",
        ),
        (
            "us.sch1.alimony_paid",
            "Alimony paid (pre-2019 divorce decree)",
        ),
        (
            "us.taxpayer.educator_expenses",
            "Taxpayer qualified educator expenses",
        ),
        (
            "us.taxpayer.is_eligible_educator",
            "Taxpayer is an eligible educator",
        ),
        (
            "us.spouse.educator_expenses",
            "Spouse qualified educator expenses",
        ),
        (
            "us.spouse.is_eligible_educator",
            "Spouse is an eligible educator",
        ),
        (
            "us.sch1.student_loan_interest_paid",
            "Direct student loan interest paid",
        ),
        ("us.sch1.l24z", "Other adjustments to income"),
    ];
    for (id, label) in inputs {
        g.register_input(id, label);
    }

    // Part I — Additional Income
    money(
        g,
        "us.sch1.l3",
        "Business income or (loss)",
        "From Schedule C total net profit",
        CITE,
        &["us.schc.total_net_profit"],
        |c| c.get_money("us.schc.total_net_profit"),
    )?;

    money(
        g,
        "us.sch1.l7",
        "Unemployment compensation",
        "Sum of Form 1099-G box 1 and direct unemployment compensation",
        CITE,
        &["us.1099-g.*.box1", "us.sch1.unemployment_direct"],
        |c| c.sum_money("us.1099-g.*.box1") + c.get_money("us.sch1.unemployment_direct"),
    )?;

    money(
        g,
        "us.sch1.l8z",
        "Other income",
        "Sum of 1099-MISC box 3, direct other income, and Form 8814 line 12",
        CITE,
        &[
            "us.1099-misc.*.box3",
            "us.sch1.other_income",
            "us.f8814.total_l12",
        ],
        |c| {
            c.sum_money("us.1099-misc.*.box3")
                + c.get_money("us.sch1.other_income")
                + c.get_money("us.f8814.total_l12")
        },
    )?;

    super::copy(
        g,
        "us.sch1.l4",
        "us.f4797.l20b",
        "irs.dft.f1040s1.2026, Line 4; irs.dft.f4797.2026, Line 20b",
    )?;
    super::copy(g, "us.sch1.l5", "us.sche.l41", CITE)?;
    super::copy(
        g,
        "us.sch1.l8d",
        "us.f2555.sch1_l8d",
        "irs.dft.f1040s1.2026, Line 8d; irs.dft.f2555.2026, Line 45",
    )?;
    super::copy(
        g,
        "us.sch1.l8p",
        "us.f461.excess_business_loss",
        "irs.dft.f1040s1.2026, Line 8p; irs.dft.f461.2026, Line 16",
    )?;

    money(
        g,
        "us.sch1.l10",
        "Total additional income",
        "Schedule 1 lines 1 + 2a + 3 + 4 + 5 + 7 + 8d + 8o + 8p + 8z (-> Form 1040 line 8)",
        CITE,
        &[
            "us.sch1.l1",
            "us.sch1.l2a",
            "us.sch1.l3",
            "us.sch1.l4",
            "us.sch1.l5",
            "us.sch1.l7",
            "us.sch1.l8d",
            "us.sch1.l8o",
            "us.sch1.l8p",
            "us.sch1.l8z",
        ],
        |c| {
            Money::from_cents(compute_sch1_additional_income(&[
                c.get_money("us.sch1.l1").cents(),
                c.get_money("us.sch1.l2a").cents(),
                c.get_money("us.sch1.l3").cents(),
                c.get_money("us.sch1.l4").cents(),
                c.get_money("us.sch1.l5").cents(),
                c.get_money("us.sch1.l7").cents(),
                c.get_money("us.sch1.l8d").cents(),
                c.get_money("us.sch1.l8o").cents(),
                c.get_money("us.sch1.l8p").cents(),
                c.get_money("us.sch1.l8z").cents(),
            ]))
        },
    )?;

    // Part II — Adjustments to Income
    money(
        g,
        "us.sch1.educator_total",
        "Educator expenses",
        "Up to $350 per eligible educator ($700 MFJ if both eligible) (`Rev. Proc. 2025-32 § 4.12`)",
        CITE,
        &[
            "us.filing_status",
            "us.taxpayer.educator_expenses",
            "us.taxpayer.is_eligible_educator",
            "us.spouse.educator_expenses",
            "us.spouse.is_eligible_educator",
        ],
        |c| {
            let cap = Params::load().adjustments.educator_expense_max;
            let tp_ok = c
                .get("us.taxpayer.is_eligible_educator")
                .as_bool()
                .unwrap_or(true);
            let sp_ok = c
                .get("us.spouse.is_eligible_educator")
                .as_bool()
                .unwrap_or(true);
            Money::from_cents(compute_sch1_educator_expenses(
                c.get_money("us.taxpayer.educator_expenses").cents(),
                tp_ok,
                status(c) == FilingStatus::Mfj,
                c.get_money("us.spouse.educator_expenses").cents(),
                sp_ok,
                cap.cents(),
            ))
        },
    )?;

    super::copy(g, "us.sch1.l11", "us.sch1.educator_total", CITE)?;
    super::copy(g, "us.sch1.l13", "us.f8889.l13", CITE)?;
    super::copy(g, "us.sch1.l15", "us.schse.l13", CITE)?;
    super::copy(g, "us.sch1.l17", "us.f7206.l14", CITE)?;
    super::copy(
        g,
        "us.sch1.l18",
        "us.documents.early_withdrawal_penalty",
        CITE,
    )?;

    money(
        g,
        "us.sch1.l19a",
        "Alimony paid",
        "Pre-2019 deductible alimony paid",
        CITE,
        &["us.sch1.alimony_paid"],
        |c| c.get_money("us.sch1.alimony_paid").non_negative(),
    )?;

    money(
        g,
        "us.sch1.l21",
        "Student loan interest deduction",
        "Up to $2,500, phased out $85k-$100k ($175k-$205k MFJ), ineligible if MFS (`Rev. Proc. 2025-32 § 4.29`)",
        CITE,
        &[
            "us.filing_status",
            "us.1098-e.*.box1",
            "us.sch1.student_loan_interest_paid",
            "us.documents.wages",
            "us.schb.l4",
            "us.schb.l6",
            "us.f1040.l4b",
            "us.f1040.l5b",
            "us.f1040.ws.ssbenefits.l18",
            "us.f1040.l7a",
            "us.sch1.l10",
            "us.sch1.l11",
            "us.sch1.l13",
            "us.sch1.l15",
            "us.sch1.l17",
            "us.sch1.l18",
            "us.sch1.l19a",
            "us.sch1.l20",
            "us.sch1.l24j",
            "us.sch1.l24z",
            "us.f2555.excluded_income",
        ],
        |c| {
            let fs = status(c);
            if fs == FilingStatus::Mfs {
                return Money::ZERO;
            }
            let p = Params::load();
            let paid =
                c.sum_money("us.1098-e.*.box1") + c.get_money("us.sch1.student_loan_interest_paid");
            let total_inc = c.get_money("us.documents.wages")
                + c.get_money("us.schb.l4")
                + c.get_money("us.schb.l6")
                + c.get_money("us.f1040.l4b")
                + c.get_money("us.f1040.l5b")
                + c.get_money("us.f1040.ws.ssbenefits.l18")
                + c.get_money("us.f1040.l7a")
                + c.get_money("us.sch1.l10")
                + c.get_money("us.f2555.excluded_income");
            let other_adj = c.get_money("us.sch1.l11")
                + c.get_money("us.sch1.l13")
                + c.get_money("us.sch1.l15")
                + c.get_money("us.sch1.l17")
                + c.get_money("us.sch1.l18")
                + c.get_money("us.sch1.l19a")
                + c.get_money("us.sch1.l20")
                + c.get_money("us.sch1.l24j")
                + c.get_money("us.sch1.l24z");
            let magi = (total_inc - other_adj).non_negative();
            let [low, high] = if fs == FilingStatus::Mfj {
                p.adjustments.sli_phaseout_mfj
            } else {
                p.adjustments.sli_phaseout_single
            };
            Money::from_cents(compute_sch1_student_loan_interest(
                fs == FilingStatus::Mfs,
                paid.cents(),
                magi.cents(),
                StudentLoanInterestParams {
                    max_deduction_cents: p.adjustments.student_loan_interest_max.cents(),
                    phaseout_low_cents: low.cents(),
                    phaseout_high_cents: high.cents(),
                },
            ))
        },
    )?;

    super::copy(
        g,
        "us.sch1.l24j",
        "us.f2555.l50",
        "irs.dft.f1040s1.2026, Line 24j; irs.dft.f2555.2026, Line 50",
    )?;

    money(
        g,
        "us.sch1.l26",
        "Total adjustments to income",
        "Schedule 1 Part II total (-> Form 1040 line 10)",
        CITE,
        &[
            "us.sch1.l11",
            "us.sch1.l13",
            "us.sch1.l15",
            "us.sch1.l17",
            "us.sch1.l18",
            "us.sch1.l19a",
            "us.sch1.l20",
            "us.sch1.l21",
            "us.sch1.l24j",
            "us.sch1.l24z",
        ],
        |c| {
            Money::from_cents(compute_sch1_total_adjustments(&[
                c.get_money("us.sch1.l11").cents(),
                c.get_money("us.sch1.l13").cents(),
                c.get_money("us.sch1.l15").cents(),
                c.get_money("us.sch1.l17").cents(),
                c.get_money("us.sch1.l18").cents(),
                c.get_money("us.sch1.l19a").cents(),
                c.get_money("us.sch1.l20").cents(),
                c.get_money("us.sch1.l21").cents(),
                c.get_money("us.sch1.l24j").cents(),
                c.get_money("us.sch1.l24z").cents(),
            ]))
        },
    )?;

    Ok(())
}
