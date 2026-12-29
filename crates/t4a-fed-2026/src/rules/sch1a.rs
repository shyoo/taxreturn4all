//! Schedule 1-A — Additional Deductions (`P.L. 119-21 §§ 70103, 70201-70203`):
//! Part II Qualified Tips, Part III Qualified Overtime, Part IV Car Loan Interest, Part V Enhanced Senior Deduction.

use super::{money, status, unsupported};
use crate::Params;
use t4a_graph::{EvalContext, Graph, GraphError};
use t4a_model::FilingStatus;
use t4a_money::{ExactRate, Money};
use t4a_tax_kernel::core_forms::{
    StepPhaseoutParams, compute_sch1a_car_loan_interest, compute_sch1a_qualified_overtime,
    compute_sch1a_qualified_tips, compute_sch1a_senior_excess_magi,
    compute_sch1a_senior_individual, compute_sch1a_senior_per_person,
    compute_sch1a_senior_phaseout, compute_sch1a_tips_total, compute_sch1a_total, sum_cents,
};

const CITE: &str = "congress.pl119-21.2025 §§ 70103, 70201-70203, pp. 89-90, 100-109; irs.f1040s1a.2025; irs.f1040es.2026, pp. 3-4";

fn valid_joint_or_taxpayer_ssn(c: &EvalContext) -> bool {
    c.get_bool("us.taxpayer.ssn_valid_for_employment")
        || (status(c) == FilingStatus::Mfj && c.get_bool("us.spouse.ssn_valid_for_employment"))
}

/// Registers Schedule 1-A lines (`l3`, `l13`, `l21`, `l30`, `l33..l38`).
pub fn register(g: &mut Graph) -> Result<(), GraphError> {
    let inputs = [
        (
            "us.tips.is_eligible",
            "Qualified tips eligibility confirmed",
        ),
        (
            "us.tips.employee.*.reported",
            "Employee W-2/other reported qualified tips",
        ),
        (
            "us.tips.employee.*.unreported",
            "Employee Form 4137 unreported qualified tips",
        ),
        ("us.tips.trade_or_business", "Self-employed qualified tips"),
        (
            "us.tips.trade_or_business_net_income",
            "Net income cap for trade/business tips",
        ),
        (
            "us.overtime.is_eligible",
            "Qualified overtime FLSA eligibility confirmed",
        ),
        (
            "us.overtime.w2_box1_qualified",
            "Manual W-2 box 1 qualified overtime compensation",
        ),
        (
            "us.overtime.non_w2_qualified",
            "Manual non-W-2 qualified overtime compensation",
        ),
        (
            "us.overtime.qualified",
            "Qualified overtime compensation (shorthand)",
        ),
        (
            "us.car_loan.is_eligible",
            "Car loan interest eligibility confirmed",
        ),
        (
            "us.car_loan.interest_paid",
            "Qualified passenger vehicle loan interest paid",
        ),
        (
            "us.car_loan.*.interest_paid",
            "Qualified vehicle loan interest paid per loan",
        ),
        ("us.car_loan.vin_provided", "Vehicle VIN reported on return"),
        ("us.car_loan.vin", "Vehicle Identification Number (VIN)"),
        (
            "us.car_loan.us_final_assembly",
            "Vehicle underwent final assembly in the U.S.",
        ),
        (
            "us.car_loan.originated_after_2024",
            "Loan originated after December 31, 2024",
        ),
        (
            "us.car_loan.first_personal_use",
            "Original use began with taxpayer for personal use",
        ),
        (
            "us.car_loan.under_14000_lbs",
            "Vehicle gross weight rating under 14,000 lbs",
        ),
    ];
    for (id, label) in inputs {
        g.register_input(id, label);
    }

    money(
        g,
        "us.sch1a.l3",
        "Modified adjusted gross income for Schedule 1-A",
        "Form 1040 line 11b (Form 2555 / §§ 931, 933 exclusions unsupported)",
        CITE,
        &["us.f1040.l11b"],
        |c| c.get_money("us.f1040.l11b").non_negative(),
    )?;

    // Part II: Qualified Tips (IRC § 224)
    money(
        g,
        "us.sch1a.l4c",
        "Employee qualified tips",
        "Sum of W-2 coded/unreported qualified tips",
        CITE,
        &[
            "us.documents.w2_qualified_tips",
            "us.tips.employee.*.reported",
            "us.tips.employee.*.unreported",
        ],
        |c| {
            c.get_money("us.documents.w2_qualified_tips")
                + c.sum_money("us.tips.employee.*.reported")
                + c.sum_money("us.tips.employee.*.unreported")
        },
    )?;

    money(
        g,
        "us.sch1a.l13",
        "Qualified tips deduction (IRC § 224)",
        "Capped at $25,000, reduced by $100 per $1,000 above $150,000 ($300,000 MFJ); requires SSN and not MFS",
        CITE,
        &[
            "us.filing_status",
            "us.sch1a.l3",
            "us.sch1a.l4c",
            "us.documents.w2_qualified_tips",
            "us.documents.other_qualified_tips",
            "us.tips.is_eligible",
            "us.tips.employee.*.reported",
            "us.tips.employee.*.unreported",
            "us.tips.trade_or_business",
            "us.tips.trade_or_business_net_income",
            "us.w2.*.box7_qualified_tips",
            "us.taxpayer.ssn_valid_for_employment",
            "us.spouse.ssn_valid_for_employment",
        ],
        |c| {
            let p = Params::load();
            let fs = status(c);
            let emp_tips = c.get_money("us.sch1a.l4c");
            let tb_raw = c.get_money("us.documents.other_qualified_tips")
                + c.get_money("us.tips.trade_or_business");
            let tb_net_opt = c.get("us.tips.trade_or_business_net_income").as_money();
            let total_cents = compute_sch1a_tips_total(
                emp_tips.cents(),
                tb_raw.cents(),
                tb_net_opt.is_some(),
                tb_net_opt.unwrap_or(Money::ZERO).cents(),
            );
            if total_cents == 0 || fs == FilingStatus::Mfs {
                return Money::ZERO;
            }
            let manual_only = (c.sum_money("us.tips.employee.*.reported")
                + c.sum_money("us.tips.employee.*.unreported")
                + c.sum_money("us.w2.*.box7_qualified_tips")
                + c.get_money("us.tips.trade_or_business"))
                > Money::ZERO
                && c.get_money("us.documents.w2_qualified_tips")
                    == c.sum_money("us.w2.*.box7_qualified_tips")
                && c.get_money("us.documents.other_qualified_tips").is_zero();
            match c.get("us.tips.is_eligible").as_bool() {
                Some(false) => {
                    unsupported(c, "us.tips.is_eligible", CITE);
                    return Money::ZERO;
                }
                None if manual_only => {
                    unsupported(c, "us.tips.is_eligible", CITE);
                    return Money::ZERO;
                }
                _ => {}
            }
            let thr = if fs == FilingStatus::Mfj {
                p.qualified_tips.phaseout_mfj
            } else {
                p.qualified_tips.phaseout_single
            };
            Money::from_cents(compute_sch1a_qualified_tips(
                total_cents,
                c.get_money("us.sch1a.l3").cents(),
                fs == FilingStatus::Mfs,
                valid_joint_or_taxpayer_ssn(c),
                StepPhaseoutParams {
                    max_deduction_cents: p.qualified_tips.max_deduction.cents(),
                    phaseout_threshold_cents: thr.cents(),
                    step_cents: p.qualified_tips.step.cents(),
                    reduction_per_step_cents: p.qualified_tips.reduction_per_thousand.cents(),
                    round_up_fraction: false,
                },
            ))
        },
    )?;

    // Part III: Qualified Overtime Compensation (IRC § 225)
    money(
        g,
        "us.sch1a.l21",
        "Qualified overtime compensation deduction (IRC § 225)",
        "Capped at $12,500 ($25,000 MFJ), reduced by $100 per $1,000 above $150,000 ($300,000 MFJ); requires SSN and not MFS",
        CITE,
        &[
            "us.filing_status",
            "us.sch1a.l3",
            "us.documents.w2_qualified_overtime",
            "us.documents.other_qualified_overtime",
            "us.overtime.is_eligible",
            "us.overtime.w2_box1_qualified",
            "us.overtime.non_w2_qualified",
            "us.overtime.qualified",
            "us.taxpayer.ssn_valid_for_employment",
            "us.spouse.ssn_valid_for_employment",
        ],
        |c| {
            let p = Params::load();
            let fs = status(c);
            let coded = (c.get_money("us.documents.w2_qualified_overtime")
                + c.get_money("us.documents.other_qualified_overtime"))
            .non_negative();
            let manual = (c.get_money("us.overtime.w2_box1_qualified")
                + c.get_money("us.overtime.non_w2_qualified")
                + c.get_money("us.overtime.qualified"))
            .non_negative();
            let total = coded + manual;
            if total.is_zero() || fs == FilingStatus::Mfs {
                return Money::ZERO;
            }
            match c.get("us.overtime.is_eligible").as_bool() {
                Some(false) => {
                    unsupported(c, "us.overtime.is_eligible", CITE);
                    return Money::ZERO;
                }
                None if manual > Money::ZERO && coded.is_zero() => {
                    unsupported(c, "us.overtime.is_eligible", CITE);
                    return Money::ZERO;
                }
                _ => {}
            }
            let cap = if fs == FilingStatus::Mfj {
                p.qualified_overtime.max_mfj
            } else {
                p.qualified_overtime.max_single
            };
            let thr = if fs == FilingStatus::Mfj {
                p.qualified_overtime.phaseout_mfj
            } else {
                p.qualified_overtime.phaseout_single
            };
            Money::from_cents(compute_sch1a_qualified_overtime(
                total.cents(),
                c.get_money("us.sch1a.l3").cents(),
                fs == FilingStatus::Mfs,
                valid_joint_or_taxpayer_ssn(c),
                StepPhaseoutParams {
                    max_deduction_cents: cap.cents(),
                    phaseout_threshold_cents: thr.cents(),
                    step_cents: p.qualified_overtime.step.cents(),
                    reduction_per_step_cents: p.qualified_overtime.reduction_per_thousand.cents(),
                    round_up_fraction: false,
                },
            ))
        },
    )?;

    // Part IV: Qualified Passenger Vehicle Loan Interest (IRC § 163(h)(4))
    money(
        g,
        "us.sch1a.l30",
        "Car loan interest deduction (IRC § 163(h)(4))",
        "Capped at $10,000, reduced by $200 per $1,000 (or fraction) above $100,000 ($200,000 MFJ); MFS allowed",
        CITE,
        &[
            "us.filing_status",
            "us.sch1a.l3",
            "us.car_loan.is_eligible",
            "us.car_loan.interest_paid",
            "us.car_loan.*.interest_paid",
            "us.car_loan.vin_provided",
            "us.car_loan.vin",
            "us.car_loan.us_final_assembly",
            "us.car_loan.originated_after_2024",
            "us.car_loan.first_personal_use",
            "us.car_loan.under_14000_lbs",
        ],
        |c| {
            let p = Params::load();
            let total = (c.get_money("us.car_loan.interest_paid")
                + c.sum_money("us.car_loan.*.interest_paid"))
            .non_negative();
            if total.is_zero() {
                return Money::ZERO;
            }
            let explicit_bad = [
                "us.car_loan.is_eligible",
                "us.car_loan.vin_provided",
                "us.car_loan.us_final_assembly",
                "us.car_loan.originated_after_2024",
                "us.car_loan.first_personal_use",
                "us.car_loan.under_14000_lbs",
            ]
            .iter()
            .any(|k| c.get(k).as_bool() == Some(false));
            if explicit_bad {
                return Money::ZERO;
            }
            if c.get("us.car_loan.is_eligible").as_bool().is_none()
                && c.get_str("us.car_loan.vin")
                    .is_none_or(|v| v.trim().is_empty())
                && !c.get_bool("us.car_loan.vin_provided")
            {
                c.emit_error(
                    "Qualified passenger vehicle loan interest requires VIN and IRC § 163(h)(4) eligibility confirmation",
                    vec!["us.car_loan.vin".into()],
                    Some(CITE.into()),
                );
                return Money::ZERO;
            }
            let thr = if status(c) == FilingStatus::Mfj {
                p.car_loan_interest.phaseout_mfj
            } else {
                p.car_loan_interest.phaseout_single
            };
            Money::from_cents(compute_sch1a_car_loan_interest(
                total.cents(),
                c.get_money("us.sch1a.l3").cents(),
                StepPhaseoutParams {
                    max_deduction_cents: p.car_loan_interest.max_deduction.cents(),
                    phaseout_threshold_cents: thr.cents(),
                    step_cents: p.car_loan_interest.step.cents(),
                    reduction_per_step_cents: p.car_loan_interest.reduction_per_thousand.cents(),
                    round_up_fraction: true,
                },
            ))
        },
    )?;

    // Part V: Enhanced Deduction for Seniors (P.L. 119-21 § 70103)
    money(
        g,
        "us.sch1a.l33",
        "Senior deduction excess MAGI",
        "max(0, MAGI - $75,000 or $150,000 MFJ)",
        CITE,
        &["us.filing_status", "us.sch1a.l3"],
        |c| {
            let p = Params::load();
            let thr = if status(c) == FilingStatus::Mfj {
                p.senior_deduction.phaseout_mfj
            } else {
                p.senior_deduction.phaseout_single
            };
            Money::from_cents(compute_sch1a_senior_excess_magi(
                c.get_money("us.sch1a.l3").cents(),
                thr.cents(),
            ))
        },
    )?;

    money(
        g,
        "us.sch1a.l34",
        "Senior deduction phaseout",
        "6% of line 33 rounded to whole dollars",
        CITE,
        &["us.sch1a.l33"],
        |c| {
            let rate = Params::load().senior_deduction.phaseout_rate;
            Money::from_cents(compute_sch1a_senior_phaseout(
                c.get_money("us.sch1a.l33").cents(),
                ExactRate {
                    num: rate.numerator(),
                    den: rate.denominator(),
                },
            ))
        },
    )?;

    money(
        g,
        "us.sch1a.l35",
        "Senior deduction per eligible individual",
        "max(0, $6,000 - line 34)",
        CITE,
        &["us.sch1a.l34"],
        |c| {
            Money::from_cents(compute_sch1a_senior_per_person(
                Params::load().senior_deduction.amount.cents(),
                c.get_money("us.sch1a.l34").cents(),
            ))
        },
    )?;

    for (line, person) in [("36a", "taxpayer"), ("36b", "spouse")] {
        let age_id = format!("us.std_ded.{person}_65_or_older");
        let ssn_id = format!("us.{person}.ssn_valid_for_employment");
        let (a_c, s_c) = (age_id.clone(), ssn_id.clone());
        let is_tp = person == "taxpayer";
        money(
            g,
            &format!("us.sch1a.l{line}"),
            "Individual senior deduction",
            "$6,000 phased out above $75k/$150k for dob < 1962-01-02 with valid SSN; not MFS",
            CITE,
            &[
                age_id.as_str(),
                ssn_id.as_str(),
                "us.filing_status",
                "us.sch1a.l35",
            ],
            move |c| {
                let fs = status(c);
                Money::from_cents(compute_sch1a_senior_individual(
                    c.get_money("us.sch1a.l35").cents(),
                    fs == FilingStatus::Mfs,
                    is_tp || fs == FilingStatus::Mfj,
                    c.get_bool(&a_c),
                    c.get_bool(&s_c),
                ))
            },
        )?;
    }

    money(
        g,
        "us.sch1a.l37",
        "Total enhanced deduction for seniors",
        "Schedule 1-A line 36a + line 36b (added back in Form 6251 AMT)",
        CITE,
        &["us.sch1a.l36a", "us.sch1a.l36b"],
        |c| {
            Money::from_cents(sum_cents(&[
                c.get_money("us.sch1a.l36a").cents(),
                c.get_money("us.sch1a.l36b").cents(),
            ]))
        },
    )?;

    money(
        g,
        "us.sch1a.l38",
        "Total Schedule 1-A additional deductions",
        "Lines 13 + 21 + 30 + 37 (-> Form 1040 line 13b)",
        CITE,
        &[
            "us.sch1a.l13",
            "us.sch1a.l21",
            "us.sch1a.l30",
            "us.sch1a.l37",
        ],
        |c| {
            Money::from_cents(compute_sch1a_total(
                c.get_money("us.sch1a.l13").cents(),
                c.get_money("us.sch1a.l21").cents(),
                c.get_money("us.sch1a.l30").cents(),
                c.get_money("us.sch1a.l37").cents(),
            ))
        },
    )?;

    Ok(())
}
