//! Schedule 8812 — Credits for Qualifying Children and Other Dependents
//! (`Rev. Proc. 2025-32 § 4.05`, `P.L. 119-21 § 70104`, `congress.usc26.2026 § 24`).

use super::{money, status};
use crate::Params;
use t4a_graph::{EvalContext, Graph, GraphError};
use t4a_model::FilingStatus;
use t4a_money::{ExactRate, Money};
use t4a_tax_kernel::f8812::{
    CtcParams, compute_actc_refundable, compute_ctc_nonrefundable, compute_ctc_phaseout_reduction,
};

fn ctc_params(p: &Params, fs: FilingStatus) -> CtcParams {
    let thr = if fs == FilingStatus::Mfj {
        p.child_tax_credit.phaseout_threshold_mfj
    } else {
        p.child_tax_credit.phaseout_threshold_other
    };
    CtcParams {
        amount_per_child_cents: p.child_tax_credit.amount_per_child.cents(),
        other_dependent_amount_cents: p.child_tax_credit.other_dependent_amount.cents(),
        actc_max_per_child_cents: p.child_tax_credit.actc_max_per_child.cents(),
        actc_earned_income_floor_cents: p.child_tax_credit.actc_earned_income_floor.cents(),
        actc_earned_income_rate: ExactRate {
            num: p.child_tax_credit.actc_earned_income_rate.numerator(),
            den: p.child_tax_credit.actc_earned_income_rate.denominator(),
        },
        phaseout_threshold_cents: thr.cents(),
        phaseout_step_cents: p.child_tax_credit.phaseout_step.cents(),
        phaseout_reduction_cents: p.child_tax_credit.phaseout_reduction.cents(),
    }
}

const CITE: &str = "irs.rp-25-32.2025 § 4.05, p. 14; congress.pl119-21.2025 § 70104, pp. 90-91; congress.usc26.2026 § 24(c)(1); irs.f1040s8.2025; irs.i1040s8.2025";

fn taxpayer_has_valid_ctc_ssn(c: &EvalContext) -> bool {
    let tp = c.get_bool("us.taxpayer.ssn_valid_for_employment");
    if status(c) == FilingStatus::Mfj {
        tp || c.get_bool("us.spouse.ssn_valid_for_employment")
    } else {
        tp
    }
}

/// Registers Schedule 8812 lines (`l5`, `l7`, `l8`, `l11`, `l12`, `l14`, `l27`).
pub fn register(g: &mut Graph) -> Result<(), GraphError> {
    g.register_input(
        "us.sch8812.include_combat_pay",
        "Include nontaxable combat pay in ACTC earned income",
    );

    money(
        g,
        "us.sch8812.l5",
        "Schedule 8812 line 5: Initial Child Tax Credit",
        "$2,200 * qualifying children under age 17 (if taxpayer/MFJ spouse holds valid SSN)",
        CITE,
        &[
            "us.dependents.ctc_count",
            "us.filing_status",
            "us.taxpayer.ssn_valid_for_employment",
            "us.spouse.ssn_valid_for_employment",
        ],
        |c| {
            if !taxpayer_has_valid_ctc_ssn(c) {
                return Money::ZERO;
            }
            let p = Params::load();
            Money::from_cents(
                p.child_tax_credit.amount_per_child.cents()
                    * c.get_integer("us.dependents.ctc_count"),
            )
        },
    )?;

    money(
        g,
        "us.sch8812.l7",
        "Schedule 8812 line 7: Credit for Other Dependents",
        "$500 * other qualifying dependents",
        CITE,
        &["us.dependents.odc_count"],
        |c| {
            let p = Params::load();
            Money::from_cents(
                p.child_tax_credit.other_dependent_amount.cents()
                    * c.get_integer("us.dependents.odc_count"),
            )
        },
    )?;

    money(
        g,
        "us.sch8812.l8",
        "Schedule 8812 line 8: Total tentative credits",
        "Line 5 + line 7",
        CITE,
        &["us.sch8812.l5", "us.sch8812.l7"],
        |c| c.get_money("us.sch8812.l5") + c.get_money("us.sch8812.l7"),
    )?;

    money(
        g,
        "us.sch8812.l11",
        "Schedule 8812 line 11: Phaseout reduction",
        "$50 per $1,000 (or fraction thereof) over $400,000 MFJ / $200,000 Other",
        CITE,
        &["us.filing_status", "us.f1040.l11b"],
        |c| {
            let p = Params::load();
            Money::from_cents(compute_ctc_phaseout_reduction(
                c.get_money("us.f1040.l11b").cents(),
                ctc_params(p, status(c)),
            ))
        },
    )?;

    money(
        g,
        "us.sch8812.l12",
        "Schedule 8812 line 12: Credits after phaseout",
        "max(0, line 8 - line 11)",
        CITE,
        &["us.sch8812.l8", "us.sch8812.l11"],
        |c| (c.get_money("us.sch8812.l8") - c.get_money("us.sch8812.l11")).non_negative(),
    )?;

    money(
        g,
        "us.sch8812.l13",
        "Schedule 8812 line 13: Credit Limit Worksheet A",
        "Form 1040 line 18 less prior Schedule 3 nonrefundable credits (excluding line 5a Form 5695 to avoid dependency cycle)",
        CITE,
        &[
            "us.f1040.l18",
            "us.sch3.l1",
            "us.sch3.l2",
            "us.sch3.l3",
            "us.sch3.l4",
            "us.sch3.l6d",
            "us.sch3.l6l",
        ],
        |c| {
            let prior_sch3 = c.get_money("us.sch3.l1")
                + c.get_money("us.sch3.l2")
                + c.get_money("us.sch3.l3")
                + c.get_money("us.sch3.l4")
                + c.get_money("us.sch3.l6d")
                + c.get_money("us.sch3.l6l");
            (c.get_money("us.f1040.l18") - prior_sch3).non_negative()
        },
    )?;

    money(
        g,
        "us.sch8812.l14",
        "Schedule 8812 line 14: Nonrefundable Child Tax Credit / ODC",
        "min(line 12, line 13) (-> Form 1040 line 19)",
        CITE,
        &["us.sch8812.l12", "us.sch8812.l13"],
        |c| {
            Money::from_cents(compute_ctc_nonrefundable(
                c.get_money("us.sch8812.l12").cents(),
                0,
                c.get_money("us.sch8812.l13").cents(),
            ))
        },
    )?;

    money(
        g,
        "us.sch8812.l27",
        "Schedule 8812 line 27: Additional Child Tax Credit (refundable)",
        "min(unused CTC up to $1,700/child, max(15% * max(0, earned - $2,500), 3+-child SS/Med alt)) (-> Form 1040 line 28)",
        CITE,
        &[
            "us.dependents.ctc_count",
            "us.filing_status",
            "us.taxpayer.ssn_valid_for_employment",
            "us.spouse.ssn_valid_for_employment",
            "us.sch8812.l5",
            "us.sch8812.l12",
            "us.sch8812.l14",
            "us.f1040.l1z",
            "us.f1040.l1i",
            "us.sch8812.include_combat_pay",
            "us.schc.total_net_profit",
            "us.schse.l13",
            "us.documents.w2_ss_tax.taxpayer",
            "us.documents.w2_ss_tax.spouse",
            "us.documents.medicare_tax_withheld",
            "us.f8959.l24",
            "us.sch3.l11",
            "us.f2555.filed",
        ],
        |c| {
            if c.get_bool("us.f2555.filed") {
                return Money::ZERO;
            }
            if !taxpayer_has_valid_ctc_ssn(c) {
                return Money::ZERO;
            }
            let ctc_n = c.get_integer("us.dependents.ctc_count");
            if ctc_n <= 0 {
                return Money::ZERO;
            }
            let p = Params::load();
            let se_earned = (c.get_money("us.schc.total_net_profit") - c.get_money("us.schse.l13"))
                .max(Money::ZERO);
            let combat = if c.get_bool("us.sch8812.include_combat_pay") {
                c.get_money("us.f1040.l1i")
            } else {
                Money::ZERO
            };
            let earned = (c.get_money("us.f1040.l1z") + se_earned + combat).non_negative();
            let alt_tax = if ctc_n >= 3 {
                // Part II-B alternative for 3+ qualifying children: SS/Med tax paid minus EIC/excess SS
                let ss_tax = c.get_money("us.documents.w2_ss_tax.taxpayer")
                    + c.get_money("us.documents.w2_ss_tax.spouse");
                let med_tax = (c.get_money("us.documents.medicare_tax_withheld")
                    - c.get_money("us.f8959.l24"))
                .non_negative();
                (ss_tax + med_tax + c.get_money("us.schse.l13") - c.get_money("us.sch3.l11"))
                    .non_negative()
            } else {
                Money::ZERO
            };
            Money::from_cents(compute_actc_refundable(
                ctc_n,
                c.get_money("us.sch8812.l5").cents(),
                c.get_money("us.sch8812.l12").cents(),
                c.get_money("us.sch8812.l14").cents(),
                earned.cents(),
                alt_tax.cents(),
                ctc_params(p, status(c)),
            ))
        },
    )?;

    Ok(())
}
