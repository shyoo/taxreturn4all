//! Retirement distributions (`1099-R`, `QCD <= $111,000`), Traditional IRA deduction
//! (`$7,500 + $1,100` for `dob < 1977-01-02`, TY2026 MAGI phaseouts), and Form 8606 basis tracking.

use super::document_fields::w2_active_retirement_participant;
use super::{attained_age_by_year_end, money, person_death_date, status};
use crate::{Params, RetirementParams};
use t4a_graph::{EvalContext, Graph, GraphError};
use t4a_model::FilingStatus;
use t4a_money::Money;

const CITE_IRA: &str = "irs.n-25-67.2025, pp. 1, 4-5; congress.usc26.2026 § 219(b)(5)(B); irs.p590a.2025, Worksheet 1-2";
const CITE_R: &str =
    "irs.f1040.2025, p. 1; irs.n-25-67.2025, p. 5; irs.f1099r.2025; irs.i8606.2025";

fn ira_contributions_for(c: &EvalContext, person: &str) -> (Money, Money) {
    let trad = c.get_money(&format!("us.ira.{person}.traditional_contribution"))
        + c.get_money(&format!("us.ira.{person}.traditional"))
        + c.get_money(&format!("us.ira.{person}.contributions"))
        + c.get_money(&format!("us.ira_contributions.{person}"));
    let roth = c.get_money(&format!("us.ira.{person}.roth_contribution"))
        + c.get_money(&format!("us.ira.{person}.roth"));
    (trad.non_negative(), roth.non_negative())
}

fn ira_limit_for(c: &EvalContext, person: &str) -> Money {
    let p = Params::load();
    let age_50_plus = c.get_date(&format!("us.{person}.dob")).is_some_and(|dob| {
        attained_age_by_year_end(dob, person_death_date(c, person), p.ira.catch_up_age)
    });
    if age_50_plus {
        p.ira.limit + p.ira.catch_up_50_plus
    } else {
        p.ira.limit
    }
}

/// IRS Pub 590-A Worksheet 1-2 phased deduction limit (rounds up to next $10, min $200 if > 0).
fn worksheet_1_2_deductible(
    limit: Money,
    contrib: Money,
    magi: Money,
    low: Money,
    high: Money,
) -> Money {
    if contrib.is_zero() || magi >= high {
        return Money::ZERO;
    }
    if magi <= low {
        return contrib.min(limit);
    }
    let span_dollars = (high.cents() - low.cents()) / 100;
    let rem_dollars = (high.cents() - magi.cents()) / 100;
    let limit_dollars = limit.cents() / 100;
    if span_dollars <= 0 || rem_dollars <= 0 {
        return Money::ZERO;
    }
    // Exact numerator/denominator in whole dollars: round UP to next multiple of $10.
    let num = rem_dollars * limit_dollars;
    let raw_dollars = num / span_dollars;
    let exact_rem = num % span_dollars;
    let rounded_up_10 = if raw_dollars % 10 == 0 && exact_rem == 0 {
        raw_dollars
    } else {
        ((raw_dollars / 10) + 1) * 10
    };
    let floor_200 = rounded_up_10.max(200);
    contrib.min(Money::from_dollars(floor_200))
}

fn mfs_lived_apart_all_year(c: &EvalContext) -> bool {
    c.get_bool("us.spouse.lived_apart_all_year") || c.get_bool("us.married.lived_apart_all_year")
}

/// Registers 1099-R lines (`l4a`, `l4b`, `l5a`, `l5b`), IRA deduction (`us.sch1.l20`), and Form 8606 basics.
pub fn register(g: &mut Graph) -> Result<(), GraphError> {
    for person in ["taxpayer", "spouse"] {
        let inputs = [
            (
                format!("us.ira.{person}.traditional_contribution"),
                "Traditional IRA contribution",
            ),
            (
                format!("us.ira.{person}.traditional"),
                "Traditional IRA contribution (shorthand)",
            ),
            (
                format!("us.ira.{person}.contributions"),
                "Traditional IRA contributions",
            ),
            (
                format!("us.ira_contributions.{person}"),
                "Traditional IRA contributions (legacy alias)",
            ),
            (
                format!("us.ira.{person}.roth_contribution"),
                "Roth IRA contribution",
            ),
            (
                format!("us.ira.{person}.roth"),
                "Roth IRA contribution (shorthand)",
            ),
            (
                format!("us.ira.{person}.covered_by_workplace_plan"),
                "Covered by a retirement plan at work",
            ),
            (
                format!("us.f8606.{person}.l2"),
                "Form 8606 total prior-year nondeductible IRA basis",
            ),
            (
                format!("us.f8606.{person}.contributions_in_2027"),
                "Nondeductible 2026 IRA contributions made in 2027",
            ),
            (
                format!("us.f8606.{person}.all_contributions_in_2027"),
                "Total 2026 IRA contributions made in 2027",
            ),
        ];
        for (id, label) in inputs {
            g.register_input(id, format!("{person}: {label}"));
        }
    }

    // 1099-R distributions (IRA vs pension/annuity)
    let eval_1099r = |c: &EvalContext, want_ira: bool, want_taxable: bool| -> Money {
        let rp = RetirementParams::load();
        let mut total = Money::ZERO;
        let mut qcd_used = Money::ZERO;

        for (id, val) in c.query("us.1099-r.*.box1") {
            let prefix = id.strip_suffix(".box1").unwrap_or("");
            let is_ira = c.get_bool(&format!("{prefix}.ira_sep_simple"));
            if is_ira != want_ira {
                continue;
            }
            let gross = val.as_money().unwrap_or(Money::ZERO).non_negative();
            if !want_taxable {
                total += gross;
                continue;
            }
            let code = c
                .get_str(&format!("{prefix}.box7"))
                .unwrap_or("")
                .trim()
                .to_ascii_uppercase();
            if code.contains('J') {
                c.emit_unsupported(
                    format!("Form 1099-R distribution code '{code}' (early Roth IRA ordering/Form 8606 Part III) is outside TY2026 core scope"),
                    vec![format!("{prefix}.box7")],
                    Some("research/specs/2026/us/f1040-core.md, Boundary 7".into()),
                );
            }
            if matches!(code.as_str(), "G" | "H") {
                continue;
            }
            let raw_taxable = if let Some(b2a) = c.get(&format!("{prefix}.box2a")).as_money() {
                b2a.non_negative()
            } else if c.get_bool(&format!("{prefix}.box2b_not_determined")) {
                c.emit_unsupported(
                    "1099-R taxable amount not determined requires General Rule / Simplified Method outside TY2026 core scope",
                    vec![format!("{prefix}.box2b_not_determined")],
                    Some(CITE_R.into()),
                );
                (gross - c.get_money(&format!("{prefix}.box5")).non_negative()).non_negative()
            } else {
                gross
            };

            let qcd = if want_ira
                && (c.get_bool(&format!("{prefix}.has_qcd"))
                    || c.get_money(&format!("{prefix}.qcd_amount")) > Money::ZERO)
            {
                let requested = c
                    .get(&format!("{prefix}.qcd_amount"))
                    .as_money()
                    .unwrap_or(raw_taxable)
                    .non_negative();
                let room = (rp.qcd_limit - qcd_used).non_negative();
                let allowed = requested.min(raw_taxable).min(room);
                qcd_used += allowed;
                allowed
            } else {
                Money::ZERO
            };

            total += (raw_taxable - qcd).non_negative();
        }
        total
    };

    let r_deps = &[
        "us.1099-r.*.box1",
        "us.1099-r.*.box2a",
        "us.1099-r.*.box2b_not_determined",
        "us.1099-r.*.box5",
        "us.1099-r.*.box7",
        "us.1099-r.*.ira_sep_simple",
        "us.1099-r.*.has_qcd",
        "us.1099-r.*.qcd_amount",
    ];
    money(
        g,
        "us.f1040.l4a",
        "IRA distributions (gross)",
        "Sum of Form 1099-R box 1 with IRA/SEP/SIMPLE indicator",
        CITE_R,
        r_deps,
        move |c| eval_1099r(c, true, false),
    )?;
    money(
        g,
        "us.f1040.l4b",
        "IRA distributions (taxable amount)",
        "Taxable IRA distributions reduced by QCD up to $111,000",
        CITE_R,
        r_deps,
        move |c| eval_1099r(c, true, true),
    )?;
    money(
        g,
        "us.f1040.l5a",
        "Pensions and annuities (gross)",
        "Sum of Form 1099-R box 1 without IRA/SEP/SIMPLE indicator",
        CITE_R,
        r_deps,
        move |c| eval_1099r(c, false, false),
    )?;
    money(
        g,
        "us.f1040.l5b",
        "Pensions and annuities (taxable amount)",
        "Taxable pension and annuity distributions",
        CITE_R,
        r_deps,
        move |c| eval_1099r(c, false, true),
    )?;

    // Pre-IRA MAGI (before IRA deduction, SLI, and Schedule 1-A)
    money(
        g,
        "us.ira.pre_ira_magi",
        "Modified AGI for IRA deduction phaseout",
        "Total income (using non-SS-adjusted baseline where needed) minus non-IRA/SLI adjustments",
        CITE_IRA,
        &[
            "us.documents.wages",
            "us.schb.l4",
            "us.schb.l6",
            "us.f1040.l4b",
            "us.f1040.l5b",
            "us.f1040.l7a",
            "us.sch1.l10",
            "us.sch1.educator_total",
            "us.f8889.l13",
            "us.schse.l13",
            "us.f7206.l14",
            "us.documents.early_withdrawal_penalty",
            "us.f1040.ws.ssbenefits.l18",
        ],
        |c| {
            let total_inc = c.get_money("us.documents.wages")
                + c.get_money("us.schb.l4")
                + c.get_money("us.schb.l6")
                + c.get_money("us.f1040.l4b")
                + c.get_money("us.f1040.l5b")
                + c.get_money("us.f1040.ws.ssbenefits.l18")
                + c.get_money("us.f1040.l7a")
                + c.get_money("us.sch1.l10");
            let pre_adj = c.get_money("us.sch1.educator_total")
                + c.get_money("us.f8889.l13")
                + c.get_money("us.schse.l13")
                + c.get_money("us.f7206.l14")
                + c.get_money("us.documents.early_withdrawal_penalty");
            total_inc - pre_adj
        },
    )?;

    for person in ["taxpayer", "spouse"] {
        let p_c = person.to_string();
        money(
            g,
            &format!("us.ira.{person}.deduction"),
            &format!("{person} Traditional IRA deduction"),
            "TY2026 $7,500 (+$1,100 for dob < 1977-01-02) limited by compensation and covered/spousal MAGI phaseout",
            CITE_IRA,
            &[
                "us.filing_status",
                &format!("us.{person}.dob"),
                &format!("us.{person}.date_of_death"),
                "us.taxpayer.spouse_date_of_death",
                &format!("us.ira.{person}.traditional_contribution"),
                &format!("us.ira.{person}.traditional"),
                &format!("us.ira.{person}.contributions"),
                &format!("us.ira_contributions.{person}"),
                &format!("us.ira.{person}.roth_contribution"),
                &format!("us.ira.{person}.roth"),
                &format!("us.ira.{person}.covered_by_workplace_plan"),
                "us.ira.taxpayer.covered_by_workplace_plan",
                "us.ira.spouse.covered_by_workplace_plan",
                "us.w2.*.owner",
                "us.w2.*.box13.retirement",
                "us.w2.*.box12a.code",
                "us.w2.*.box12a.amount",
                "us.w2.*.box12b.code",
                "us.w2.*.box12b.amount",
                "us.w2.*.box12c.code",
                "us.w2.*.box12c.amount",
                "us.w2.*.box12d.code",
                "us.w2.*.box12d.amount",
                "us.w2.*.box12.*.code",
                "us.w2.*.box12.*.amount",
                "us.ira.pre_ira_magi",
                "us.documents.wages",
                "us.schc.total_net_profit",
                "us.schse.l13",
                "us.spouse.lived_apart_all_year",
                "us.married.lived_apart_all_year",
            ],
            move |c| {
                let (trad, roth) = ira_contributions_for(c, &p_c);
                if trad.is_zero() && roth.is_zero() {
                    return Money::ZERO;
                }
                if c.get_date(&format!("us.{p_c}.dob")).is_none() {
                    c.emit_error(
                        "Date of birth required for IRA contribution limit",
                        vec![format!("us.{p_c}.dob")],
                        Some(CITE_IRA.into()),
                    );
                    return Money::ZERO;
                }
                let fs = status(c);
                if p_c == "spouse" && fs != FilingStatus::Mfj {
                    return Money::ZERO;
                }
                let limit = ira_limit_for(c, &p_c);
                let comp = (c.get_money("us.documents.wages")
                    + c.get_money("us.schc.total_net_profit")
                    - c.get_money("us.schse.l13"))
                .non_negative();
                let contrib_limit = limit.min(comp);
                if trad.is_zero() {
                    return Money::ZERO;
                }
                let p = Params::load();
                let magi = c.get_money("us.ira.pre_ira_magi");
                let tp_cov = c.get_bool("us.ira.taxpayer.covered_by_workplace_plan")
                    || w2_active_retirement_participant(c, "taxpayer");
                let sp_cov = c.get_bool("us.ira.spouse.covered_by_workplace_plan")
                    || w2_active_retirement_participant(c, "spouse");
                let self_cov = if p_c == "taxpayer" { tp_cov } else { sp_cov };
                let other_cov = if p_c == "taxpayer" { sp_cov } else { tp_cov };

                let eff_fs = if fs == FilingStatus::Mfs && mfs_lived_apart_all_year(c) {
                    FilingStatus::Single
                } else {
                    fs
                };

                if self_cov {
                    let [low, high] = match eff_fs {
                        FilingStatus::Mfj | FilingStatus::Qss => p.ira.trad_covered_mfj,
                        FilingStatus::Mfs => p.ira.trad_covered_mfs,
                        FilingStatus::Single | FilingStatus::Hoh => p.ira.trad_covered_single,
                    };
                    worksheet_1_2_deductible(contrib_limit, trad, magi, low, high)
                } else if other_cov && matches!(eff_fs, FilingStatus::Mfj | FilingStatus::Mfs) {
                    let [low, high] = match eff_fs {
                        FilingStatus::Mfj => p.ira.trad_spouse_covered_mfj,
                        FilingStatus::Mfs => p.ira.trad_covered_mfs,
                        _ => unreachable!(),
                    };
                    worksheet_1_2_deductible(contrib_limit, trad, magi, low, high)
                } else {
                    trad.min(contrib_limit)
                }
            },
        )?;
    }

    money(
        g,
        "us.sch1.l20",
        "IRA deduction",
        "Total deductible Traditional IRA contributions (taxpayer + spouse)",
        CITE_IRA,
        &["us.ira.taxpayer.deduction", "us.ira.spouse.deduction"],
        |c| c.get_money("us.ira.taxpayer.deduction") + c.get_money("us.ira.spouse.deduction"),
    )?;

    // Check excess W-2 elective deferrals against 2026 limit ($24,500 + catch-up)
    for person in ["taxpayer", "spouse"] {
        let p_c = person.to_string();
        money(
            g,
            &format!("us.f8606.{person}.l1"),
            &format!("{person} nondeductible Traditional IRA contributions"),
            "Traditional IRA contributions minus deductible portion",
            "irs.i8606.2025",
            &[
                &format!("us.ira.{person}.traditional_contribution"),
                &format!("us.ira.{person}.traditional"),
                &format!("us.ira.{person}.contributions"),
                &format!("us.ira_contributions.{person}"),
                &format!("us.ira.{person}.deduction"),
                &format!("us.f8606.{person}.l2"),
                &format!("us.f8606.{person}.contributions_in_2027"),
                &format!("us.f8606.{person}.all_contributions_in_2027"),
            ],
            move |c| {
                let trad = (c.get_money(&format!("us.ira.{p_c}.traditional_contribution"))
                    + c.get_money(&format!("us.ira.{p_c}.traditional"))
                    + c.get_money(&format!("us.ira.{p_c}.contributions"))
                    + c.get_money(&format!("us.ira_contributions.{p_c}")))
                .non_negative();
                let ded = c.get_money(&format!("us.ira.{p_c}.deduction"));
                let _b = c.get_money(&format!("us.f8606.{p_c}.l2"));
                let c27 = c.get_money(&format!("us.f8606.{p_c}.contributions_in_2027"));
                let a27 = c.get_money(&format!("us.f8606.{p_c}.all_contributions_in_2027"));
                if c27 > (trad - ded).non_negative() && c27 > a27 {
                    c.emit_error(
                        "2027 nondeductible contribution portion exceeds total nondeductible contributions",
                        vec![format!("us.f8606.{p_c}.contributions_in_2027")],
                        Some("irs.i8606.2025".into()),
                    );
                }
                (trad - ded).non_negative()
            },
        )?;
    }

    Ok(())
}
